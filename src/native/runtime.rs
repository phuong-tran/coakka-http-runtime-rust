//! Caller-owned service. No implicit reader, dispatcher, timer or task queue.
use super::{
    check, codes::*, count, facts::*, ffi::*, millis, options::*, pointer, projection, span,
    CpuScope, DrainState, Host, Status,
};
use crate::{Error, Fields, Request, Response, Result};
use std::{
    ptr,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

fn abi() -> Result<()> {
    // No struct initializers may run before the loaded image passes admission.
    Host::check_abi(unsafe { coakka_http_host_abi_version() })
}

fn multi() -> Result<coakka_http_host_multi_listener_api_v1_t> {
    let mut api = coakka_http_host_multi_listener_api_v1_t::default();
    api.struct_size = std::mem::size_of_val(&api) as u32;
    check(unsafe { coakka_http_host_multi_listener_get_api_v1(&mut api) })?;
    Ok(api)
}

// Each key is scoped to its issuing runtime. Core alone decides whether
// that generation still accepts operations.
macro_rules! identity {
    ($key:ident,$raw:ty) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
        pub struct $key {
            owner: u64,
            slot: u64,
            generation: u64,
        }
        impl $key {
            fn new(owner: u64, v: $raw) -> Self {
                Self {
                    owner,
                    slot: v.slot,
                    generation: v.generation,
                }
            }
            fn native(self, owner: u64) -> Result<$raw> {
                if self.owner != owner {
                    return Err(Error::Projection("identity belongs to another runtime"));
                }
                let mut key = <$raw>::default();
                key.slot = self.slot;
                key.generation = self.generation;
                Ok(key)
            }
            pub fn slot(self) -> u64 {
                self.slot
            }
            pub fn generation(self) -> u64 {
                self.generation
            }
        }
    };
}
identity!(Exchange, coakka_http_host_exchange_t);
identity!(WebSocket, coakka_http_host_websocket_t);
identity!(OutboundCall, coakka_http_host_outbound_call_t);

/// Exclusive reader. Native pointers deliberately make this type thread-affine.
/// Drive all lanes from the calling thread and explicitly close to see refusals.
pub struct Runtime {
    host: Host,
    owner: u64,
    websocket: Option<coakka_http_host_websocket_event_t>,
    outbound: Option<coakka_http_host_outbound_event_t>,
}

/// A copied head includes the binding captured by Core at admission.
#[derive(Debug)]
pub struct RequestHead {
    pub request: Request,
    pub route_id: u64,
    pub route_generation: u64,
    pub binding_revision: u64,
    pub delivery: RequestBodyDelivery,
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
pub enum RequestKind {
    Head(RequestHead),
    Data(Vec<u8>),
    Trailers(Fields),
    End,
    Cancelled,
    Writable,
    Terminal,
}
#[derive(Debug)]
pub struct RequestEvent {
    pub exchange: Exchange,
    pub sequence: u64,
    pub handler_binding_id: u64,
    pub kind: RequestKind,
}

impl Runtime {
    pub fn start(config: &Configuration, routes: &[RouteSpec]) -> Result<Self> {
        Self::create(config, routes, None, false)
    }
    /// Select the fixed TLS MultiProtocol V1 listener. Unsupported options
    /// reach Core unchanged. This never falls back to a standalone listener.
    pub fn start_multi(config: &Configuration, routes: &[RouteSpec]) -> Result<Self> {
        Self::create(config, routes, None, true)
    }
    /// Supply the dedicated standalone inspection options at creation.
    pub fn start_with_inspection(
        config: &Configuration,
        routes: &[RouteSpec],
        options: &InspectionOptions,
    ) -> Result<Self> {
        Self::create(config, routes, Some(options), false)
    }
    fn create(
        config: &Configuration,
        routes: &[RouteSpec],
        inspection: Option<&InspectionOptions>,
        shared: bool,
    ) -> Result<Self> {
        abi()?;
        // A cold, process-local namespace. Never alias a key even on wraparound.
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let owner = NEXT
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |x| x.checked_add(1))
            .map_err(|_| Error::Projection("runtime identity exhausted"))?;
        let mut storage = Descriptors::default();
        let policy = config.cpu_policy;
        let config = config.lower(&mut storage)?;
        let n = count(routes.len())?;
        let mut inputs = Vec::new();
        inputs.try_reserve_exact(routes.len())?;
        for route in routes {
            inputs.push(route.lower(&mut storage)?);
        }
        let cpu = policy.map(CpuScope::enter).transpose()?;
        let mut service = ptr::null_mut();
        let mut failed = RUST_HTTP_NO_INDEX;
        // SAFETY: the caller's bytes and the stable descriptor buffers live through
        // the synchronous create. No Rust reference or callback escapes to Core.
        let status = if let Some(inspect) = inspection {
            let inspect = inspect.lower()?;
            unsafe {
                coakka_http_host_service_create_with_inspection(
                    &config,
                    &inspect,
                    pointer(&inputs),
                    n,
                    &mut service,
                    &mut failed,
                )
            }
        } else {
            let create = if shared {
                multi()?.create.ok_or(Error::Core(Status::UNSUPPORTED))?
            } else {
                coakka_http_host_service_create
            };
            unsafe { create(&config, pointer(&inputs), n, &mut service, &mut failed) }
        };
        Ok(Self {
            host: Host::activate(service, failed, status, cpu)?,
            owner,
            websocket: None,
            outbound: None,
        })
    }
    pub fn port(&self) -> Result<u16> {
        self.host.port()
    }
    pub fn begin_drain(&mut self) -> Result<()> {
        self.host.begin_drain()
    }
    pub fn drain_state(&self) -> Result<DrainState> {
        self.host.drain_state()
    }
    pub fn wait_drained(&self, wait: Duration) -> Result<DrainState> {
        self.host.wait_drained(millis(wait)?)
    }
    pub fn stop(&mut self) -> Result<()> {
        self.host.stop()
    }
    /// On refusal the unconsumed handle or event remains available for retry.
    pub fn close(&mut self) -> Result<()> {
        self.release_websocket()?;
        self.release_outbound()?;
        self.host.close()
    }

