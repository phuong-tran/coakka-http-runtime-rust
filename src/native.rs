//! The sole owner of the opaque service and its one reusable read slot.
use super::{
    CpuPolicy, Error, Handler, Invocation, Limits, Response, Result, Route, ServiceInfo,
    StartupIssue,
};
use std::{ffi::CStr, fmt, net::SocketAddr, ptr, time::Duration};

#[allow(non_camel_case_types, non_upper_case_globals, dead_code)]
mod ffi {
    include!(concat!(env!("OUT_DIR"), "/host.rs"));
}
use ffi::*;
pub(super) mod codes;
pub(super) mod facts;
pub(super) mod options;
mod projection;
pub(super) mod runtime;

fn count(n: usize) -> Result<u32> {
    u32::try_from(n).map_err(|_| Error::Projection("descriptor count exceeds u32"))
}
fn pointer<T>(s: &[T]) -> *const T {
    if s.is_empty() {
        ptr::null()
    } else {
        s.as_ptr()
    }
}
fn millis(wait: Duration) -> Result<u64> {
    let n = u64::try_from(wait.as_millis()).map_err(|_| Error::InvalidWait)?;
    if Duration::from_millis(n) != wait {
        return Err(Error::InvalidWait);
    }
    Ok(n)
}

pub(super) const MAX_ROUTES: usize = RUST_HTTP_MAX_ROUTES as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status(i32);

impl Status {
    pub const STALE_EXCHANGE: Self = Self(RUST_HTTP_STALE);
    pub const INVALID_ARGUMENT: Self = Self(RUST_HTTP_INVALID);
    pub const CLOSED: Self = Self(RUST_HTTP_CLOSED);
    pub const TIMEOUT: Self = Self(RUST_HTTP_TIMEOUT);

    pub fn raw(self) -> i32 {
        self.0
    }

    pub fn name(self) -> &'static str {
        // SAFETY: the linked Core owns static nul-terminated names, including
        // its unknown-code name. The raw value is retained independently.
        let name = unsafe { coakka_http_host_status_name(self.0) };
        unsafe { CStr::from_ptr(name) }
            .to_str()
            .expect("ASCII Core status")
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.name(), self.raw())
    }
}

fn check(code: i32) -> Result<()> {
    if code == RUST_HTTP_OK {
        Ok(())
    } else {
        Err(Error::Core(Status(code)))
    }
}

fn index(value: u32) -> Option<u32> {
    (value != RUST_HTTP_NO_INDEX).then_some(value)
}

fn span(bytes: &[u8]) -> coakka_http_host_bytes_t {
    coakka_http_host_bytes_t {
        data: if bytes.is_empty() {
            ptr::null()
        } else {
            bytes.as_ptr()
        },
        size: bytes.len(),
    }
}

/// A drain observation describes native work, never peer receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrainState {
    NotStarted,
    Pending,
    Complete,
    Expired,
    Aborted,
    Failed,
    Unsupported,
    Unknown(u32),
}

// Both Rust entry points use Core's same-thread lease. Host destroys the
// service before returning the lease, including on startup rollback.
struct CpuScope(*mut coakka_http_host_cpu_scope_t);
impl CpuScope {
    fn enter(policy: CpuPolicy) -> Result<Self> {
        let mut scope = ptr::null_mut();
        let mut issue = coakka_http_host_issue_t::default();
        let status = unsafe {
            coakka_http_host_issue_init(&mut issue);
            coakka_http_host_cpu_scope_enter(policy.raw(), &mut scope, &mut issue)
        };
        if status != RUST_HTTP_OK {
            return Err(Host::issue(status, issue));
        }
        Ok(Self(scope))
    }
    fn leave(&mut self) -> Result<()> {
        if self.0.is_null() {
            return Ok(());
        }
        let mut issue = coakka_http_host_issue_t::default();
        let status = unsafe {
            coakka_http_host_issue_init(&mut issue);
            coakka_http_host_cpu_scope_leave(&mut self.0, &mut issue)
        };
        if status != RUST_HTTP_OK {
            return Err(Host::issue(status, issue));
        }
        Ok(())
    }
}
impl Drop for CpuScope {
    fn drop(&mut self) {
        let _ = self.leave();
    }
}

pub(super) struct Host {
    service: *mut coakka_http_host_service_t,
    event: coakka_http_host_request_event_t,
    leased: bool,
    cpu: Option<CpuScope>,
}

