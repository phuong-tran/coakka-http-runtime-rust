//! Buffered service placement through the public API on the calling test thread.
use coakka_http_runtime::{
    CpuPolicy, Error, Event, ExecutionMode, ExecutionReason, Response, Service, Status,
};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(3);

fn start(policy: CpuPolicy) -> Service {
    Service::builder()
        .cpu_policy(policy)
        .get("/hello", |_| Response::text("hello"))
        .start()
        .unwrap()
}

fn check_selection(
    service: &Service,
    mode: ExecutionMode,
    requested: u32,
    selected: u32,
    reason: ExecutionReason,
) {
    let info = service.info().unwrap();
    assert_eq!(info.abi_version, 10);
    assert!(info.service_started && info.execution.observed);
    assert_eq!(info.selection.requested_mode, mode);
    assert_eq!(info.selection.requested_count, requested);
    assert_eq!(info.selection.selected_count, selected);
    assert_eq!(info.selection.reason, reason);
    assert_eq!(info.execution.configured_event_loops, selected);
    assert_eq!(info.execution.active_event_loops, selected);
}

fn check_get(service: &mut Service) {
    let address = ([127, 0, 0, 1], service.port().unwrap()).into();
    let mut peer = TcpStream::connect_timeout(&address, WAIT).unwrap();
    peer.set_read_timeout(Some(WAIT)).unwrap();
    peer.set_write_timeout(Some(WAIT)).unwrap();
    peer.write_all(b"GET /hello HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    assert_eq!(service.serve_once(WAIT).unwrap(), Event::Responded);
    let mut wire = Vec::new();
    peer.take(8192).read_to_end(&mut wire).unwrap();
    assert!(wire.starts_with(b"HTTP/1.1 200 "));
    assert!(wire.ends_with(b"\r\n\r\nhello"));
    assert_eq!(service.serve_once(WAIT).unwrap(), Event::Terminal);
    assert_eq!(service.serve_once(Duration::ZERO).unwrap(), Event::Idle);
}

#[test]
fn omitted_policy_keeps_the_default_execution_request() {
    #[cfg(target_os = "linux")]
    let inherited = allowed_cpus();
    let mut service = Service::builder()
        .get("/hello", |_| Response::text("hello"))
        .start()
        .unwrap();
    check_selection(
        &service,
        ExecutionMode::DEFAULT,
        0,
        1,
        ExecutionReason::DEFAULTED,
    );
    #[cfg(target_os = "linux")]
    assert_eq!(allowed_cpus(), inherited);
    check_get(&mut service);
    service.close().unwrap();
    assert!(matches!(service.info(), Err(Error::Closed)));
    service.close().unwrap();
    #[cfg(target_os = "linux")]
    assert_eq!(allowed_cpus(), inherited);
}

#[cfg(target_os = "linux")]
fn allowed_cpus() -> std::collections::BTreeSet<u32> {
    // The task may inherit a sparse cpuset. Process-wide CPU counts and quota
    // cannot tell us which CPUs this particular dispatcher may run on.
    let status = std::fs::read_to_string("/proc/thread-self/status").unwrap();
    let list = status
        .lines()
        .find_map(|line| line.strip_prefix("Cpus_allowed_list:"))
        .expect("missing dispatcher affinity");
    let mut ids = std::collections::BTreeSet::new();
    for part in list.trim().split(',') {
        let (first, last) = part.split_once('-').unwrap_or((part, part));
        ids.extend(first.parse::<u32>().unwrap()..=last.parse::<u32>().unwrap());
    }
    assert!(!ids.is_empty());
    ids
}

#[cfg(target_os = "linux")]
#[test]
fn auto_uses_only_allowed_cpus_and_reports_the_selected_loops() {
    let inherited = allowed_cpus();
    let mut service = start(CpuPolicy::AUTO);
    let active = allowed_cpus();
    assert!(active.is_subset(&inherited));
    assert_eq!(active.len(), inherited.len().min(2));
    let reason = if active.len() == 2 {
        ExecutionReason::PREFERRED_SELECTED
    } else {
        ExecutionReason::CPU_RESTRICTED
    };
    check_selection(
        &service,
        ExecutionMode::PREFER_SUPPORTED,
        2,
        active.len() as u32,
        reason,
    );
    check_get(&mut service);
    let selection = service.info().unwrap().selection;
    service.stop().unwrap();
    let stopped = service.info().unwrap();
    assert_eq!(stopped.selection, selection);
    assert_eq!(stopped.execution.active_event_loops, 0);
    service.close().unwrap();
    assert_eq!(allowed_cpus(), inherited);
}

#[cfg(target_os = "linux")]
#[test]
fn shared_placement_survives_conflict_and_non_lifo_close() {
    let inherited = allowed_cpus();
    let mut first = start(CpuPolicy::SINGLE);
    let active = allowed_cpus();
    assert_eq!(active.len(), 1);
    assert!(active.is_subset(&inherited));
    let mut second = start(CpuPolicy::SINGLE);
    for service in [&first, &second] {
        check_selection(
            service,
            ExecutionMode::PREFER_SUPPORTED,
            2,
            1,
            ExecutionReason::CPU_RESTRICTED,
        );
    }
    assert!(matches!(
        Service::builder().cpu_policy(CpuPolicy::AUTO).start(),
        Err(Error::Start(issue)) if issue.status == Status::INVALID_ARGUMENT
    ));
    assert_eq!(allowed_cpus(), active);
    first.close().unwrap();
    first.close().unwrap();
    assert_eq!(allowed_cpus(), active);
    check_get(&mut second);
    second.close().unwrap();
    assert_eq!(allowed_cpus(), inherited);
    // Even a one-CPU budget must have released the old policy completely.
    drop(start(CpuPolicy::AUTO));
    assert_eq!(allowed_cpus(), inherited);
}

#[cfg(not(target_os = "linux"))]
#[test]
fn unsupported_placement_refuses_single_and_reports_unobserved_auto() {
    assert!(matches!(
        Service::builder().cpu_policy(CpuPolicy::SINGLE).start(),
        Err(Error::Start(issue)) if issue.status == Status::UNSUPPORTED
    ));
    let mut service = start(CpuPolicy::AUTO);
    check_selection(
        &service,
        ExecutionMode::PREFER_SUPPORTED,
        2,
        1,
        ExecutionReason::CPU_UNOBSERVED,
    );
    check_get(&mut service);
    service.close().unwrap();
}

#[test]
fn failed_creation_and_listener_start_release_the_policy() {
    #[cfg(target_os = "linux")]
    let inherited = allowed_cpus();
    let invalid = Service::builder()
        .cpu_policy(CpuPolicy::AUTO)
        .get("bad", |_| Response::text("unused"))
        .start();
    assert!(matches!(
        invalid,
        Err(Error::Create {
            status: Status::INVALID_PATTERN,
            route_index: Some(0)
        })
    ));
    #[cfg(target_os = "linux")]
    assert_eq!(allowed_cpus(), inherited);

    let occupied = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = occupied.local_addr().unwrap().to_string();
    let refused = Service::builder()
        .cpu_policy(CpuPolicy::AUTO)
        .listen(&address)
        .start();
    assert!(matches!(refused, Err(Error::Start(issue)) if issue.status != Status::OK));
    #[cfg(target_os = "linux")]
    {
        assert_eq!(allowed_cpus(), inherited);
        drop(start(CpuPolicy::SINGLE));
        assert_eq!(allowed_cpus(), inherited);
    }
    #[cfg(not(target_os = "linux"))]
    assert!(matches!(
        Service::builder().cpu_policy(CpuPolicy::SINGLE).start(),
        Err(Error::Start(issue)) if issue.status == Status::UNSUPPORTED
    ));
}
