//! Use [`Service`] for buffered handlers or [`Runtime`] for caller-driven events.
//! See [`Service::serve_once`] for the scheduling and shutdown contract.
#![deny(unsafe_code)]

#[allow(unsafe_code)]
mod native;

use std::borrow::Cow;
use std::fmt;
use std::net::SocketAddr;
use std::panic::{catch_unwind, RefUnwindSafe};
use std::time::Duration;

pub use native::{codes::*, facts::*, options::*, runtime::*, DrainState, Status};

/// An operator diagnostic from Core. Never send this detail to the peer.
#[derive(Debug)]
pub struct StartupIssue {
    pub status: Status,
    pub reason: u32,
    pub system_code: i32,
    pub item_index: Option<u32>,
    pub actual: u64,
    pub limit: u64,
    pub detail: String,
}

#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    AbiMismatch {
        expected: u32,
        loaded: u32,
    },
    InvalidAddress,
    TooManyRoutes,
    Allocation,
    InvalidWait,
    Closed,
    Create {
        status: Status,
        route_index: Option<u32>,
    },
    Start(StartupIssue),
    Core(Status),
    Drain {
        status: Status,
        state: DrainState,
    },
    TooManyHeaders,
    Projection(&'static str),
    HandlerPanicked,
    /// Both the original failure and Core's refusal of the generic error reply.
    ErrorReply {
        cause: Box<Error>,
        status: Status,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Drain { status, state } => write!(f, "HTTP drain returned {state:?} ({status})"),
            Self::TooManyHeaders => {
                f.write_str("response exceeds the Rust header descriptor bound")
            }
            Self::Core(status) => write!(f, "HTTP Core returned {status}"),
            Self::Start(issue) => {
                write!(f, "HTTP start failed ({}): {}", issue.status, issue.detail)
            }
            Self::Create {
                status,
                route_index,
            } => write!(f, "HTTP creation failed ({status}, route {route_index:?})"),
            Self::AbiMismatch { expected, loaded } => {
                write!(f, "expected host ABI {expected}, loaded {loaded}")
            }
            Self::InvalidAddress => f.write_str("expected a numeric IP address and port"),
            Self::TooManyRoutes => f.write_str("route count exceeds the host ABI bound"),
            Self::Allocation => f.write_str("could not reserve Rust projection storage"),
            Self::InvalidWait => f.write_str("wait must be 0 to 60000 whole milliseconds"),
            Self::Closed => f.write_str("service has been destroyed"),
            Self::Projection(detail) => write!(f, "request projection failed ({detail})"),
            Self::HandlerPanicked => f.write_str("HTTP handler panicked"),
            Self::ErrorReply { cause, status } => {
                write!(f, "{cause}, error reply refused ({status})")
            }
        }
    }
}

impl std::error::Error for Error {}

impl From<std::collections::TryReserveError> for Error {
    fn from(_: std::collections::TryReserveError) -> Self {
        Self::Allocation
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Owned octets in wire order, including duplicate field names.
pub type Fields = Vec<(Vec<u8>, Vec<u8>)>;

/// Every field is independent of the native event by the time the handler runs.
#[derive(Debug)]
pub struct Request {
    pub method: Vec<u8>,
    pub scheme: Vec<u8>,
    pub authority: Vec<u8>,
    pub target: Vec<u8>,
    pub body: Vec<u8>,
    pub headers: Fields,
    pub trailers: Fields,
    pub path_parameters: Fields,
    /// Encoded key and value. A bare flag has no value, while `x=` has an empty one.
    pub query: Vec<(Vec<u8>, Option<Vec<u8>>)>,
}

// Only explicitly static strings can supply borrowed header bytes.
// Promotion into an ordered list moves the pairs without cloning either form.
type ResponseField = (Cow<'static, [u8]>, Cow<'static, [u8]>);

enum ResponseHeaders {
    Empty,
    One(ResponseField),
    Many(Vec<ResponseField>),
}

impl ResponseHeaders {
    fn as_slice(&self) -> &[ResponseField] {
        match self {
            Self::Empty => &[],
            Self::One(field) => std::slice::from_ref(field),
            Self::Many(fields) => fields,
        }
    }

    fn with_field(self, field: ResponseField) -> Self {
        match self {
            Self::Empty => Self::One(field),
            Self::One(first) => {
                let mut fields = Vec::new();
                fields.extend([first, field]);
                Self::Many(fields)
            }
            Self::Many(mut fields) => {
                fields.push(field);
                Self::Many(fields)
            }
        }
    }
}

impl fmt::Debug for ResponseHeaders {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_slice(), f)
    }
}

