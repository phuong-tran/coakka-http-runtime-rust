//! Black-box tests use the public Rust API and a real loopback peer.
mod support;
use coakka_http_runtime::{DrainState, Error, Event, Request, Response, Service, Status};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(2);
const GET: &[u8] = b"GET /hello HTTP/1.1\r\nHost: local\r\nConnection: close\r\n\r\n";

fn send(service: &Service, bytes: &[u8]) -> TcpStream {
    let address = ([127, 0, 0, 1], service.port().unwrap()).into();
    let mut stream = TcpStream::connect_timeout(&address, WAIT).unwrap();
    stream.set_read_timeout(Some(WAIT)).unwrap();
    stream.set_write_timeout(Some(WAIT)).unwrap();
    stream.write_all(bytes).unwrap();
    stream
}

fn receive(stream: TcpStream, code: u16, body: &[u8]) -> Vec<u8> {
    let mut wire = Vec::new();
    stream.take(8192).read_to_end(&mut wire).unwrap();
    assert!(
        wire.starts_with(format!("HTTP/1.1 {code} ").as_bytes()),
        "{wire:?}"
    );
    let end = wire.windows(4).position(|b| b == b"\r\n\r\n").unwrap() + 4;
    assert_eq!(&wire[end..], body);
    wire
}

fn service() -> Service {
    Service::builder()
        .listen("127.0.0.1:0")
        .get("/hello", |_| Response::text("hello"))
        .start()
        .unwrap()
}

#[test]
fn buffered_get_and_terminal_are_separate_events() {
    let mut server = service();
    assert_ne!(server.port().unwrap(), 0);
    assert!(server.limits().unwrap().max_request_body_bytes > 0);
    assert_eq!(server.serve_once(Duration::ZERO).unwrap(), Event::Idle);
    let client = send(&server, GET);
    assert_eq!(server.serve_once(WAIT).unwrap(), Event::Responded);
    let wire = receive(client, 200, b"hello");
    assert!(String::from_utf8_lossy(&wire)
        .to_ascii_lowercase()
        .contains("content-type: text/plain; charset=utf-8"));
    assert_eq!(server.serve_once(WAIT).unwrap(), Event::Terminal);
    server.begin_drain().unwrap();
    assert_eq!(server.drain_state().unwrap(), DrainState::Complete);
    server.stop().unwrap();
    server.close().unwrap();
    server.close().unwrap();
    assert!(matches!(server.port(), Err(Error::Closed)));
    assert!(matches!(server.serve_once(WAIT), Err(Error::Closed)));
}

#[test]
fn get_without_request_still_waits_for_the_body_and_preserves_other_bindings() {
    let mut server = Service::builder()
        .get("/echo", |request| {
            assert_eq!(request.query, [(b"key".to_vec(), Some(b"second".to_vec()))]);
            assert!(request.headers.iter().any(|(name, value)| {
                name.eq_ignore_ascii_case(b"x-check") && value == b"owned"
            }));
            Response::bytes(request.body)
        })
        .get_without_request("/fixed", || {
            Response::bytes(&b"fixed"[..])
                .with_static_header("content-type", "application/octet-stream")
        })
        .start()
        .unwrap();

    let fixed: &[u8] = b"GET /fixed?key=first HTTP/1.1\r\nHost: local\r\n\
        X-Check: ignored\r\nContent-Length: 4\r\nConnection: close\r\n\r\na\0b";
    let echo: &[u8] = b"GET /echo?key=second HTTP/1.1\r\nHost: local\r\n\
        X-Check: owned\r\nContent-Length: 3\r\nConnection: close\r\n\r\nx\0";
    for (prefix, expected) in [(fixed, &b"fixed"[..]), (echo, &b"x\0\xff"[..])] {
        // Both buffered routes wait until the last body byte arrives.
        let mut peer = send(&server, prefix);
        assert_eq!(
            server.serve_once(Duration::from_millis(3)).unwrap(),
            Event::Idle
        );
        peer.write_all(b"\xff").unwrap();
        assert_eq!(server.serve_once(WAIT).unwrap(), Event::Responded);
        receive(peer, 200, expected);
        assert_eq!(server.serve_once(WAIT).unwrap(), Event::Terminal);
        assert_eq!(server.serve_once(Duration::ZERO).unwrap(), Event::Idle);
    }
    server.begin_drain().unwrap();
    assert_eq!(server.drain_state().unwrap(), DrainState::Complete);
    server.close().unwrap();
}

