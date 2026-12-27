//! Public API contracts on a loopback listener, without private headers.
use coakka_http_runtime::*;
use std::{
    io::{Read, Write},
    net::TcpStream,
    time::{Duration, Instant},
};

const WAIT: Duration = Duration::from_secs(3);
const GET: &[u8] = b"GET /hello HTTP/1.1\r\nHost: local\r\nConnection: close\r\n\r\n";
fn local() -> Configuration {
    Configuration {
        bind_address: b"127.0.0.1".to_vec(),
        port: Some(0),
        ..Default::default()
    }
}
fn route(method: &str, path: &str) -> RouteSpec {
    RouteSpec {
        route_id: Some(7),
        handler_binding_id: Some(17),
        method: method.into(),
        encoded_path_pattern: path.into(),
        ..Default::default()
    }
}
fn connect(runtime: &Runtime, request: &[u8]) -> TcpStream {
    let mut peer =
        TcpStream::connect_timeout(&([127, 0, 0, 1], runtime.port().unwrap()).into(), WAIT)
            .unwrap();
    peer.set_read_timeout(Some(WAIT)).unwrap();
    peer.set_write_timeout(Some(WAIT)).unwrap();
    peer.write_all(request).unwrap();
    peer
}
fn read(mut peer: TcpStream) -> Vec<u8> {
    let mut response = Vec::new();
    peer.read_to_end(&mut response).unwrap();
    assert!(response.starts_with(b"HTTP/1.1 200"), "{response:?}");
    response
}
fn event(runtime: &mut Runtime) -> RequestEvent {
    runtime.take(WAIT).unwrap().expect("event")
}
fn head(runtime: &mut Runtime) -> (Exchange, RequestHead) {
    let e = event(runtime);
    match e.kind {
        RequestKind::Head(h) => (e.exchange, h),
        _ => panic!("expected head"),
    }
}
fn writable(a: &mut Runtime, key: Exchange) {
    let ready = event(a);
    assert_eq!(ready.exchange, key);
    assert!(matches!(ready.kind, RequestKind::Writable));
}
fn terminal(runtime: &mut Runtime, key: Exchange) {
    let e = event(runtime);
    assert_eq!(e.exchange, key);
    assert!(matches!(e.kind, RequestKind::Terminal));
}
#[test]
fn accepted_limits_identity_and_shutdown() -> Result<()> {
    let features = Runtime::features()?;
    let info = Runtime::runtime_info()?;
    assert_eq!(info.features, features);
    assert_eq!(info.abi_version, 10);
    assert!(
        Runtime::plan(&ServicePlanRequest {
            required_capabilities: Some(Capabilities::INBOUND),
            adapter_capabilities: Some(features)
        })?
        .supported
    );
    let mut config = local();
    config.cpu_policy = Some(CpuPolicy::AUTO);
    config.limits.handler_timeout_ms = Some(4200);
    config.execution = Some(ExecutionOptions {
        mode: Some(ExecutionMode::EXACT),
        event_loop_count: Some(1),
    });
    let mut a = Runtime::start(&config, &[route("GET", "/hello")])?;
    assert_eq!(a.cpu_info()?.unwrap().requested_policy, CpuPolicy::AUTO);
    assert_eq!(a.info()?.selection.selected_count, 1);
    assert_eq!(a.limits()?.handler_timeout_ms, 4200);
    assert!(a.limits()?.max_routes > 0);
    assert!(a.probe_liveness(Duration::from_millis(500))?.ready);
    assert!(a.take(Duration::ZERO)?.is_none());
    assert!(matches!(
        a.take(Duration::from_nanos(1)),
        Err(Error::InvalidWait)
    ));
    let peer = connect(&a, GET);
    let (key, h) = head(&mut a);
    assert_eq!(h.delivery, RequestBodyDelivery::INLINE);
    assert_eq!(h.route_id, 7);
    assert!(!a.cancelled(key)?);
    let mut b = Runtime::start(&local(), &[route("GET", "/hello")])?;
    assert!(matches!(
        b.respond(key, &Response::text("wrong")),
        Err(Error::Projection(_))
    ));
    b.close()?;
    a.respond(key, &Response::text("right"))?;
    assert!(read(peer).ends_with(b"right"));
    terminal(&mut a, key);
    assert!(matches!(
        a.respond(key, &Response::text("again")),
        Err(Error::Core(Status::STALE_EXCHANGE))
    ));
    a.begin_drain()?;
    assert_eq!(a.wait_drained(WAIT)?, DrainState::Complete);
    a.stop()?;
    a.close()?;
    a.close()?;
    assert!(matches!(a.health(), Err(Error::Closed)));
    assert_eq!(h.request.target, b"/hello");
    Ok(())
}
#[test]
fn streamed_upload_owns_data_trailers_and_terminal() -> Result<()> {
    let mut spec = route("POST", "/upload");
    spec.flags = Some(RouteFlags::STREAMING_REQUEST);
    let mut a = Runtime::start(&local(), &[spec])?;
    let peer=connect(&a,b"POST /upload HTTP/1.1\r\nHost: local\r\nTransfer-Encoding: chunked\r\nTrailer: x-last\r\nConnection: close\r\n\r\n3\r\na\0b\r\n0\r\nx-last: yes\r\n\r\n");
    let (key, h) = head(&mut a);
    assert_eq!(h.delivery, RequestBodyDelivery::STREAM);
    let mut body = Vec::new();
    let mut trailers = None;
    loop {
        let e = event(&mut a);
        assert_eq!(e.exchange, key);
        match e.kind {
            RequestKind::Data(bytes) => {
                assert!(trailers.is_none());
                body.extend(bytes);
            }
            RequestKind::Trailers(items) => {
                assert!(trailers.replace(items).is_none());
            }
            RequestKind::End => break,
            _ => panic!("unexpected upload event"),
        }
    }
    assert_eq!(body, b"a\0b");
    assert_eq!(trailers, Some(vec![(b"x-last".to_vec(), b"yes".to_vec())]));
    a.start_stream(key, 200, &[(b"x-part".to_vec(), b"1".to_vec())])?;
    writable(&mut a, key);
    a.write_stream(key, &body)?;
    a.finish_stream(key, &[(b"x-done".to_vec(), b"true".to_vec())])?;
    let bytes = read(peer);
    assert!(bytes.windows(3).any(|w| w == body));
    assert!(String::from_utf8_lossy(&bytes)
        .to_lowercase()
        .contains("x-done: true"));
    terminal(&mut a, key);
    a.close()
}
#[test]
fn sse_preserves_empty_id_and_explicit_retry() -> Result<()> {
    let mut a = Runtime::start(&local(), &[route("GET", "/hello")])?;
    let peer = connect(&a, GET);
    let (key, _) = head(&mut a);
    a.start_sse(key, &[])?;
    writable(&mut a, key);
    a.write_sse(
        key,
        &SseEvent {
            data: b"first\nsecond",
            event_type: Some(b"change"),
            id: Some(b""),
            retry_ms: Some(250),
        },
    )?;
    a.finish_stream(key, &[])?;
    let bytes = read(peer);
    let wire = String::from_utf8_lossy(&bytes);
    for token in [
        "text/event-stream",
        "id:",
        "change",
        "first",
        "second",
        "250",
    ] {
        assert!(wire.contains(token), "{wire}");
    }
    terminal(&mut a, key);
    a.close()
}
#[test]
fn captured_binding_and_publication_replay() -> Result<()> {
    let mut a = Runtime::start(&local(), &[route("GET", "/hello")])?;
    let peer = connect(&a, GET);
    let (key, h) = head(&mut a);
    let op = RebindRequest {
        activation_id: Some(1),
        expected_route_generation: Some(h.route_generation),
        route_id: Some(7),
        expected_binding_revision: Some(h.binding_revision),
        new_handler_binding_id: Some(23),
    };
    let first = a.rebind(&op)?;
    assert_eq!(first.value.code, ControlCode::APPLIED, "{first:?}");
    assert!(first.value.changed);
    assert_eq!(
        first.value.request_retirement.state,
        RequestRetirementState::CAPTURED
    );
    let replay = a.rebind(&op)?;
    assert!(replay.value.replayed);
    assert_eq!(
        replay.value.effective_binding_revision,
        first.value.effective_binding_revision
    );
    a.respond(key, &Response::text("first"))?;
    assert!(read(peer).ends_with(b"first"));
    terminal(&mut a, key);

    // Exchange completion and retirement of the previous binding are separate
    // observations. Replay the original activation to ask Core for a fresh
    // retirement snapshot before submitting a different activation.
    let deadline = Instant::now() + WAIT;
    loop {
        let observed = a.rebind(&op)?;
        assert_eq!(observed.status, Status::OK);
        assert_eq!(observed.value.code, ControlCode::APPLIED);
        assert!(observed.value.replayed);
        assert_eq!(
            observed.value.effective_binding_revision,
            first.value.effective_binding_revision
        );
        let proof = observed.value.request_retirement;
        if proof.state == RequestRetirementState::QUIESCENT {
            assert_eq!(proof.code, RequestRetirementCode::OBSERVED);
            assert!(proof.sources > 0);
            assert_eq!(proof.quiescent_sources, proof.sources);
            break;
        }
        assert!(
            Instant::now() < deadline,
            "binding did not retire: {proof:?}"
        );
        assert!(a.take(Duration::from_millis(20))?.is_none());
    }
    let snapshot = a.route_snapshot()?;
    assert_eq!(snapshot.routes[0].handler_binding_id, 23);
    let i = snapshot.identity;
    let op = PublicationRequest {
        activation_id: Some(2),
        expected_route_generation: Some(i.route_generation),
        expected_metadata_generation: Some(i.metadata_generation),
        expected_binding_change_sequence: Some(i.binding_change_sequence),
        routes: vec![route("GET", "/next")],
    };
    let published = a.publish_routes(&op)?;
    assert_eq!(published.value.code, ControlCode::APPLIED, "{published:?}");
    assert!(a.publish_routes(&op)?.value.replayed);
    let peer = connect(
        &a,
        b"GET /next HTTP/1.1\r\nHost: local\r\nConnection: close\r\n\r\n",
    );
    let (key, new) = head(&mut a);
    assert_eq!(
        new.route_generation,
        published.value.effective_route_generation
    );
    a.respond(key, &Response::text("new"))?;
    assert!(read(peer).ends_with(b"new"));
    terminal(&mut a, key);
    a.close()
}
#[test]
fn metadata_is_copied_and_schema_indices_are_checked() -> Result<()> {
    let mut r = route("GET", "/hello");
    let array = ApiSchema {
        kind: Some(ApiSchemaKind::ARRAY),
        items: Some(SchemaId(0)),
        ..Default::default()
    };
    r.api_metadata = Some(RouteApiMetadata {
        operation_id: b"hello".to_vec(),
        schemas: vec![array],
        responses: vec![ApiResponse {
            selector: Some(ApiResponseSelector::STATUS),
            status_code: Some(200),
            description: b"Values".to_vec(),
            content: vec![ApiMediaType {
                media_type: b"application/json".to_vec(),
                schema: Some(SchemaId(1)),
                ..Default::default()
            }],
            ..Default::default()
        }],
        schema_definitions: vec![ApiSchemaDefinition {
            name: b"Values".to_vec(),
            schema: Some(SchemaId(1)),
        }],
        ..Default::default()
    });
    assert!(matches!(
        Runtime::start(&local(), std::slice::from_ref(&r)),
        Err(Error::Projection(_))
    ));
    r.api_metadata.as_mut().unwrap().schemas.insert(
        0,
        ApiSchema {
            kind: Some(ApiSchemaKind::STRING),
            ..Default::default()
        },
    );
    let mut a = Runtime::start(&local(), &[r])?;
    assert_eq!(a.route_snapshot()?.identity.route_count, 1);
    a.close()
}
#[test]
fn live_monitor_keeps_effective_state_on_refusal() -> Result<()> {
    let mut c = local();
    c.monitor = MonitorOptions {
        event_capacity: Some(16),
        max_events_per_read: Some(4),
        initial_collection: Some(MonitorCollection::AGGREGATES_AND_EVENTS),
        categories: Some(MonitorCategory::LIFECYCLE),
        signal_reserved: Some(true),
        ..Default::default()
    };
    let mut a = Runtime::start(&c, &[route("GET", "/hello")])?;
    let before = a.monitor_config()?;
    assert!(a.monitor_enabled()?);
    let page = a.monitor_read(0, 4)?;
    assert_eq!(page.page.count as usize, page.events.len());
    let policy = MonitorPolicyOptions {
        collection: Some(MonitorCollection::AGGREGATES),
        notification: Some(MonitorNotification::POLL),
        latency: Some(before.policy.latency),
        active_event_capacity: Some(0),
        aggregate_categories: Some(MonitorCategory::LIFECYCLE),
        event_categories: Some(MonitorCategory::NONE),
    };
    let applied = a.monitor_apply(before.generation, &policy)?;
    assert_eq!(
        applied.value.reason,
        MonitorApplyReason::APPLIED,
        "{applied:?}"
    );
    let after = a.monitor_snapshot()?.config;
    assert_eq!(after, applied.value.effective);
    let refused = a.monitor_apply(before.generation, &policy)?;
    assert!(!refused.value.changed);
    assert_eq!(a.monitor_config()?, after);
    a.close()
}
#[test]
fn outbound_call_keeps_body_and_peer_identity() -> Result<()> {
    let mut server = Runtime::start(&local(), &[route("POST", "/hello")])?;
    let mut c = local();
    let endpoint = OutboundEndpoint {
        node_id: b"node".to_vec(),
        connect_host: b"127.0.0.1".to_vec(),
        connect_port: Some(server.port()?),
        http_authority: b"local".to_vec(),
        security: Some(Security::PLAINTEXT),
        available: Some(1),
        weight: Some(1),
        ..Default::default()
    };
    c.outbound_targets.push(OutboundTarget {
        name: b"peer".to_vec(),
        generation: Some(1),
        strategy: Some(OutboundStrategy::SINGLE_OWNER),
        endpoints: vec![endpoint],
    });
    let mut client = Runtime::start(&c, &[])?;
    let call = client.submit_outbound(&OutboundRequest {
        logical_target: b"peer",
        method: b"POST",
        target: b"/hello",
        body: b"x\0y",
        timeout_ms: Some(2500),
        ..Default::default()
    })?;
    let (key, h) = head(&mut server);
    assert_eq!(h.request.body, b"x\0y");
    server.respond(
        key,
        &Response::bytes(h.request.body).with_header("x-label", "hello"),
    )?;
    let result = client.take_outbound(WAIT)?.unwrap();
    assert_eq!(result.call, call);
    assert_eq!(result.reason, OutboundReason::RESPONSE, "{result:?}");
    assert_eq!(result.response_status, 200);
    assert_eq!(result.selected_node_id, b"node");
    assert!(result
        .headers
        .iter()
        .any(|(n, v)| n.eq_ignore_ascii_case(b"x-label") && v == b"hello"));
    assert!(client.take_outbound(Duration::ZERO)?.is_none());
    client.close()?;
    assert_eq!(result.body, b"x\0y");
    terminal(&mut server, key);
    server.close()
}