#[derive(Debug)]
pub struct Response {
    status: u16,
    body: Cow<'static, [u8]>,
    headers: ResponseHeaders,
    overflow: bool,
}

impl Response {
    const MAX_HEADERS: usize = 100;

    pub fn bytes(body: impl Into<Cow<'static, [u8]>>) -> Self {
        Self {
            status: 200,
            body: body.into(),
            headers: ResponseHeaders::Empty,
            overflow: false,
        }
    }

    pub fn text(text: impl Into<Cow<'static, str>>) -> Self {
        let body = match text.into() {
            Cow::Owned(value) => Cow::Owned(value.into_bytes()),
            Cow::Borrowed(value) => Cow::Borrowed(value.as_bytes()),
        };
        Self::bytes(body).with_header("Content-Type", "text/plain; charset=utf-8")
    }

    pub fn with_status(mut self, status: u16) -> Self {
        self.status = status;
        self
    }

    /// Own the header bytes, preserving insertion order. Use this method
    /// for local strings, binary fields or values computed for the request.
    /// The 100-header limit includes [static headers](Self::with_static_header).
    /// Overflow rejects the entire response during dispatch.
    pub fn with_header(self, name: impl Into<Vec<u8>>, value: impl Into<Vec<u8>>) -> Self {
        self.push_header(|| (Cow::Owned(name.into()), Cow::Owned(value.into())))
    }

    /// Append two static strings without allocating copies of their bytes.
    /// The header list can still allocate when multiple fields are present.
    /// Order, duplicates, validation and overflow are the same as for
    /// [`Self::with_header`]. Core copies accepted bytes during submission.
    ///
    /// ```
    /// use coakka_http_runtime::Response;
    /// let response = Response::bytes(&b"hello"[..])
    ///     .with_static_header("content-type", "application/octet-stream");
    /// ```
    ///
    /// A local string must use [`Self::with_header`].
    ///
    /// ```compile_fail,E0597
    /// use coakka_http_runtime::Response;
    /// let local = String::from("one");
    /// let response = Response::bytes(Vec::new())
    ///     .with_static_header("x-label", &local);
    /// ```
    pub fn with_static_header(self, name: &'static str, value: &'static str) -> Self {
        self.push_header(|| {
            (
                Cow::Borrowed(name.as_bytes()),
                Cow::Borrowed(value.as_bytes()),
            )
        })
    }

    fn push_header(mut self, field: impl FnOnce() -> ResponseField) -> Self {
        // Preserve the old conversion boundary even for user-defined Into types.
        if self.headers.as_slice().len() == Self::MAX_HEADERS {
            self.overflow = true;
        } else {
            self.headers = self.headers.with_field(field());
        }
        self
    }
}

#[test]
fn second_header_moves_the_first_pair_without_copying_its_bytes() {
    let response = Response::bytes(&b""[..]);
    assert!(matches!(response.headers, ResponseHeaders::Empty));
    let name = b"x-test".to_vec();
    let value = b"first".to_vec();
    let original = (name.as_ptr(), value.as_ptr());
    let response = response.with_header(name, value);
    assert!(matches!(response.headers, ResponseHeaders::One(_)));
    let response = response.with_header("x-test", "second");
    let ResponseHeaders::Many(fields) = &response.headers else {
        panic!("expected an ordered list");
    };
    assert_eq!((fields[0].0.as_ptr(), fields[0].1.as_ptr()), original);
    assert_eq!(fields[1].1.as_ref(), b"second");
    assert_eq!(format!("{:?}", response.headers), format!("{fields:?}"));
}

#[test]
fn static_and_owned_fields_keep_their_storage_when_mixed() {
    static NAME: &str = "x-label";
    static VALUE: &str = "first";
    let response = Response::bytes(Vec::new()).with_static_header(NAME, VALUE);
    assert!(matches!(
        &response.headers,
        ResponseHeaders::One((Cow::Borrowed(_), Cow::Borrowed(_)))
    ));
    let owned = vec![0, 255];
    let original = owned.as_ptr();
    let response = response
        .with_header("x-binary", owned)
        .with_static_header(NAME, "");
    let fields = response.headers.as_slice();
    assert_eq!(fields[0].0.as_ptr(), NAME.as_ptr());
    assert_eq!(fields[0].1.as_ptr(), VALUE.as_ptr());
    assert_eq!(fields[1].1.as_ptr(), original);
    assert!(matches!(fields[1], (Cow::Owned(_), Cow::Owned(_))));
    assert!(matches!(fields[2], (Cow::Borrowed(_), Cow::Borrowed(_))));
    assert!(fields[2].1.is_empty());
}