#[test]
fn empty_post_finishes_once_after_each_header_split() {
    const POST: &[u8] =
        b"POST /body HTTP/1.1\r\nHost: local\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    let mut server = Service::builder()
        .listen("127.0.0.1:0")
        .post("/body", |request| {
            assert!(request.body.is_empty());
            Response::text("done")
        })
        .start()
        .unwrap();

    for split in 1..POST.len() {
        let mut peer = send(&server, &POST[..split]);
        // An incomplete head cannot trigger the handler. TCP may still coalesce
        // the writes, so the Core parser tests own exact read-boundary coverage.
        let before = server.serve_once(Duration::from_millis(3)).unwrap();
        assert_eq!(before, Event::Idle, "premature event at split {split}");
        peer.write_all(&POST[split..]).unwrap();
        let reply = server.serve_once(WAIT).unwrap();
        assert_eq!(reply, Event::Responded, "missing reply at split {split}");
        receive(peer, 200, b"done");
        assert_eq!(server.serve_once(WAIT).unwrap(), Event::Terminal);
        assert_eq!(server.serve_once(Duration::ZERO).unwrap(), Event::Idle);
    }
    server.begin_drain().unwrap();
    assert_eq!(server.drain_state().unwrap(), DrainState::Complete);
    server.stop().unwrap();
    server.close().unwrap();
}

#[test]
fn captured_binding_preserves_binary_fields_and_duplicates() {
    let (tx, rx) = std::sync::mpsc::sync_channel::<Request>(1);
    let mut server = Service::builder()
        .get("/items/{id}", |_| Response::text("other handler"))
        .post("/items/{id}", move |request| {
            let response = Response::bytes(request.body.clone())
                .with_status(201)
                .with_header("X-A", "done");
            tx.send(request).unwrap();
            response
        })
        .start()
        .unwrap();
    let client = send(&server, b"POST /items/42?x=one&x=&flag HTTP/1.1\r\nHost: local\r\nConnection: close\r\nX-A: one\r\nX-A: two\r\nContent-Length: 4\r\nContent-Type: application/octet-stream\r\n\r\na\x00b\xff");
    assert_eq!(server.serve_once(WAIT).unwrap(), Event::Responded);
    receive(client, 201, b"a\x00b\xff");
    server.close().unwrap();
    // Reading after destruction detects any accidental borrowed projection.
    let request = rx.recv_timeout(WAIT).unwrap();
    assert_eq!(request.body, b"a\x00b\xff");
    assert_eq!(request.method, b"POST");
    assert_eq!(request.target, b"/items/42?x=one&x=&flag");
    assert_eq!(request.path_parameters, [(b"id".to_vec(), b"42".to_vec())]);
    assert_eq!(
        request.query,
        [
            (b"x".to_vec(), Some(b"one".to_vec())),
            (b"x".to_vec(), Some(vec![])),
            (b"flag".to_vec(), None),
        ]
    );
    let values: Vec<_> = request
        .headers
        .iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case(b"x-a"))
        .map(|(_, v)| v.as_slice())
        .collect();
    assert_eq!(values, [b"one", b"two"]);
}

#[test]
fn failed_start_releases_listener_owner() {
    let occupied = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = occupied.local_addr().unwrap().to_string();
    match Service::builder().listen(&address).start() {
        Err(Error::Start(issue)) => {
            assert_ne!(issue.status.raw(), 0);
            assert_ne!(issue.reason, 0);
            assert!(!issue.detail.is_empty());
        }
        _ => panic!("expected a typed listener refusal"),
    }
    drop(occupied);
    let server = Service::builder().listen(&address).start().unwrap();
    drop(server);
    TcpListener::bind(address).unwrap();
}

#[test]
fn route_rejection_preserves_cores_failure() {
    let candidate = Service::builder()
        .get("bad", |_| Response::text("unused"))
        .start();
    match candidate {
        Err(Error::Create {
            status,
            route_index,
        }) => {
            assert_eq!(status.name(), "invalid_pattern");
            assert_eq!(route_index, Some(0));
        }
        _ => panic!("expected native pattern refusal"),
    }
}

