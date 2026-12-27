//! Response commands borrow only for a synchronous submission. The two
//! independent receive lanes each retain their original event until release.
use super::*;

pub type Header = (Vec<u8>, Vec<u8>);

#[derive(Default)]
pub struct SseEvent<'a> {
    pub data: &'a [u8],
    pub event_type: Option<&'a [u8]>,
    pub id: Option<&'a [u8]>,
    pub retry_ms: Option<u64>,
}

#[derive(Debug)]
pub struct WebSocketEvent {
    pub session: WebSocket,
    pub origin: Exchange,
    pub kind: WebSocketEventKind,
    pub data: Vec<u8>,
    pub close_code: u32,
}

#[derive(Default)]
pub struct OutboundRequest<'a> {
    pub logical_target: &'a [u8],
    pub method: &'a [u8],
    pub target: &'a [u8],
    pub headers: &'a [Header],
    pub body: &'a [u8],
    pub timeout_ms: Option<u32>,
}

#[derive(Debug)]
pub struct OutboundEvent {
    pub call: OutboundCall,
    pub reason: OutboundReason,
    pub logical_target: Vec<u8>,
    pub target_generation: u64,
    pub selected_node_id: Vec<u8>,
    pub phase: OutboundPhase,
    pub retry: OutboundRetry,
    pub certainty: OutboundCertainty,
    pub response_status: u16,
    pub provider_code: i32,
    pub headers: Fields,
    pub body: Vec<u8>,
    pub diagnostic: Vec<u8>,
}

fn with_head(
    status: u16,
    headers: &[Header],
    send: impl FnOnce(&coakka_http_host_response_t) -> Result<()>,
) -> Result<()> {
    Host::with_headers(headers, |fields| {
        let mut head = coakka_http_host_response_t::default();
        unsafe { coakka_http_host_response_init(&mut head) };
        head.status_code = status.into();
        head.header_count = count(fields.len())?;
        head.headers = pointer(fields);
        send(&head)
    })
}

impl Runtime {
    pub fn fail(&mut self, key: Exchange, reason: u32, detail: &[u8]) -> Result<()> {
        let mut f = coakka_http_host_failure_t::default();
        unsafe { coakka_http_host_failure_init(&mut f) };
        f.reason = reason;
        f.detail = span(detail);
        check(unsafe { coakka_http_host_fail(self.host.handle()?, key.native(self.owner)?, &f) })
    }
    pub fn respond_file(
        &mut self,
        key: Exchange,
        status: u16,
        headers: &[Header],
        authority_id: u64,
        encoded_path: &[u8],
    ) -> Result<()> {
        with_head(status, headers, |head| {
            let mut file = coakka_http_host_file_response_t::default();
            unsafe { coakka_http_host_file_response_init(&mut file) };
            file.head = *head;
            file.authority_id = authority_id;
            file.encoded_path = span(encoded_path);
            check(unsafe {
                coakka_http_host_respond_file(self.host.handle()?, key.native(self.owner)?, &file)
            })
        })
    }
    /// Wait for the exchange's first Writable event before submitting DATA.
    /// Each accepted call copies its input. A refusal leaves caller bytes intact.
    pub fn start_stream(&mut self, key: Exchange, status: u16, headers: &[Header]) -> Result<()> {
        with_head(status, headers, |head| {
            check(unsafe {
                coakka_http_host_start_response_stream(
                    self.host.handle()?,
                    key.native(self.owner)?,
                    head,
                )
            })
        })
    }
    pub fn write_stream(&mut self, key: Exchange, data: &[u8]) -> Result<()> {
        check(unsafe {
            coakka_http_host_write_response_stream(
                self.host.handle()?,
                key.native(self.owner)?,
                span(data),
            )
        })
    }
    /// Complete a regular response stream or SSE. Core owns terminal admission.
    pub fn finish_stream(&mut self, key: Exchange, trailers: &[Header]) -> Result<()> {
        Host::with_headers(trailers, |items| {
            check(unsafe {
                coakka_http_host_finish_response_stream(
                    self.host.handle()?,
                    key.native(self.owner)?,
                    pointer(items),
                    count(items.len())?,
                )
            })
        })
    }
    /// Wait for Writable before sending the first event. Use finish_stream
    /// for the final command and continue reading to the terminal event.
    pub fn start_sse(&mut self, key: Exchange, headers: &[Header]) -> Result<()> {
        Host::with_headers(headers, |items| {
            check(unsafe {
                coakka_http_host_start_sse(
                    self.host.handle()?,
                    key.native(self.owner)?,
                    pointer(items),
                    count(items.len())?,
                )
            })
        })
    }
    pub fn write_sse(&mut self, key: Exchange, event: &SseEvent<'_>) -> Result<()> {
        let mut item = coakka_http_host_sse_event_t::default();
        unsafe { coakka_http_host_sse_event_init(&mut item) };
        item.data = span(event.data);
        if let Some(s) = event.id {
            item.has_id = 1;
            item.id = span(s);
        }
        if let Some(s) = event.event_type {
            item.has_event_type = 1;
            item.event_type = span(s);
        }
        if let Some(n) = event.retry_ms {
            item.has_retry = 1;
            item.retry_ms = n;
        }
        check(unsafe {
            coakka_http_host_write_sse(self.host.handle()?, key.native(self.owner)?, &item)
        })
    }
    pub fn accept_websocket(&mut self, key: Exchange, protocol: &[u8]) -> Result<()> {
        check(unsafe {
            coakka_http_host_accept_websocket(
                self.host.handle()?,
                key.native(self.owner)?,
                span(protocol),
            )
        })
    }
    pub fn send_websocket(
        &mut self,
        session: WebSocket,
        kind: WebSocketEventKind,
        data: &[u8],
    ) -> Result<()> {
        check(unsafe {
            coakka_http_host_send_websocket(
                self.host.handle()?,
                session.native(self.owner)?,
                kind.raw(),
                span(data),
            )
        })
    }
    pub fn close_websocket(&mut self, session: WebSocket, code: u32, reason: &[u8]) -> Result<()> {
        check(unsafe {
            coakka_http_host_close_websocket(
                self.host.handle()?,
                session.native(self.owner)?,
                code,
                span(reason),
            )
        })
    }
    pub(super) fn release_websocket(&mut self) -> Result<()> {
        if let Some(item) = &mut self.websocket {
            check(unsafe { coakka_http_host_release_websocket(self.host.handle()?, item) })?;
            self.websocket = None;
        }
        Ok(())
    }
    /// Uses the WebSocket lane. A successful read returns an owned frame.
    pub fn take_websocket(&mut self, wait: Duration) -> Result<Option<WebSocketEvent>> {
        let service = self.host.handle()?;
        let timeout = millis(wait)?;
        self.release_websocket()?;
        let item = self.websocket.insert(Default::default());
        let status = unsafe {
            coakka_http_host_websocket_event_init(item);
            coakka_http_host_take_websocket(service, timeout, item)
        };
        if status != RUST_HTTP_OK {
            self.websocket = None;
            if status == RUST_HTTP_TIMEOUT {
                return Ok(None);
            }
            return Err(Error::Core(Status(status)));
        }
        // Map the copy result before using '?' so even a failed projection releases.
        let event = projection::copy(item.data).map(|data| WebSocketEvent {
            session: WebSocket::new(self.owner, item.session),
            origin: Exchange::new(self.owner, item.origin_exchange),
            kind: WebSocketEventKind(item.kind),
            data,
            close_code: item.close_code,
        });
        self.release_websocket()?;
        event.map(Some)
    }

