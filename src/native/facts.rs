//! Pointer-free, owned observations. Preserve the reader's observed generations.
use super::{codes::*, ffi::*};
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExecutionInfo {
    pub configured_event_loops: u32,
    pub active_event_loops: u32,
    pub draining_event_loops: u32,
    pub failed_event_loops: u32,
    pub observed: bool,
}
impl ExecutionInfo {
    pub(super) fn read(v: &coakka_http_execution_info_t) -> Self {
        Self {
            configured_event_loops: v.configured_event_loops,
            active_event_loops: v.active_event_loops,
            draining_event_loops: v.draining_event_loops,
            failed_event_loops: v.failed_event_loops,
            observed: v.observed != 0,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExecutionSelection {
    pub requested_mode: ExecutionMode,
    pub requested_count: u32,
    pub selected_count: u32,
    pub reason: ExecutionReason,
}
impl ExecutionSelection {
    pub(super) fn read(v: &coakka_http_execution_selection_t) -> Self {
        Self {
            requested_mode: ExecutionMode(v.requested_mode),
            requested_count: v.requested_count,
            selected_count: v.selected_count,
            reason: ExecutionReason(v.reason),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestRetirement {
    pub state: RequestRetirementState,
    pub code: RequestRetirementCode,
    pub quiescent_sources: u32,
    pub sources: u32,
}
impl RequestRetirement {
    pub(super) fn read(v: &coakka_http_request_retirement_t) -> Self {
        Self {
            state: RequestRetirementState(v.state),
            code: RequestRetirementCode(v.code),
            quiescent_sources: v.quiescent_sources,
            sources: v.sources,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CpuInfo {
    pub requested_policy: CpuPolicy,
    pub placement: CpuPlacement,
    pub available_cpu_count: u32,
    pub selected_cpu_count: u32,
    pub selected_cpu_ids: [u32; 2],
}
impl CpuInfo {
    pub(super) fn read(v: &coakka_http_host_cpu_info_t) -> Self {
        Self {
            requested_policy: CpuPolicy(v.requested_policy),
            placement: CpuPlacement(v.placement),
            available_cpu_count: v.available_cpu_count,
            selected_cpu_count: v.selected_cpu_count,
            selected_cpu_ids: v.selected_cpu_ids,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ServicePlan {
    pub supported: bool,
    pub required_capabilities: Capabilities,
    pub adapter_capabilities: Capabilities,
    pub missing_capabilities: Capabilities,
}
impl ServicePlan {
    pub(super) fn read(v: &coakka_http_host_service_plan_t) -> Self {
        Self {
            supported: v.supported != 0,
            required_capabilities: Capabilities(v.required_capabilities),
            adapter_capabilities: Capabilities(v.adapter_capabilities),
            missing_capabilities: Capabilities(v.missing_capabilities),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ServiceInfo {
    pub abi_version: u32,
    pub io_uring_requested: bool,
    pub io_uring_effective: bool,
    pub io_uring_compiled: bool,
    pub io_uring_probed: bool,
    pub io_uring_supported: bool,
    pub service_started: bool,
    pub io_fallback_reason: IoFallbackReason,
    pub io_uring_probe_error: i32,
    pub request_notification_batch_size: u32,
    pub event_loop_cpu_mask_supported: bool,
    pub event_loop_cpu_mask_applied: bool,
    pub event_loop_cpu_mask: u64,
    pub terminal_notification_batch_size: u32,
    pub execution: ExecutionInfo,
    pub selection: ExecutionSelection,
}
impl ServiceInfo {
    pub(super) fn read(v: &coakka_http_host_service_info_t) -> Self {
        Self {
            abi_version: v.abi_version,
            io_uring_requested: v.io_uring_requested != 0,
            io_uring_effective: v.io_uring_effective != 0,
            io_uring_compiled: v.io_uring_compiled != 0,
            io_uring_probed: v.io_uring_probed != 0,
            io_uring_supported: v.io_uring_supported != 0,
            service_started: v.service_started != 0,
            io_fallback_reason: IoFallbackReason(v.io_fallback_reason),
            io_uring_probe_error: v.io_uring_probe_error,
            request_notification_batch_size: v.request_notification_batch_size,
            event_loop_cpu_mask_supported: v.event_loop_cpu_mask_supported != 0,
            event_loop_cpu_mask_applied: v.event_loop_cpu_mask_applied != 0,
            event_loop_cpu_mask: v.event_loop_cpu_mask,
            terminal_notification_batch_size: v.terminal_notification_batch_size,
            execution: ExecutionInfo::read(&v.execution),
            selection: ExecutionSelection::read(&v.selection),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuntimeInfo {
    pub abi_version: u32,
    pub features: Capabilities,
    pub io_uring_compiled: bool,
    pub io_uring_probed: bool,
    pub io_uring_supported: bool,
    pub io_uring_probe_error: i32,
}
impl RuntimeInfo {
    pub(super) fn read(v: &coakka_http_host_runtime_info_t) -> Self {
        Self {
            abi_version: v.abi_version,
            features: Capabilities(v.features),
            io_uring_compiled: v.io_uring_compiled != 0,
            io_uring_probed: v.io_uring_probed != 0,
            io_uring_supported: v.io_uring_supported != 0,
            io_uring_probe_error: v.io_uring_probe_error,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Activity {
    pub active_requests: u32,
    pub pending_requests: u32,
    pub active_connections: u32,
    pub websocket_sessions: u32,
    pub outbound_pending: u32,
}
impl Activity {
    pub(super) fn read(v: &coakka_http_host_activity_t) -> Self {
        Self {
            active_requests: v.active_requests,
            pending_requests: v.pending_requests,
            active_connections: v.active_connections,
            websocket_sessions: v.websocket_sessions,
            outbound_pending: v.outbound_pending,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Health {
    pub lifecycle: Lifecycle,
    pub snapshot_sequence: u64,
    pub observed_monotonic_ns: u64,
    pub progress_sequence: u64,
    pub progress_monotonic_ns: u64,
    pub acknowledged_probe_sequence: u64,
    pub acknowledged_probe_monotonic_ns: u64,
    pub route_generation: u64,
    pub metadata_generation: u64,
    pub binding_change_sequence: u64,
    pub ready: bool,
    pub admission_open: bool,
    pub activity: Activity,
}
impl Health {
    pub(super) fn read(v: &coakka_http_host_health_t) -> Self {
        Self {
            lifecycle: Lifecycle(v.lifecycle),
            snapshot_sequence: v.snapshot_sequence,
            observed_monotonic_ns: v.observed_monotonic_ns,
            progress_sequence: v.progress_sequence,
            progress_monotonic_ns: v.progress_monotonic_ns,
            acknowledged_probe_sequence: v.acknowledged_probe_sequence,
            acknowledged_probe_monotonic_ns: v.acknowledged_probe_monotonic_ns,
            route_generation: v.route_generation,
            metadata_generation: v.metadata_generation,
            binding_change_sequence: v.binding_change_sequence,
            ready: v.ready != 0,
            admission_open: v.admission_open != 0,
            activity: Activity::read(&v.activity),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectiveLimits {
    pub max_routes: u32,
    pub max_total_segments: u32,
    pub max_route_bytes: u32,
    pub max_total_route_metadata_bytes: u64,
    pub max_captures_per_route: u32,
    pub activation_history_capacity: u32,
    pub max_connections: u32,
    pub max_active_requests: u32,
    pub request_queue_capacity: u32,
    pub completion_queue_capacity: u32,
    pub completion_batch_size: u32,
    pub max_header_count: u32,
    pub max_header_bytes: u32,
    pub request_stream_chunk_slots: u32,
    pub request_stream_max_retained_items: u32,
    pub response_stream_chunk_slots: u32,
    pub response_stream_max_retained_items: u32,
    pub route_control_capacity: u32,
    pub route_control_history_capacity: u32,
    pub route_control_max_commands_per_turn: u32,
    pub terminal_queue_capacity: u32,
    pub deadline_tick_ms: u32,
    pub connection_timeout_batch_size: u32,
    pub max_request_body_bytes: u64,
    pub max_response_body_bytes: u64,
    pub keep_alive_timeout_ms: u64,
    pub header_timeout_ms: u64,
    pub body_timeout_ms: u64,
    pub handler_timeout_ms: u64,
    pub idle_timeout_ms: u64,
    pub drain_timeout_ms: u64,
    pub stop_timeout_ms: u64,
    pub response_write_timeout_ms: u64,
    pub request_stream_max_chunk_bytes: u64,
    pub request_stream_max_trailer_bytes: u64,
    pub request_stream_max_retained_bytes: u64,
    pub request_stream_max_total_retained_bytes: u64,
    pub response_stream_max_chunk_bytes: u64,
    pub response_stream_max_trailer_bytes: u64,
    pub response_stream_max_retained_bytes: u64,
    pub response_stream_max_total_retained_bytes: u64,
    pub request_notification_profile: NotificationProfile,
    pub terminal_notification_profile: NotificationProfile,
    pub event_loop_cpu_mask: u64,
}
impl EffectiveLimits {
    pub(super) fn read(v: &coakka_http_host_limits_t) -> Self {
        Self {
            max_routes: v.max_routes,
            max_total_segments: v.max_total_segments,
            max_route_bytes: v.max_route_bytes,
            max_total_route_metadata_bytes: v.max_total_route_metadata_bytes,
            max_captures_per_route: v.max_captures_per_route,
            activation_history_capacity: v.activation_history_capacity,
            max_connections: v.max_connections,
            max_active_requests: v.max_active_requests,
            request_queue_capacity: v.request_queue_capacity,
            completion_queue_capacity: v.completion_queue_capacity,
            completion_batch_size: v.completion_batch_size,
            max_header_count: v.max_header_count,
            max_header_bytes: v.max_header_bytes,
            request_stream_chunk_slots: v.request_stream_chunk_slots,
            request_stream_max_retained_items: v.request_stream_max_retained_items,
            response_stream_chunk_slots: v.response_stream_chunk_slots,
            response_stream_max_retained_items: v.response_stream_max_retained_items,
            route_control_capacity: v.route_control_capacity,
            route_control_history_capacity: v.route_control_history_capacity,
            route_control_max_commands_per_turn: v.route_control_max_commands_per_turn,
            terminal_queue_capacity: v.terminal_queue_capacity,
            deadline_tick_ms: v.deadline_tick_ms,
            connection_timeout_batch_size: v.connection_timeout_batch_size,
            max_request_body_bytes: v.max_request_body_bytes,
            max_response_body_bytes: v.max_response_body_bytes,
            keep_alive_timeout_ms: v.keep_alive_timeout_ms,
            header_timeout_ms: v.header_timeout_ms,
            body_timeout_ms: v.body_timeout_ms,
            handler_timeout_ms: v.handler_timeout_ms,
            idle_timeout_ms: v.idle_timeout_ms,
            drain_timeout_ms: v.drain_timeout_ms,
            stop_timeout_ms: v.stop_timeout_ms,
            response_write_timeout_ms: v.response_write_timeout_ms,
            request_stream_max_chunk_bytes: v.request_stream_max_chunk_bytes,
            request_stream_max_trailer_bytes: v.request_stream_max_trailer_bytes,
            request_stream_max_retained_bytes: v.request_stream_max_retained_bytes,
            request_stream_max_total_retained_bytes: v.request_stream_max_total_retained_bytes,
            response_stream_max_chunk_bytes: v.response_stream_max_chunk_bytes,
            response_stream_max_trailer_bytes: v.response_stream_max_trailer_bytes,
            response_stream_max_retained_bytes: v.response_stream_max_retained_bytes,
            response_stream_max_total_retained_bytes: v.response_stream_max_total_retained_bytes,
            request_notification_profile: NotificationProfile(v.request_notification_profile),
            terminal_notification_profile: NotificationProfile(v.terminal_notification_profile),
            event_loop_cpu_mask: v.event_loop_cpu_mask,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TlsCredentials {
    pub security: Security,
    pub reload_mode: TlsReloadMode,
    pub retired_generations: u32,
    pub maximum_retired_generations: u32,
    pub closed: bool,
    pub preparing: bool,
    pub generation: u64,
    pub drain_before_generation: u64,
    pub credential_id: Vec<u8>,
}
impl TlsCredentials {
    pub(super) fn read(v: &coakka_http_host_tls_credentials_t) -> Self {
        Self {
            security: Security(v.security),
            reload_mode: TlsReloadMode(v.reload_mode),
            retired_generations: v.retired_generations,
            maximum_retired_generations: v.maximum_retired_generations,
            closed: v.closed != 0,
            preparing: v.preparing != 0,
            generation: v.generation,
            drain_before_generation: v.drain_before_generation,
            credential_id: v
                .credential_id
                .iter()
                .take_while(|c| **c != 0)
                .map(|c| c.to_ne_bytes()[0])
                .collect(),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TlsReloadOutcome {
    pub reason: TlsReloadReason,
    pub changed: bool,
    pub effective: TlsCredentials,
}
impl TlsReloadOutcome {
    pub(super) fn read(v: &coakka_http_host_tls_reload_outcome_t) -> Self {
        Self {
            reason: TlsReloadReason(v.reason),
            changed: v.changed != 0,
            effective: TlsCredentials::read(&v.effective),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RouteIdentity {
    pub route_count: u32,
    pub route_generation: u64,
    pub metadata_generation: u64,
    pub binding_change_sequence: u64,
}
impl RouteIdentity {
    pub(super) fn read(v: &coakka_http_host_route_identity_t) -> Self {
        Self {
            route_count: v.route_count,
            route_generation: v.route_generation,
            metadata_generation: v.metadata_generation,
            binding_change_sequence: v.binding_change_sequence,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RouteState {
    pub route_id: u64,
    pub handler_binding_id: u64,
    pub binding_revision: u64,
}
impl RouteState {
    pub(super) fn read(v: &coakka_http_host_route_state_t) -> Self {
        Self {
            route_id: v.route_id,
            handler_binding_id: v.handler_binding_id,
            binding_revision: v.binding_revision,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RebindOutcome {
    pub code: ControlCode,
    pub activation_id: u64,
    pub operation_digest: u64,
    pub route_generation: u64,
    pub binding_change_sequence: u64,
    pub route_id: u64,
    pub previous_handler_binding_id: u64,
    pub previous_binding_revision: u64,
    pub effective_handler_binding_id: u64,
    pub effective_binding_revision: u64,
    pub changed: bool,
    pub replayed: bool,
    pub request_retirement: RequestRetirement,
}
impl RebindOutcome {
    pub(super) fn read(v: &coakka_http_host_rebind_outcome_t) -> Self {
        Self {
            code: ControlCode(v.code),
            activation_id: v.activation_id,
            operation_digest: v.operation_digest,
            route_generation: v.route_generation,
            binding_change_sequence: v.binding_change_sequence,
            route_id: v.route_id,
            previous_handler_binding_id: v.previous_handler_binding_id,
            previous_binding_revision: v.previous_binding_revision,
            effective_handler_binding_id: v.effective_handler_binding_id,
            effective_binding_revision: v.effective_binding_revision,
            changed: v.changed != 0,
            replayed: v.replayed != 0,
            request_retirement: RequestRetirement::read(&v.request_retirement),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PublicationOutcome {
    pub code: ControlCode,
    pub activation_id: u64,
    pub operation_digest: u64,
    pub previous_route_generation: u64,
    pub previous_metadata_generation: u64,
    pub previous_binding_change_sequence: u64,
    pub effective_route_generation: u64,
    pub effective_metadata_generation: u64,
    pub effective_binding_change_sequence: u64,
    pub actual: u64,
    pub limit: u64,
    pub route_count: u32,
    pub rejected_route_index: u32,
    pub changed: bool,
    pub replayed: bool,
    pub request_retirement: RequestRetirement,
}
impl PublicationOutcome {
    pub(super) fn read(v: &coakka_http_host_publication_outcome_t) -> Self {
        Self {
            code: ControlCode(v.code),
            activation_id: v.activation_id,
            operation_digest: v.operation_digest,
            previous_route_generation: v.previous_route_generation,
            previous_metadata_generation: v.previous_metadata_generation,
            previous_binding_change_sequence: v.previous_binding_change_sequence,
            effective_route_generation: v.effective_route_generation,
            effective_metadata_generation: v.effective_metadata_generation,
            effective_binding_change_sequence: v.effective_binding_change_sequence,
            actual: v.actual,
            limit: v.limit,
            route_count: v.route_count,
            rejected_route_index: v.rejected_route_index,
            changed: v.changed != 0,
            replayed: v.replayed != 0,
            request_retirement: RequestRetirement::read(&v.request_retirement),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonitorEvent {
    pub kind: MonitorEventKind,
    pub sequence: u64,
    pub change_sequence: u64,
    pub config_generation: u64,
    pub collection_epoch: u64,
    pub observed_monotonic_ns: u64,
    pub category: MonitorCategory,
    pub failure_reason: u32,
    pub queue_scope: u32,
    pub queue_depth: u32,
    pub queue_capacity: u32,
    pub exchange_slot: u64,
    pub exchange_generation: u64,
}
impl MonitorEvent {
    pub(super) fn read(v: &coakka_http_host_monitor_event_t) -> Self {
        Self {
            kind: MonitorEventKind(v.kind),
            sequence: v.sequence,
            change_sequence: v.change_sequence,
            config_generation: v.config_generation,
            collection_epoch: v.collection_epoch,
            observed_monotonic_ns: v.observed_monotonic_ns,
            category: MonitorCategory(v.category),
            failure_reason: v.failure_reason,
            queue_scope: v.queue_scope,
            queue_depth: v.queue_depth,
            queue_capacity: v.queue_capacity,
            exchange_slot: v.exchange.slot,
            exchange_generation: v.exchange.generation,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonitorPage {
    pub count: u32,
    pub oldest_sequence: u64,
    pub latest_sequence: u64,
    pub overwritten_events: u64,
    pub remaining_events: u64,
}
impl MonitorPage {
    pub(super) fn read(v: &coakka_http_host_monitor_page_t) -> Self {
        Self {
            count: v.count,
            oldest_sequence: v.oldest_sequence,
            latest_sequence: v.latest_sequence,
            overwritten_events: v.overwritten_events,
            remaining_events: v.remaining_events,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonitorPolicy {
    pub collection: MonitorCollection,
    pub notification: MonitorNotification,
    pub latency: MonitorLatency,
    pub active_event_capacity: u32,
    pub aggregate_categories: MonitorCategory,
    pub event_categories: MonitorCategory,
}
impl MonitorPolicy {
    pub(super) fn read(v: &coakka_http_host_monitor_policy_t) -> Self {
        Self {
            collection: MonitorCollection(v.collection),
            notification: MonitorNotification(v.notification),
            latency: MonitorLatency(v.latency),
            active_event_capacity: v.active_event_capacity,
            aggregate_categories: MonitorCategory(v.aggregate_categories),
            event_categories: MonitorCategory(v.event_categories),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonitorConfig {
    pub generation: u64,
    pub collection_epoch: u64,
    pub change_sequence: u64,
    pub epoch_started_monotonic_ns: u64,
    pub policy_applied_monotonic_ns: u64,
    pub supported_categories: MonitorCategory,
    pub max_events_per_read: u32,
    pub signal_reserved: bool,
    pub fixed_latency_buckets: bool,
    pub policy: MonitorPolicy,
}
impl MonitorConfig {
    pub(super) fn read(v: &coakka_http_host_monitor_config_t) -> Self {
        Self {
            generation: v.generation,
            collection_epoch: v.collection_epoch,
            change_sequence: v.change_sequence,
            epoch_started_monotonic_ns: v.epoch_started_monotonic_ns,
            policy_applied_monotonic_ns: v.policy_applied_monotonic_ns,
            supported_categories: MonitorCategory(v.supported_categories),
            max_events_per_read: v.max_events_per_read,
            signal_reserved: v.signal_reserved != 0,
            fixed_latency_buckets: v.fixed_latency_buckets != 0,
            policy: MonitorPolicy::read(&v.policy),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonitorApplyOutcome {
    pub reason: MonitorApplyReason,
    pub actual: u64,
    pub limit: u64,
    pub changed: bool,
    pub effective: MonitorConfig,
}
impl MonitorApplyOutcome {
    pub(super) fn read(v: &coakka_http_host_monitor_apply_outcome_t) -> Self {
        Self {
            reason: MonitorApplyReason(v.reason),
            actual: v.actual,
            limit: v.limit,
            changed: v.changed != 0,
            effective: MonitorConfig::read(&v.effective),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonitorFailureCount {
    pub reason: u32,
    pub count: u64,
}
impl MonitorFailureCount {
    pub(super) fn read(v: &coakka_http_host_monitor_failure_count_t) -> Self {
        Self {
            reason: v.reason,
            count: v.count,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonitorLatencyBucket {
    pub upper_bound_ns: u64,
    pub count: u64,
}
impl MonitorLatencyBucket {
    pub(super) fn read(v: &coakka_http_host_monitor_latency_bucket_t) -> Self {
        Self {
            upper_bound_ns: v.upper_bound_ns,
            count: v.count,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonitorSnapshot {
    pub collecting: bool,
    pub stale: bool,
    pub partial: bool,
    pub snapshot_sequence: u64,
    pub observed_monotonic_ns: u64,
    pub collected_change_sequence: u64,
    pub admitted_requests: u64,
    pub request_bytes: u64,
    pub exchange_completed: u64,
    pub exchange_failed: u64,
    pub exchange_timed_out: u64,
    pub exchange_disconnected: u64,
    pub exchange_cancelled: u64,
    pub response_status_family: [u64; 5],
    pub retained_events: u64,
    pub overwritten_events: u64,
    pub dropped_events: u64,
    pub signal_notifications: u64,
    pub coalesced_signals: u64,
    pub signal_failures: u64,
    pub config: MonitorConfig,
    pub health: Health,
    pub failure_counts: Vec<MonitorFailureCount>,
    pub latency_buckets: Vec<MonitorLatencyBucket>,
}
impl MonitorSnapshot {
    pub(super) fn read(v: &coakka_http_host_monitor_snapshot_t) -> Self {
        Self {
            collecting: v.collecting != 0,
            stale: v.stale != 0,
            partial: v.partial != 0,
            snapshot_sequence: v.snapshot_sequence,
            observed_monotonic_ns: v.observed_monotonic_ns,
            collected_change_sequence: v.collected_change_sequence,
            admitted_requests: v.admitted_requests,
            request_bytes: v.request_bytes,
            exchange_completed: v.exchange_completed,
            exchange_failed: v.exchange_failed,
            exchange_timed_out: v.exchange_timed_out,
            exchange_disconnected: v.exchange_disconnected,
            exchange_cancelled: v.exchange_cancelled,
            response_status_family: v.response_status_family,
            retained_events: v.retained_events,
            overwritten_events: v.overwritten_events,
            dropped_events: v.dropped_events,
            signal_notifications: v.signal_notifications,
            coalesced_signals: v.coalesced_signals,
            signal_failures: v.signal_failures,
            config: MonitorConfig::read(&v.config),
            health: Health::read(&v.health),
            failure_counts: v
                .failure_counts
                .iter()
                .take(v.failure_count as usize)
                .map(MonitorFailureCount::read)
                .collect(),
            latency_buckets: v
                .latency_buckets
                .iter()
                .take(v.latency_bucket_count as usize)
                .map(MonitorLatencyBucket::read)
                .collect(),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListenerInfo {
    pub lifecycle: ListenerLifecycle,
    pub accepted_protocols: ListenerProtocols,
    pub admitting_protocols: ListenerProtocols,
    pub bound_transports: ListenerTransports,
    pub security: Security,
    pub start_failure_phase: ListenerPhase,
    pub start_failure_transport: ListenerTransports,
    pub port: u16,
    pub address_family: bool,
    pub address: [u8; 16],
}
impl ListenerInfo {
    pub(super) fn read(v: &coakka_http_host_multi_listener_info_v1_t) -> Self {
        Self {
            lifecycle: ListenerLifecycle(v.lifecycle),
            accepted_protocols: ListenerProtocols(v.accepted_protocols),
            admitting_protocols: ListenerProtocols(v.admitting_protocols),
            bound_transports: ListenerTransports(v.bound_transports),
            security: Security(v.security),
            start_failure_phase: ListenerPhase(v.start_failure_phase),
            start_failure_transport: ListenerTransports(v.start_failure_transport),
            port: v.port,
            address_family: v.address_family != 0,
            address: v.address,
        }
    }
}