#[test]
fn full_static_list_never_converts_an_extra_dynamic_field() {
    struct Unused;
    impl From<Unused> for Vec<u8> {
        fn from(_: Unused) -> Self {
            panic!("converted a refused field")
        }
    }
    let response = (0..Response::MAX_HEADERS).fold(Response::bytes(Vec::new()), |response, _| {
        response.with_static_header("x-label", "v")
    });
    let response = response.with_header(Unused, Unused);
    assert!(response.overflow);
    assert_eq!(response.headers.as_slice().len(), Response::MAX_HEADERS);
}

/// A subset of the immutable settings actually accepted by Core.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_header_count: u32,
    pub max_request_body_bytes: u64,
    pub max_response_body_bytes: u64,
    pub handler_timeout: Duration,
}

type RequestHandler = dyn Fn(Request) -> Response + RefUnwindSafe;
type NoInputHandler = dyn Fn() -> Response + RefUnwindSafe;

enum Handler {
    WithRequest(Box<RequestHandler>),
    WithoutRequest(Box<NoInputHandler>),
}

// One stack value. Only the registered handler is borrowed, never the Core
// event. Boxing the owned variant would add an allocation on ordinary routes.
#[allow(clippy::large_enum_variant)]
enum Invocation<'a> {
    WithRequest(&'a RequestHandler, Request),
    WithoutRequest(&'a NoInputHandler),
}

struct Route<'a> {
    method: &'a str,
    pattern: &'a str,
    handler: Handler,
}

#[derive(Default)]
pub struct Builder<'a> {
    listener: Option<&'a str>,
    cpu_policy: Option<CpuPolicy>,
    routes: Vec<Route<'a>>,
    overflow: bool,
}

impl<'a> Builder<'a> {
    /// A numeric socket address. Port zero requests a Core-assigned port.
    pub fn listen(mut self, address: &'a str) -> Self {
        self.listener = Some(address);
        self
    }

    /// Opt into Core's CPU policy for the current thread and its new children.
    /// Omit this call to inherit placement without opening a scope or requesting
    /// an execution preference. With a policy, Core selects up to two I/O loops.
    /// Inspect the result with [`Service::info`].
    ///
    /// On Linux, `AUTO` uses up to two allowed CPUs and `SINGLE` uses one.
    /// Other platforms currently inherit placement for `AUTO` and reject
    /// `SINGLE`. Matching nested scopes share placement. Conflicting policies
    /// fail at startup. Close on the starting thread to observe restore errors.
    pub fn cpu_policy(mut self, policy: CpuPolicy) -> Self {
        self.cpu_policy = Some(policy);
        self
    }

    pub fn get(
        self,
        path: &'a str,
        handler: impl Fn(Request) -> Response + RefUnwindSafe + 'static,
    ) -> Self {
        self.route("GET", path, handler)
    }

    /// Register a GET handler that needs no request data.
    ///
    /// Core still parses and routes the request. The reader checks the
    /// buffered event and releases it before calling the handler. It skips
    /// constructing a Rust [`Request`], including its headers and body.
    /// Use [`Self::get`] when any request data matters, including credentials.
    /// Response validation, panic handling and terminal events are unchanged.
    ///
    /// ```
    /// use coakka_http_runtime::{Response, Service};
    /// let builder = Service::builder().get_without_request("/health", || {
    ///     Response::bytes(&b"ok"[..]).with_static_header("content-type", "text/plain")
    /// });
    /// ```
    pub fn get_without_request(
        self,
        path: &'a str,
        handler: impl Fn() -> Response + RefUnwindSafe + 'static,
    ) -> Self {
        self.register("GET", path, || Handler::WithoutRequest(Box::new(handler)))
    }

    pub fn post(
        self,
        path: &'a str,
        handler: impl Fn(Request) -> Response + RefUnwindSafe + 'static,
    ) -> Self {
        self.route("POST", path, handler)
    }

    pub fn route(
        self,
        method: &'a str,
        pattern: &'a str,
        handler: impl Fn(Request) -> Response + RefUnwindSafe + 'static,
    ) -> Self {
        self.register(method, pattern, || Handler::WithRequest(Box::new(handler)))
    }

    fn register(
        mut self,
        method: &'a str,
        pattern: &'a str,
        handler: impl FnOnce() -> Handler,
    ) -> Self {
        if self.routes.len() == native::MAX_ROUTES {
            self.overflow = true;
        } else {
            self.routes.push(Route {
                method,
                pattern,
                handler: handler(),
            });
        }
        self
    }