#[test]
fn application_failures_dont_cross_the_wire_or_poison_the_reader() {
    let mut server = Service::builder()
        .get("/panic", |_| panic!("private diagnostic"))
        .get("/invalid", |_| {
            Response::text("private diagnostic").with_status(101)
        })
        .get_without_request("/panic-no-input", || panic!("private diagnostic"))
        .get_without_request("/invalid-no-input", || {
            Response::text("private diagnostic").with_status(101)
        })
        .get("/hello", |_| Response::text("healthy"))
        .start()
        .unwrap();
    for path in ["panic", "invalid", "panic-no-input", "invalid-no-input"] {
        let client = send(
            &server,
            format!("GET /{path} HTTP/1.1\r\nHost: local\r\nConnection: close\r\n\r\n").as_bytes(),
        );
        let failure = server.serve_once(WAIT).unwrap_err();
        match path {
            "panic" | "panic-no-input" => assert!(matches!(failure, Error::HandlerPanicked)),
            _ => assert!(matches!(failure, Error::Core(Status::INVALID_ARGUMENT))),
        }
        receive(client, 500, b"Internal Server Error\n");
        assert_eq!(server.serve_once(WAIT).unwrap(), Event::Terminal);

        let client = send(&server, GET);
        assert_eq!(server.serve_once(WAIT).unwrap(), Event::Responded);
        receive(client, 200, b"healthy");
        assert_eq!(server.serve_once(WAIT).unwrap(), Event::Terminal);
        assert_eq!(server.serve_once(Duration::ZERO).unwrap(), Event::Idle);
    }
    server.close().unwrap();
}

#[test]
fn unmatched_route_stays_in_core() {
    let mut server = service();
    let mut peer = send(
        &server,
        b"GET /unknown HTTP/1.1\r\nHost: local\r\nConnection: close\r\n\r\n",
    );
    let mut status = [0; 13];
    peer.read_exact(&mut status).unwrap();
    assert_eq!(&status, b"HTTP/1.1 404 ");
    server.close().unwrap();
}

#[test]
fn response_headers_preserve_order_at_storage_boundaries() {
    for count in [0, 1, 2, 100] {
        let mut server = Service::builder()
            .get("/hello", move |_| {
                let mut response = Response::bytes(&b"body"[..]);
                for index in 0..count {
                    response = response.with_header("X-Order", format!("field-{index}"));
                }
                response
            })
            .start()
            .unwrap();
        let peer = send(&server, GET);
        assert_eq!(server.serve_once(WAIT).unwrap(), Event::Responded);
        let wire = receive(peer, 200, b"body");
        let text = String::from_utf8(wire).unwrap();
        let actual: Vec<_> = text
            .lines()
            .filter_map(|line| line.split_once(':'))
            .filter(|(name, _)| name.eq_ignore_ascii_case("X-Order"))
            .map(|(_, value)| value.trim())
            .collect();
        let expected: Vec<_> = (0..count).map(|index| format!("field-{index}")).collect();
        assert_eq!(actual, expected);
        assert_eq!(server.serve_once(WAIT).unwrap(), Event::Terminal);
        server.close().unwrap();
    }
}

fn header_reply(
    handler: impl Fn(Request) -> Response + std::panic::RefUnwindSafe + 'static,
    expect_overflow: bool,
) -> String {
    let mut server = Service::builder().get("/hello", handler).start().unwrap();
    let peer = send(&server, GET);
    let wire = if expect_overflow {
        assert!(matches!(
            server.serve_once(WAIT),
            Err(Error::TooManyHeaders)
        ));
        receive(peer, 500, b"Internal Server Error\n")
    } else {
        assert_eq!(server.serve_once(WAIT).unwrap(), Event::Responded);
        receive(peer, 200, b"body")
    };
    assert_eq!(server.serve_once(WAIT).unwrap(), Event::Terminal);
    assert_eq!(server.serve_once(Duration::ZERO).unwrap(), Event::Idle);
    server.close().unwrap();
    String::from_utf8(wire).unwrap()
}

#[test]
fn static_header_matches_the_owned_header_on_the_wire() {
    let owned = header_reply(
        |_| Response::bytes(&b"body"[..]).with_header("content-type", "application/octet-stream"),
        false,
    );
    let literal = header_reply(
        |_| {
            Response::bytes(&b"body"[..])
                .with_static_header("content-type", "application/octet-stream")
        },
        false,
    );
    assert!(owned
        .to_ascii_lowercase()
        .contains("\r\ncontent-type: application/octet-stream\r\n"));
    // Core can stamp the two replies on different sides of a second.
    let without_date = |wire: &str| {
        wire.split_inclusive('\n')
            .filter(|line| {
                !line
                    .get(..5)
                    .is_some_and(|key| key.eq_ignore_ascii_case("date:"))
            })
            .collect::<String>()
    };
    assert_eq!(without_date(&literal), without_date(&owned));
}