#[test]
fn websocket_round_trip_and_close() -> Result<()> {
    let mut c = local();
    c.reserve_websocket = Some(true);
    let mut r = route("GET", "/chat");
    r.flags = Some(RouteFlags::WEBSOCKET);
    let mut a = Runtime::start(&c, &[r])?;
    let mut peer=connect(&a,b"GET /chat HTTP/1.1\r\nHost: local\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n");
    let (key, _) = head(&mut a);
    a.accept_websocket(key, &[])?;
    let open = a.take_websocket(WAIT)?.unwrap();
    assert_eq!(open.kind, WebSocketEventKind::OPEN);
    assert_eq!(open.origin, key);
    let mut upgrade = Vec::new();
    while !upgrade.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        peer.read_exact(&mut byte).unwrap();
        upgrade.push(byte[0]);
        assert!(upgrade.len() < 16384);
    }
    assert!(upgrade.starts_with(b"HTTP/1.1 101"));
    // A client masks the binary frame. A server sends the same bytes unmasked.
    peer.write_all(&[0x82, 0x83, 1, 2, 3, 4, 0, 2, 0]).unwrap();
    let value = loop {
        let item = a.take_websocket(WAIT)?.unwrap();
        if item.kind != WebSocketEventKind::WRITABLE {
            break item;
        }
    };
    assert_eq!(value.kind, WebSocketEventKind::BINARY);
    assert_eq!(value.session, open.session);
    assert_eq!(value.data, [1, 0, 3]);
    a.send_websocket(open.session, value.kind, &value.data)?;
    let mut frame = [0; 5];
    peer.read_exact(&mut frame).unwrap();
    assert_eq!(frame, [0x82, 3, 1, 0, 3]);
    a.close_websocket(open.session, 1000, b"done")?;
    let mut close = [0; 8];
    peer.read_exact(&mut close).unwrap();
    assert_eq!(close, [0x88, 6, 3, 232, b'd', b'o', b'n', b'e']);
    drop(peer);
    a.close()
}
#[test]
fn refused_routes_and_absent_configuration() -> Result<()> {
    assert!(matches!(
        Runtime::start(&local(), &[route("GET", "/a"), route("GET", "/b")]),
        Err(Error::Create {
            status: Status::DUPLICATE_ROUTE_ID,
            ..
        })
    ));
    let mut a = Runtime::start(&local(), &[])?;
    assert!(a.cpu_info()?.is_none());
    assert!(!a.monitor_enabled()?);
    assert!(a.route_snapshot()?.routes.is_empty());
    assert_eq!(a.info()?.selection.requested_mode, ExecutionMode::DEFAULT);
    assert!(a.take_outbound(Duration::from_nanos(1)).is_err());
    assert!(a.take_websocket(Duration::from_nanos(1)).is_err());
    a.close()
}
#[test]
fn aborting_outbound_yields_one_final_event() -> Result<()> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut config = local();
    config.outbound_targets.push(OutboundTarget {
        name: b"slow".to_vec(),
        generation: Some(2),
        strategy: Some(OutboundStrategy::SINGLE_OWNER),
        endpoints: vec![OutboundEndpoint {
            node_id: b"target".to_vec(),
            connect_host: b"127.0.0.1".to_vec(),
            connect_port: Some(listener.local_addr().unwrap().port()),
            http_authority: b"local".to_vec(),
            security: Some(Security::PLAINTEXT),
            available: Some(1),
            weight: Some(1),
            ..Default::default()
        }],
    });
    let mut a = Runtime::start(&config, &[])?;
    let request = OutboundRequest {
        logical_target: b"slow",
        method: b"GET",
        target: b"/hold",
        timeout_ms: Some(900),
        ..Default::default()
    };
    let key = a.submit_outbound(&request)?;
    a.cancel_outbound(key)?;
    let result = a.take_outbound(WAIT)?.unwrap();
    assert_eq!(result.call, key);
    assert_eq!(result.reason, OutboundReason::CANCELLED);
    let key = a.submit_outbound(&OutboundRequest {
        timeout_ms: Some(50),
        ..request
    })?;
    let timed = a.take_outbound(WAIT)?.unwrap();
    assert_eq!(timed.call, key);
    assert_eq!(timed.reason, OutboundReason::DEADLINE_EXCEEDED, "{timed:?}");
    assert!(a.take_outbound(Duration::ZERO)?.is_none());
    a.close()
}