    /// Core copies the declarations synchronously. Only handlers survive startup.
    pub fn start(self) -> Result<Service> {
        if self.overflow {
            return Err(Error::TooManyRoutes);
        }
        let address = self
            .listener
            .map(str::parse::<SocketAddr>)
            .transpose()
            .map_err(|_| Error::InvalidAddress)?;
        // The host ABI has separate address and port fields. A scoped IPv6
        // address cannot be represented by dropping its interface ID.
        if matches!(address, Some(SocketAddr::V6(v6)) if v6.scope_id() != 0) {
            return Err(Error::InvalidAddress);
        }
        let mut handlers = Vec::new();
        handlers.try_reserve_exact(self.routes.len())?;
        let core = native::Host::start(address, &self.routes, self.cpu_policy)?;
        handlers.extend(self.routes.into_iter().map(|route| route.handler));
        Ok(Service { core, handlers })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// The caller's wait elapsed without a native event.
    Idle,
    /// Core accepted the response. Peer receipt is independent.
    Responded,
    Cancelled,
    Terminal,
}

/// One caller owns all reads and lifecycle operations. No background Rust worker.
pub struct Service {
    core: native::Host,
    handlers: Vec<Handler>,
}

impl Service {
    pub fn builder<'a>() -> Builder<'a> {
        Builder::default()
    }

    pub fn port(&self) -> Result<u16> {
        self.core.port()
    }

    /// Read Core's selection and observed state. The selected count describes
    /// the startup decision. Check `execution.observed` before using live counts.
    pub fn info(&self) -> Result<ServiceInfo> {
        self.core.info()
    }

    pub fn limits(&self) -> Result<Limits> {
        self.core.limits()
    }

    /// Consume at most one event. `wait` bounds the native read only and must
    /// be 0 through 60 seconds in whole milliseconds. Handlers run on the
    /// calling thread and must return cooperatively. An unwinding handler
    /// panic or malformed response causes one generic 500 submission and
    /// returns the diagnostic to the caller. The reader remains usable.
    pub fn serve_once(&mut self, wait: Duration) -> Result<Event> {
        use native::Incoming;
        // Inspect the event and invocation in place. Keep the full owned
        // request out of terminal dispatch and the no-input panic boundary.
        let (exchange, result) = match self.core.take(wait, &self.handlers) {
            Err(error) => return Err(error),
            Ok(None) => return Ok(Event::Idle),
            Ok(Some(Incoming::Cancelled)) => return Ok(Event::Cancelled),
            Ok(Some(Incoming::Terminal)) => return Ok(Event::Terminal),
            Ok(Some(Incoming::Request {
                exchange,
                invocation: Err(error),
            })) => (exchange, Err(error)),
            Ok(Some(Incoming::Request {
                exchange,
                invocation: Ok(Invocation::WithRequest(handler, request)),
            })) => (
                exchange,
                catch_unwind(|| handler(request)).map_err(|_| Error::HandlerPanicked),
            ),
            Ok(Some(Incoming::Request {
                exchange,
                invocation: Ok(Invocation::WithoutRequest(handler)),
            })) => (
                exchange,
                catch_unwind(handler).map_err(|_| Error::HandlerPanicked),
            ),
        };
        match result.and_then(|response| self.core.respond(exchange, &response)) {
            Ok(()) => Ok(Event::Responded),
            // Only an invalid submission can be replaced here. Never
            // retry a stale exchange or guess a Core failure's cause.
            Err(Error::Core(status)) if status != Status::INVALID_ARGUMENT => {
                Err(Error::Core(status))
            }
            Err(error) => Err(self.core.error_reply(exchange, error)),
        }
    }

    /// Stop new admission. Keep driving `serve_once` while work remains.
    pub fn begin_drain(&mut self) -> Result<()> {
        self.core.begin_drain()
    }

    /// Inspect Core's drain barrier once without blocking the only reader.
    pub fn drain_state(&self) -> Result<DrainState> {
        self.core.drain_state()
    }

    /// Stop the native service. Queued terminal observations remain readable.
    pub fn stop(&mut self) -> Result<()> {
        self.core.stop()
    }

    /// Stop, join and destroy, then leave any CPU scope. A refused destroy
    /// preserves the service and scope for retry. Core may instead report a
    /// placement restoration error after destruction. Calling close again is safe.
    pub fn close(&mut self) -> Result<()> {
        self.core.close()?;
        self.handlers.clear();
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod support;