#[test]
fn static_and_local_headers_preserve_duplicate_order() {
    let wire = header_reply(
        |_| {
            let name = String::from("X-Order");
            let value = String::from("second");
            Response::bytes(&b"body"[..])
                .with_static_header("X-Order", "first")
                .with_header(name.as_str(), value.as_str())
                .with_static_header("X-Order", "third")
                .with_header(name, String::from("fourth"))
        },
        false,
    );
    let values: Vec<_> = wire
        .lines()
        .filter_map(|line| line.split_once(':'))
        .filter(|(name, _)| name.eq_ignore_ascii_case("X-Order"))
        .map(|(_, value)| value.trim())
        .collect();
    assert_eq!(values, ["first", "second", "third", "fourth"]);
}

#[test]
fn static_headers_share_the_response_limit_and_never_leak_a_prefix() {
    for count in [100, 101] {
        let wire = header_reply(
            move |_| {
                let response = Response::bytes(&b"body"[..]).with_header("X-Order", "owned");
                (1..count).fold(response, |reply, _| {
                    reply.with_static_header("X-Order", "static")
                })
            },
            count == 101,
        )
        .to_ascii_lowercase();
        if count == 100 {
            assert_eq!(wire.matches("\r\nx-order: owned\r\n").count(), 1);
            assert_eq!(wire.matches("\r\nx-order: static").count(), 99);
        } else {
            assert!(!wire.contains("x-order:"));
        }
    }
}

#[test]
fn descriptor_overflow_never_submits_a_partial_response() {
    let mut server = Service::builder()
        .get("/hello", |_| {
            (0..=100).fold(Response::bytes(Vec::new()), |response, _| {
                response.with_header("X-Partial", "must not escape")
            })
        })
        .start()
        .unwrap();
    let peer = send(&server, GET);
    assert!(matches!(
        server.serve_once(WAIT),
        Err(Error::TooManyHeaders)
    ));
    let wire = receive(peer, 500, b"Internal Server Error\n");
    assert!(!String::from_utf8_lossy(&wire).contains("must not escape"));
    assert_eq!(server.serve_once(WAIT).unwrap(), Event::Terminal);
    server.close().unwrap();
}

#[test]
fn invalid_input_does_not_consume_events() {
    assert!(matches!(
        Service::builder().listen("localhost").start(),
        Err(Error::InvalidAddress)
    ));
    let mut server = service();
    let peer = send(&server, GET);
    for wait in [
        Duration::from_nanos(1),
        Duration::from_millis(60_001),
        Duration::MAX,
    ] {
        assert!(matches!(server.serve_once(wait), Err(Error::InvalidWait)));
    }
    assert_eq!(server.serve_once(WAIT).unwrap(), Event::Responded);
    receive(peer, 200, b"hello");
    server.close().unwrap();
}

#[test]
fn repeated_turns_and_close_release_the_port() {
    for _ in 0..8 {
        let mut server = service();
        for _ in 0..16 {
            let peer = send(&server, GET);
            assert_eq!(server.serve_once(WAIT).unwrap(), Event::Responded);
            receive(peer, 200, b"hello");
            assert_eq!(server.serve_once(WAIT).unwrap(), Event::Terminal);
        }
        let port = server.port().unwrap();
        server.close().unwrap();
        let mut next = Service::builder()
            .listen(&format!("127.0.0.1:{port}"))
            .start()
            .unwrap();
        assert_eq!(next.port().unwrap(), port);
        next.close().unwrap();
    }
}

#[test]
fn two_live_peers_receive_only_their_own_response() {
    let mut server = Service::builder()
        .get("/resource/{id}", |request| Response::bytes(request.target))
        .start()
        .unwrap();
    let first = send(
        &server,
        b"GET /resource/a HTTP/1.1\r\nHost: local\r\nConnection: close\r\n\r\n",
    );
    let second = send(
        &server,
        b"GET /resource/b HTTP/1.1\r\nHost: local\r\nConnection: close\r\n\r\n",
    );
    let mut accepted = 0;
    let mut finished = 0;
    for _ in 0..4 {
        match server.serve_once(WAIT).unwrap() {
            Event::Responded => accepted += 1,
            Event::Terminal => finished += 1,
            other => panic!("unexpected event {other:?}"),
        }
    }
    assert_eq!((accepted, finished), (2, 2));
    receive(second, 200, b"/resource/b");
    receive(first, 200, b"/resource/a");
    server.close().unwrap();
}