// A single stack value, never queued. Boxing would allocate per request.
#[allow(clippy::large_enum_variant)]
pub(super) enum Incoming<'a> {
    Cancelled,
    Terminal,
    Request {
        exchange: coakka_http_host_exchange_t,
        invocation: Result<Invocation<'a>>,
    },
}

impl Host {
    fn check_abi(loaded: u32) -> Result<()> {
        if loaded == RUST_HTTP_ABI {
            Ok(())
        } else {
            Err(Error::AbiMismatch {
                expected: RUST_HTTP_ABI,
                loaded,
            })
        }
    }

    pub(super) fn start(
        address: Option<SocketAddr>,
        routes: &[Route<'_>],
        policy: Option<CpuPolicy>,
    ) -> Result<Self> {
        // SAFETY: this scalar probe is the only ABI call before admission.
        Self::check_abi(unsafe { coakka_http_host_abi_version() })?;

        let mut config = coakka_http_host_configuration_t::default();
        // SAFETY: each initializer writes a matching SDK-generated record.
        unsafe { coakka_http_host_configuration_init(&mut config) };
        let address_text;
        if let Some(address) = address {
            address_text = address.ip().to_string();
            config.bind_address = span(address_text.as_bytes());
            config.port = address.port();
        }

        let mut declarations = Vec::new();
        declarations.try_reserve_exact(routes.len())?;
        for (i, route) in routes.iter().enumerate() {
            let mut value = coakka_http_host_route_t::default();
            unsafe { coakka_http_host_route_init(&mut value) };
            // Stable one-based IDs for an immutable route set. Only the
            // captured binding selects a handler, even if the IDs coincide.
            value.route_id = i as u64 + 1;
            value.handler_binding_id = i as u64 + 1;
            value.method = span(route.method.as_bytes());
            value.encoded_path_pattern = span(route.pattern.as_bytes());
            declarations.push(value);
        }

        // Omission must leave the initialized configuration untouched. The
        // private preference is intent only. Core owns placement and admission.
        let execution = policy
            .map(|_| {
                options::ExecutionOptions {
                    mode: Some(codes::ExecutionMode::PREFER_SUPPORTED),
                    event_loop_count: Some(2),
                }
                .lower()
            })
            .transpose()?;
        if let Some(choice) = &execution {
            config.execution = choice;
        }
        let cpu = policy.map(CpuScope::enter).transpose()?;
        let mut service = ptr::null_mut();
        let mut failed = RUST_HTTP_NO_INDEX;
        // SAFETY: the builder bounds route count by the SDK maximum. The
        // address, methods and patterns outlive the synchronous copy.
        let status = unsafe {
            coakka_http_host_service_create(
                &config,
                if declarations.is_empty() {
                    ptr::null()
                } else {
                    declarations.as_ptr()
                },
                declarations.len() as u32,
                &mut service,
                &mut failed,
            )
        };
        Self::activate(service, failed, status, cpu)
    }

    // Both construction paths transfer the unique handle here.
    fn activate(
        service: *mut coakka_http_host_service_t,
        failed: u32,
        status: i32,
        mut cpu: Option<CpuScope>,
    ) -> Result<Self> {
        if status != RUST_HTTP_OK {
            if let Some(scope) = &mut cpu {
                scope.leave()?;
            }
            return Err(Error::Create {
                status: Status(status),
                route_index: index(failed),
            });
        }

        // Install the Drop owner before any fallible startup step.
        let mut host = Self {
            service,
            cpu,
            event: Default::default(),
            leased: false,
        };
        let mut issue = coakka_http_host_issue_t::default();
        // SAFETY: create transferred the sole owner and issue is writable
        // for this call. Its inline diagnostic cannot outlive this stack.
        let status = unsafe {
            coakka_http_host_issue_init(&mut issue);
            coakka_http_host_service_start(host.service, &mut issue)
        };
        if status != RUST_HTTP_OK {
            // Surface a rollback failure instead of reporting a clean unwind.
            host.close()?;
            return Err(Self::issue(status, issue));
        }
        Ok(host)
    }

    fn issue(status: i32, issue: coakka_http_host_issue_t) -> Error {
        // C char signedness differs across the target matrix. Preserve octets
        // and search for the terminator only inside the fixed record.
        let bytes = issue.detail.map(|byte| byte.to_ne_bytes()[0]);
        let detail = bytes.split(|&b| b == 0).next().unwrap_or_default();
        Error::Start(StartupIssue {
            status: Status(status),
            reason: issue.reason,
            system_code: issue.system_code,
            item_index: index(issue.item_index),
            actual: issue.actual,
            limit: issue.limit,
            detail: String::from_utf8_lossy(detail).into_owned(),
        })
    }
    fn handle(&self) -> Result<*mut coakka_http_host_service_t> {
        if self.service.is_null() {
            Err(Error::Closed)
        } else {
            Ok(self.service)
        }
    }

    pub(super) fn port(&self) -> Result<u16> {
        let mut port = 0;
        // SAFETY: shared borrow excludes destruction, output is caller-owned.
        check(unsafe { coakka_http_host_service_port(self.handle()?, &mut port) })?;
        Ok(port)
    }

    pub(super) fn info(&self) -> Result<ServiceInfo> {
        let service = self.handle()?;
        let mut out = coakka_http_host_service_info_t::default();
        // SAFETY: shared borrow excludes destruction. Copy only a successful
        // Core snapshot. No caller-provided preference is an observation.
        unsafe {
            coakka_http_host_service_info_init(&mut out);
            check(coakka_http_host_service_info(service, &mut out))?;
        }
        Ok(ServiceInfo::read(&out))
    }

    pub(super) fn limits(&self) -> Result<Limits> {
        let mut out = coakka_http_host_limits_t::default();
        let service = self.handle()?;
        // SAFETY: Core fills this initialized, pointer-free snapshot synchronously.
        unsafe {
            coakka_http_host_limits_init(&mut out);
            check(coakka_http_host_service_limits(service, &mut out))?;
        }
        Ok(Limits {
            max_header_count: out.max_header_count,
            max_request_body_bytes: out.max_request_body_bytes,
            max_response_body_bytes: out.max_response_body_bytes,
            handler_timeout: Duration::from_millis(out.handler_timeout_ms),
        })
    }

    fn release(&mut self) -> Result<()> {
        if self.leased {
            // SAFETY: successful take installed exactly this event. Preserve
            // both owner and slot on refusal so close can retry the release.
            check(unsafe { coakka_http_host_release_request(self.service, &mut self.event) })?;
            self.leased = false;
        }
        Ok(())
    }

    pub(super) fn take<'a>(
        &mut self,
        wait: Duration,
        handlers: &'a [Handler],
    ) -> Result<Option<Incoming<'a>>> {
        if !self.checkout(wait)? {
            return Ok(None);
        }
        // Release resets the event. Save only what each path may return.
        let kind = self.event.kind;
        if kind == RUST_HTTP_REQUEST {
            let exchange = self.event.exchange;
            let invocation = projection::prepare(&self.event, handlers);
            // No Core borrow survives release. On refusal the prepared
            // invocation drops here and the slot stays leased for retry.
            self.release()?;
            return Ok(Some(Incoming::Request {
                exchange,
                invocation,
            }));
        }

