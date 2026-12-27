use super::*;
use crate::Service;
use std::io::Write;
use std::net::TcpStream;

const WAIT: Duration = Duration::from_secs(2);

fn admitted() -> (Service, TcpStream, coakka_http_host_exchange_t) {
    admitted_with(Service::builder())
}

fn admitted_with(builder: crate::Builder<'_>) -> (Service, TcpStream, coakka_http_host_exchange_t) {
    let mut service = builder.get("/", |_| unreachable!()).start().unwrap();
    let address = ([127, 0, 0, 1], service.port().unwrap()).into();
    let mut peer = TcpStream::connect_timeout(&address, WAIT).unwrap();
    peer.set_write_timeout(Some(WAIT)).unwrap();
    peer.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    let Some(Incoming::Request {
        exchange,
        invocation: Ok(Invocation::WithRequest(_, request)),
    }) = service.core.take(WAIT, &service.handlers).unwrap()
    else {
        panic!("missing admitted request");
    };
    assert_eq!(request.target, b"/");
    assert!(!service.core.leased);
    (service, peer, exchange)
}

#[test]
fn terminal_after_peer_disconnect_makes_reply_stale() {
    let (mut service, peer, exchange) = admitted();
    drop(peer);
    assert!(matches!(
        service.core.take(WAIT, &service.handlers),
        Ok(Some(Incoming::Terminal))
    ));
    assert!(matches!(
        service.core.respond(exchange, &Response::text("late")),
        Err(Error::Core(Status::STALE_EXCHANGE))
    ));
    service.close().unwrap();
}

#[test]
fn stop_during_drain_preserves_abort_and_closed_status() {
    let (mut service, _peer, exchange) = admitted();
    assert!(matches!(
        service.drain_state(),
        Err(Error::Drain {
            state: DrainState::NotStarted,
            ..
        })
    ));
    service.begin_drain().unwrap();
    assert_eq!(service.drain_state().unwrap(), DrainState::Pending);
    service.stop().unwrap();
    assert!(matches!(
        service.drain_state(),
        Err(Error::Drain {
            status: Status::CLOSED,
            state: DrainState::Aborted
        })
    ));
    assert!(matches!(
        service.core.respond(exchange, &Response::text("late")),
        Err(Error::Core(Status::CLOSED))
    ));
    service.close().unwrap();
}

#[test]
fn held_terminal_blocks_destroy_then_retry_succeeds() {
    check_destroy_retry(Service::builder(), false);
}

#[test]
fn refused_destroy_preserves_cpu_scope_until_retry() {
    check_destroy_retry(Service::builder().cpu_policy(CpuPolicy::AUTO), true);
}

fn check_destroy_retry(builder: crate::Builder<'_>, scoped: bool) {
    let (mut service, _peer, exchange) = admitted_with(builder);
    service
        .core
        .respond(exchange, &Response::text("done"))
        .unwrap();
    let owner = service.core.service;
    let mut held = coakka_http_host_request_event_t::default();
    // SAFETY: deliberately hold a second, fixture-owned lease outside the
    // reader slot. No other take overlaps it. Core must preserve the owner.
    unsafe {
        coakka_http_host_request_event_init(&mut held);
        check(coakka_http_host_take_request(owner, 2000, &mut held)).unwrap();
    }
    assert_eq!(held.kind, RUST_HTTP_TERMINAL);
    let refusal = service.close();
    assert!(matches!(refusal, Err(Error::Core(_))));
    assert_eq!(service.core.service, owner);
    assert_eq!(service.handlers.len(), 1);
    assert_eq!(service.core.cpu.is_some(), scoped);
    #[cfg(target_os = "linux")]
    if scoped {
        assert!(
            matches!(CpuScope::enter(CpuPolicy::SINGLE), Err(Error::Start(issue)) if issue.status == Status::INVALID_ARGUMENT)
        );
    }
    // SAFETY: the refused destroy preserved this very owner and its lease.
    check(unsafe { coakka_http_host_release_request(owner, &mut held) }).unwrap();
    service.close().unwrap();
    assert!(service.core.service.is_null());
    assert!(service.handlers.is_empty());
    assert!(service.core.cpu.is_none());
    #[cfg(target_os = "linux")]
    if scoped {
        CpuScope::enter(CpuPolicy::SINGLE).unwrap().leave().unwrap();
    }
}