    /// No event is returned for a read timeout. Terminal and cancellation
    /// remain distinct. All copied fields survive the next read and shutdown.
    pub fn take(&mut self, wait: Duration) -> Result<Option<RequestEvent>> {
        if !self.host.checkout(wait)? {
            return Ok(None);
        }
        let result = self.project();
        self.host.release()?;
        result.map(Some)
    }
    fn project(&self) -> Result<RequestEvent> {
        let event = &self.host.event;
        let kind = match event.kind {
            RUST_HTTP_REQUEST => {
                let v = projection::view(event)?;
                RequestKind::Head(RequestHead {
                    request: projection::owned(event, &v)?,
                    delivery: RequestBodyDelivery(v.body_delivery),
                    route_id: v.route_id,
                    route_generation: v.route_generation,
                    binding_revision: v.binding_revision,
                })
            }
            RUST_HTTP_REQUEST_DATA => RequestKind::Data(projection::copy(event.data)?),
            RUST_HTTP_REQUEST_TRAILERS => RequestKind::Trailers(projection::fields(
                event,
                unsafe { coakka_http_host_request_stream_trailer_count(event) },
                coakka_http_host_request_stream_trailer,
                |h| Ok((projection::copy(h.name)?, projection::copy(h.value)?)),
            )?),
            RUST_HTTP_REQUEST_END => RequestKind::End,
            RUST_HTTP_CANCELLED => RequestKind::Cancelled,
            RUST_HTTP_TERMINAL => RequestKind::Terminal,
            RUST_HTTP_RESPONSE_WRITABLE => RequestKind::Writable,
            _ => return Err(Error::Projection("unknown request event")),
        };
        Ok(RequestEvent {
            kind,
            sequence: event.sequence,
            exchange: Exchange::new(self.owner, event.exchange),
            handler_binding_id: event.handler_binding_id,
        })
    }
    pub fn cancelled(&self, key: Exchange) -> Result<bool> {
        let mut flag = 0;
        check(unsafe {
            coakka_http_host_request_cancelled(
                self.host.handle()?,
                key.native(self.owner)?,
                &mut flag,
            )
        })?;
        Ok(flag != 0)
    }
    pub fn respond(&mut self, key: Exchange, response: &Response) -> Result<()> {
        self.host.handle()?;
        self.host.respond(key.native(self.owner)?, response)
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

#[path = "channels.rs"]
mod channels;
pub use channels::*;
#[path = "control.rs"]
mod control;
pub use control::*;