        self.release()?;
        match kind {
            RUST_HTTP_CANCELLED => Ok(Some(Incoming::Cancelled)),
            RUST_HTTP_TERMINAL => Ok(Some(Incoming::Terminal)),
            _ => Err(Error::Projection("unexpected buffered event")),
        }
    }

    fn checkout(&mut self, wait: Duration) -> Result<bool> {
        let service = self.handle()?;
        let millis = millis(wait)?;
        if millis > 60_000 {
            return Err(Error::InvalidWait);
        }
        // Never overwrite a lease left by an earlier failed release or unwind.
        self.release()?;
        // SAFETY: &mut self serializes all reads, lifecycle and lease use.
        let status = unsafe {
            coakka_http_host_request_event_init(&mut self.event);
            coakka_http_host_take_request(service, millis, &mut self.event)
        };
        if status == RUST_HTTP_TIMEOUT {
            return Ok(false);
        }
        check(status)?;
        self.leased = true;
        Ok(true)
    }

    pub(super) fn respond(
        &self,
        exchange: coakka_http_host_exchange_t,
        response: &Response,
    ) -> Result<()> {
        if response.overflow {
            return Err(Error::TooManyHeaders);
        }
        Self::with_headers(response.headers.as_slice(), |headers| {
            self.submit(exchange, response.status, headers, &response.body)
                .map_err(Error::Core)
        })
    }

    fn with_headers<T, B: AsRef<[u8]>>(
        fields: &[(B, B)],
        submit: impl FnOnce(&[coakka_http_host_header_t]) -> Result<T>,
    ) -> Result<T> {
        let descriptor = |(name, value): &(B, B)| coakka_http_host_header_t {
            name: span(name.as_ref()),
            value: span(value.as_ref()),
        };
        // Core copies synchronously. The descriptors and all borrowed or
        // owned bytes outlive submit, including on refusal.
        let single;
        let mut multiple = Vec::new();
        let headers: &[_] = match fields {
            [] => &[],
            [field] => {
                single = [descriptor(field)];
                &single
            }
            fields => {
                count(fields.len())?;
                multiple.try_reserve_exact(fields.len())?;
                multiple.extend(fields.iter().map(descriptor));
                &multiple
            }
        };
        submit(headers)
    }

    fn submit(
        &self,
        exchange: coakka_http_host_exchange_t,
        status: u16,
        headers: &[coakka_http_host_header_t],
        body: &[u8],
    ) -> std::result::Result<(), Status> {
        let mut value = coakka_http_host_response_t::default();
        // SAFETY: only called synchronously during this owner's dispatch.
        // Header and body storage stay alive until Core accepts its own copy.
        unsafe { coakka_http_host_response_init(&mut value) };
        value.status_code = status.into();
        value.headers = if headers.is_empty() {
            ptr::null()
        } else {
            headers.as_ptr()
        };
        value.header_count = headers.len() as u32;
        value.body = span(body);
        let code = unsafe { coakka_http_host_respond(self.service, exchange, &value) };
        if code == RUST_HTTP_OK {
            Ok(())
        } else {
            Err(Status(code))
        }
    }

    pub(super) fn error_reply(&self, exchange: coakka_http_host_exchange_t, cause: Error) -> Error {
        match self.submit(exchange, 500, &[], b"Internal Server Error\n") {
            Ok(()) => cause,
            Err(status) => Error::ErrorReply {
                cause: Box::new(cause),
                status,
            },
        }
    }

    pub(super) fn begin_drain(&mut self) -> Result<()> {
        // SAFETY: exclusive owner serializes the lifecycle transition.
        check(unsafe { coakka_http_host_service_begin_drain(self.handle()?) })
    }

    pub(super) fn drain_state(&self) -> Result<DrainState> {
        self.wait_drained(0)
    }

    fn wait_drained(&self, timeout: u64) -> Result<DrainState> {
        let mut state = 0;
        // SAFETY: an observation never takes an event lease.
        let code =
            unsafe { coakka_http_host_service_wait_drained(self.handle()?, timeout, &mut state) };
        match (code, state) {
            (RUST_HTTP_OK, RUST_HTTP_DRAIN_COMPLETE) => Ok(DrainState::Complete),
            (RUST_HTTP_TIMEOUT, RUST_HTTP_DRAIN_PENDING) => Ok(DrainState::Pending),
            (RUST_HTTP_TIMEOUT, RUST_HTTP_DRAIN_EXPIRED) => Ok(DrainState::Expired),
            _ => Err(Error::Drain {
                status: Status(code),
                state: match state {
                    RUST_HTTP_DRAIN_NOT_STARTED => DrainState::NotStarted,
                    RUST_HTTP_DRAIN_ABORTED => DrainState::Aborted,
                    RUST_HTTP_DRAIN_FAILED => DrainState::Failed,
                    RUST_HTTP_DRAIN_UNSUPPORTED => DrainState::Unsupported,
                    other => DrainState::Unknown(other),
                },
            }),
        }
    }

    pub(super) fn stop(&mut self) -> Result<()> {
        // SAFETY: exclusive owner, Core joins its own threads.
        check(unsafe { coakka_http_host_service_stop(self.handle()?) })
    }

    pub(super) fn close(&mut self) -> Result<()> {
        self.release()?;
        // SAFETY: Core nulls the sole pointer only after successful teardown.
        // Never discard a retained handle if destruction must be retried.
        check(unsafe { coakka_http_host_service_destroy(&mut self.service) })?;
        if let Some(scope) = &mut self.cpu {
            scope.leave()?;
            self.cpu = None;
        }
        Ok(())
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        if self.service.is_null() {
            return;
        }
        if self.close().is_err() && !self.service.is_null() {
            // A refused release can precede destroy. Stop the producers before
            // the same-thread scope guard runs on this best-effort drop path.
            let _ = self.stop();
        }
    }
}

#[cfg(test)]
mod tests;