#[test]
fn unknown_status_keeps_the_number() {
    let status = Status(81_234);
    assert_eq!(status.name(), "unknown");
    assert_eq!(status.raw(), 81_234);
}

#[test]
fn mismatched_abi_is_rejected_before_record_calls() {
    let wrong = RUST_HTTP_ABI + 1;
    assert!(
        matches!(Host::check_abi(wrong), Err(Error::AbiMismatch {expected: RUST_HTTP_ABI, loaded}) if loaded == wrong)
    );
}

#[test]
fn route_storage_stops_at_the_sdk_bound() {
    let mut builder = Service::builder();
    for _ in 0..=MAX_ROUTES {
        builder = builder.get("/", |_| unreachable!());
    }
    assert_eq!(builder.routes.len(), MAX_ROUTES);
    assert!(matches!(builder.start(), Err(Error::TooManyRoutes)));
}

#[test]
fn refused_error_reply_preserves_the_original_failure() {
    let (mut service, peer, exchange) = admitted();
    drop(peer);
    assert!(matches!(
        service.core.take(WAIT, &service.handlers),
        Ok(Some(Incoming::Terminal))
    ));
    let error = service.core.error_reply(exchange, Error::HandlerPanicked);
    assert!(
        matches!(error, Error::ErrorReply {cause, status: Status::STALE_EXCHANGE}
        if matches!(*cause, Error::HandlerPanicked))
    );
    service.close().unwrap();
}

#[test]
fn static_header_preserves_core_refusal_and_exchange_identity() {
    let (mut service, _peer, exchange) = admitted();
    let response = Response::bytes(&b"accepted"[..])
        .with_static_header("content-type", "application/octet-stream");
    let invalid = Response::bytes(&b"refused"[..])
        .with_static_header("content-type", "application/octet-stream")
        .with_status(101);
    assert!(matches!(
        service.core.respond(exchange, &invalid),
        Err(Error::Core(Status::INVALID_ARGUMENT))
    ));
    service.core.respond(exchange, &response).unwrap();
    assert!(matches!(
        service.core.take(WAIT, &service.handlers),
        Ok(Some(Incoming::Terminal))
    ));
    assert!(matches!(
        service.core.respond(exchange, &response),
        Err(Error::Core(Status::STALE_EXCHANGE))
    ));
    assert!(service
        .core
        .take(Duration::ZERO, &service.handlers)
        .unwrap()
        .is_none());
    service.close().unwrap();
}

#[test]
fn missing_handler_returns_the_exchange_after_releasing_the_event() {
    let mut service = Service::builder()
        .get_without_request("/", || unreachable!())
        .start()
        .unwrap();
    let address = ([127, 0, 0, 1], service.port().unwrap()).into();
    let mut peer = TcpStream::connect_timeout(&address, WAIT).unwrap();
    peer.set_write_timeout(Some(WAIT)).unwrap();
    peer.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .unwrap();
    let Some(Incoming::Request {
        exchange,
        invocation: Err(error),
    }) = service.core.take(WAIT, &[]).unwrap()
    else {
        panic!("expected binding refusal");
    };
    assert!(!service.core.leased);
    assert!(matches!(
        service.core.error_reply(exchange, error),
        Error::Projection("unknown binding")
    ));
    assert_eq!(service.serve_once(WAIT).unwrap(), crate::Event::Terminal);
    service.close().unwrap();
}

#[test]
fn no_input_route_obeys_the_shared_route_bound() {
    let mut builder = Service::builder();
    for _ in 0..MAX_ROUTES {
        builder = builder.get("/", |_| unreachable!());
    }
    builder = builder.get_without_request("/extra", || unreachable!());
    assert_eq!(builder.routes.len(), MAX_ROUTES);
    assert!(matches!(builder.start(), Err(Error::TooManyRoutes)));
}