    /// The returned key identifies admission. Only the corresponding
    /// outbound event supplies delivery certainty and the final result.
    pub fn submit_outbound(&mut self, request: &OutboundRequest<'_>) -> Result<OutboundCall> {
        Host::with_headers(request.headers, |headers| {
            let mut call = coakka_http_host_outbound_call_t::default();
            let mut item = coakka_http_host_outbound_request_t::default();
            unsafe { coakka_http_host_outbound_request_init(&mut item) };
            item.logical_target = span(request.logical_target);
            item.method = span(request.method);
            item.target = span(request.target);
            item.body = span(request.body);
            item.headers = pointer(headers);
            item.header_count = count(headers.len())?;
            if let Some(n) = request.timeout_ms {
                item.timeout_ms = n;
            }
            check(unsafe {
                coakka_http_host_submit_outbound(self.host.handle()?, &item, &mut call)
            })?;
            Ok(OutboundCall::new(self.owner, call))
        })
    }
    pub fn cancel_outbound(&mut self, call: OutboundCall) -> Result<()> {
        check(unsafe {
            coakka_http_host_cancel_outbound(self.host.handle()?, call.native(self.owner)?)
        })
    }
    pub(super) fn release_outbound(&mut self) -> Result<()> {
        if let Some(item) = &mut self.outbound {
            check(unsafe { coakka_http_host_release_outbound(self.host.handle()?, item) })?;
            self.outbound = None;
        }
        Ok(())
    }
    pub fn take_outbound(&mut self, wait: Duration) -> Result<Option<OutboundEvent>> {
        let service = self.host.handle()?;
        let timeout = millis(wait)?;
        self.release_outbound()?;
        let item = self.outbound.insert(Default::default());
        let status = unsafe {
            coakka_http_host_outbound_event_init(item);
            coakka_http_host_take_outbound(service, timeout, item)
        };
        if status != RUST_HTTP_OK {
            self.outbound = None;
            if status == RUST_HTTP_TIMEOUT {
                return Ok(None);
            }
            return Err(Error::Core(Status(status)));
        }
        let event = project_outbound(self.owner, service, item);
        self.release_outbound()?;
        event.map(Some)
    }
}

// The lease covers both indexed headers and the event's inline spans.
fn project_outbound(
    owner: u64,
    service: *mut coakka_http_host_service_t,
    item: &coakka_http_host_outbound_event_t,
) -> Result<OutboundEvent> {
    let mut headers = Vec::new();
    headers.try_reserve_exact(item.response_header_count as usize)?;
    for i in 0..item.response_header_count {
        let mut h = coakka_http_host_header_t::default();
        if unsafe { coakka_http_host_outbound_header(service, item, i, &mut h) } == 0 {
            return Err(Error::Projection("missing outbound header"));
        }
        headers.push((projection::copy(h.name)?, projection::copy(h.value)?));
    }
    Ok(OutboundEvent {
        call: OutboundCall::new(owner, item.call),
        reason: OutboundReason(item.reason),
        logical_target: projection::copy(item.logical_target)?,
        target_generation: item.target_generation,
        selected_node_id: projection::copy(item.selected_node_id)?,
        phase: OutboundPhase(item.phase),
        retry: OutboundRetry(item.retry),
        certainty: OutboundCertainty(item.certainty),
        response_status: item.response_status,
        provider_code: item.provider_code,
        headers,
        body: projection::copy(item.response_body)?,
        diagnostic: projection::copy(item.diagnostic)?,
    })
}
