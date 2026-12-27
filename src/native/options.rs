//! Input records own their bytes. Absent scalars leave the SDK initializer
//! untouched, including when a caller supplies only one nested option.
use super::{codes::*, count, ffi::*, span};
use crate::{Error, Result};
use std::ptr;

// A construction or publication call owns the complete descriptor forest.
// Moving the outer vectors never moves a finished list's backing allocation.
// Only the input values own the borrowed byte spans, including PEM material.
#[derive(Default)]
pub(super) struct Descriptors {
    api_example: Vec<Vec<coakka_http_host_api_example_t>>,
    api_header: Vec<Vec<coakka_http_host_api_header_t>>,
    api_media_type: Vec<Vec<coakka_http_host_api_media_type_t>>,
    api_parameter: Vec<Vec<coakka_http_host_api_parameter_t>>,
    api_request_body: Vec<Vec<coakka_http_host_api_request_body_t>>,
    api_response: Vec<Vec<coakka_http_host_api_response_t>>,
    api_schema: Vec<Vec<coakka_http_host_api_schema_t>>,
    api_schema_definition: Vec<Vec<coakka_http_host_api_schema_definition_t>>,
    api_schema_property: Vec<Vec<coakka_http_host_api_schema_property_t>>,
    api_security_requirement: Vec<Vec<coakka_http_host_api_security_requirement_t>>,
    api_security_use: Vec<Vec<coakka_http_host_api_security_use_t>>,
    bytes: Vec<Vec<coakka_http_host_bytes_t>>,
    execution_options: Vec<Vec<coakka_http_execution_options_t>>,
    file_authority: Vec<Vec<coakka_http_host_file_authority_t>>,
    outbound_endpoint: Vec<Vec<coakka_http_host_outbound_endpoint_t>>,
    outbound_identity: Vec<Vec<coakka_http_host_outbound_identity_t>>,
    outbound_target: Vec<Vec<coakka_http_host_outbound_target_t>>,
    outbound_trust: Vec<Vec<coakka_http_host_outbound_trust_t>>,
    route: Vec<Vec<coakka_http_host_route_t>>,
    route_api_metadata: Vec<Vec<coakka_http_host_route_api_metadata_t>>,
    static_mount: Vec<Vec<coakka_http_host_static_mount_t>>,
}
fn keep<T>(store: &mut Vec<Vec<T>>, list: Vec<T>) -> Result<*const T> {
    if list.is_empty() {
        return Ok(ptr::null());
    }
    store.try_reserve(1)?;
    let address = list.as_ptr();
    store.push(list);
    Ok(address)
}
fn one<T>(store: &mut Vec<Vec<T>>, item: T) -> Result<*const T> {
    let mut list = Vec::new();
    list.try_reserve_exact(1)?;
    list.push(item);
    keep(store, list)
}
/// Index in the enclosing metadata's schemas. Nested items and properties
/// refer to earlier entries. Named references stay in Core's vocabulary.
#[derive(Clone, Copy, Debug)]
pub struct SchemaId(pub usize);

fn schema_at(
    schemas: &[coakka_http_host_api_schema_t],
    id: Option<SchemaId>,
) -> Result<*const coakka_http_host_api_schema_t> {
    match id {
        None => Ok(ptr::null()),
        Some(SchemaId(i)) => schemas
            .get(i)
            .map(ptr::from_ref)
            .ok_or(Error::Projection("schema index outside initialized prefix")),
    }
}
#[derive(Default)]
pub struct BodyPolicy {
    pub enabled: Option<bool>,
    pub accept_absent: Option<bool>,
    pub accept_other: Option<bool>,
    pub accept_form_urlencoded: Option<bool>,
    pub accept_multipart_form_data: Option<bool>,
    pub max_body_bytes: Option<u64>,
}
impl BodyPolicy {
    fn apply(&self, value: &mut coakka_http_host_body_policy_t) {
        if let Some(x) = self.enabled {
            value.enabled = u8::from(x);
        }
        if let Some(x) = self.accept_absent {
            value.accept_absent = u8::from(x);
        }
        if let Some(x) = self.accept_other {
            value.accept_other = u8::from(x);
        }
        if let Some(x) = self.accept_form_urlencoded {
            value.accept_form_urlencoded = u8::from(x);
        }
        if let Some(x) = self.accept_multipart_form_data {
            value.accept_multipart_form_data = u8::from(x);
        }
        if let Some(x) = self.max_body_bytes {
            value.max_body_bytes = x;
        }
    }
}
#[derive(Default)]
pub struct ApiExample {
    pub name: Vec<u8>,
    pub summary: Vec<u8>,
    pub value: Vec<u8>,
}
impl ApiExample {
    pub(super) fn lower(&self) -> Result<coakka_http_host_api_example_t> {
        let mut value = coakka_http_host_api_example_t::default();
        unsafe { coakka_http_host_api_example_init(&mut value) };
        if !self.name.is_empty() {
            value.name = span(&self.name);
        }
        if !self.summary.is_empty() {
            value.summary = span(&self.summary);
        }
        if !self.value.is_empty() {
            value.value = span(&self.value);
        }

        Ok(value)
    }
}
#[derive(Default)]
pub struct ApiSchemaProperty {
    pub required: Option<bool>,
    pub name: Vec<u8>,
    pub description: Vec<u8>,
    pub schema: Option<SchemaId>,
}
impl ApiSchemaProperty {
    pub(super) fn lower(
        &self,
        schemas: &[coakka_http_host_api_schema_t],
    ) -> Result<coakka_http_host_api_schema_property_t> {
        let mut value = coakka_http_host_api_schema_property_t::default();
        unsafe { coakka_http_host_api_schema_property_init(&mut value) };
        if let Some(x) = self.required {
            value.required = u8::from(x);
        }
        if !self.name.is_empty() {
            value.name = span(&self.name);
        }
        if !self.description.is_empty() {
            value.description = span(&self.description);
        }
        value.schema = schema_at(schemas, self.schema)?;

        Ok(value)
    }
}
#[derive(Default)]
pub struct ApiSchema {
    pub kind: Option<ApiSchemaKind>,
    pub format: Vec<u8>,
    pub reference: Vec<u8>,
    pub enum_values: Vec<Vec<u8>>,
    pub additional_properties: Option<ApiAdditionalProperties>,
    pub items: Option<SchemaId>,
    pub properties: Vec<ApiSchemaProperty>,
    pub nullable: Option<bool>,
}
impl ApiSchema {
    pub(super) fn lower(
        &self,
        store: &mut Descriptors,
        schemas: &[coakka_http_host_api_schema_t],
    ) -> Result<coakka_http_host_api_schema_t> {
        let mut value = coakka_http_host_api_schema_t::default();
        unsafe { coakka_http_host_api_schema_init(&mut value) };
        if let Some(x) = self.kind {
            value.kind = x.0;
        }
        if !self.format.is_empty() {
            value.format = span(&self.format);
        }
        if !self.reference.is_empty() {
            value.reference = span(&self.reference);
        }
        value.enum_value_count = count(self.enum_values.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.enum_values.len())?;
        for item in &self.enum_values {
            list.push(span(item));
        }
        value.enum_values = keep(&mut store.bytes, list)?;
        if let Some(x) = self.additional_properties {
            value.additional_properties = x.0;
        }
        value.items = schema_at(schemas, self.items)?;
        value.property_count = count(self.properties.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.properties.len())?;
        for item in &self.properties {
            list.push(item.lower(schemas)?);
        }
        value.properties = keep(&mut store.api_schema_property, list)?;
        if let Some(x) = self.nullable {
            value.nullable = u8::from(x);
            value.has_nullable = 1;
        }

        Ok(value)
    }
}
#[derive(Default)]
pub struct ApiSchemaDefinition {
    pub name: Vec<u8>,
    pub schema: Option<SchemaId>,
}
impl ApiSchemaDefinition {
    pub(super) fn lower(
        &self,
        schemas: &[coakka_http_host_api_schema_t],
    ) -> Result<coakka_http_host_api_schema_definition_t> {
        let mut value = coakka_http_host_api_schema_definition_t::default();
        unsafe { coakka_http_host_api_schema_definition_init(&mut value) };
        if !self.name.is_empty() {
            value.name = span(&self.name);
        }
        value.schema = schema_at(schemas, self.schema)?;

        Ok(value)
    }
}
#[derive(Default)]
pub struct ApiParameter {
    pub location: Option<ApiParameterLocation>,
    pub name: Vec<u8>,
    pub description: Vec<u8>,
    pub schema: Option<SchemaId>,
    pub examples: Vec<ApiExample>,
    pub required: Option<bool>,
}
impl ApiParameter {
    pub(super) fn lower(
        &self,
        store: &mut Descriptors,
        schemas: &[coakka_http_host_api_schema_t],
    ) -> Result<coakka_http_host_api_parameter_t> {
        let mut value = coakka_http_host_api_parameter_t::default();
        unsafe { coakka_http_host_api_parameter_init(&mut value) };
        if let Some(x) = self.location {
            value.location = x.0;
        }
        if !self.name.is_empty() {
            value.name = span(&self.name);
        }
        if !self.description.is_empty() {
            value.description = span(&self.description);
        }
        value.schema = schema_at(schemas, self.schema)?;
        value.example_count = count(self.examples.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.examples.len())?;
        for item in &self.examples {
            list.push(item.lower()?);
        }
        value.examples = keep(&mut store.api_example, list)?;
        if let Some(x) = self.required {
            value.required = u8::from(x);
        }

        Ok(value)
    }
}
#[derive(Default)]
pub struct ApiMediaType {
    pub media_type: Vec<u8>,
    pub schema: Option<SchemaId>,
    pub examples: Vec<ApiExample>,
}
impl ApiMediaType {
    pub(super) fn lower(
        &self,
        store: &mut Descriptors,
        schemas: &[coakka_http_host_api_schema_t],
    ) -> Result<coakka_http_host_api_media_type_t> {
        let mut value = coakka_http_host_api_media_type_t::default();
        unsafe { coakka_http_host_api_media_type_init(&mut value) };
        if !self.media_type.is_empty() {
            value.media_type = span(&self.media_type);
        }
        value.schema = schema_at(schemas, self.schema)?;
        value.example_count = count(self.examples.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.examples.len())?;
        for item in &self.examples {
            list.push(item.lower()?);
        }
        value.examples = keep(&mut store.api_example, list)?;

        Ok(value)
    }
}
#[derive(Default)]
pub struct ApiRequestBody {
    pub required: Option<bool>,
    pub description: Vec<u8>,
    pub content: Vec<ApiMediaType>,
}
impl ApiRequestBody {
    pub(super) fn lower(
        &self,
        store: &mut Descriptors,
        schemas: &[coakka_http_host_api_schema_t],
    ) -> Result<coakka_http_host_api_request_body_t> {
        let mut value = coakka_http_host_api_request_body_t::default();
        unsafe { coakka_http_host_api_request_body_init(&mut value) };
        if let Some(x) = self.required {
            value.required = u8::from(x);
        }
        if !self.description.is_empty() {
            value.description = span(&self.description);
        }
        value.content_count = count(self.content.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.content.len())?;
        for item in &self.content {
            list.push(item.lower(store, schemas)?);
        }
        value.content = keep(&mut store.api_media_type, list)?;

        Ok(value)
    }
}
#[derive(Default)]
pub struct ApiHeader {
    pub name: Vec<u8>,
    pub description: Vec<u8>,
    pub schema: Option<SchemaId>,
    pub examples: Vec<ApiExample>,
}
impl ApiHeader {
    pub(super) fn lower(
        &self,
        store: &mut Descriptors,
        schemas: &[coakka_http_host_api_schema_t],
    ) -> Result<coakka_http_host_api_header_t> {
        let mut value = coakka_http_host_api_header_t::default();
        unsafe { coakka_http_host_api_header_init(&mut value) };
        if !self.name.is_empty() {
            value.name = span(&self.name);
        }
        if !self.description.is_empty() {
            value.description = span(&self.description);
        }
        value.schema = schema_at(schemas, self.schema)?;
        value.example_count = count(self.examples.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.examples.len())?;
        for item in &self.examples {
            list.push(item.lower()?);
        }
        value.examples = keep(&mut store.api_example, list)?;

        Ok(value)
    }
}
#[derive(Default)]
pub struct ApiResponse {
    pub selector: Option<ApiResponseSelector>,
    pub status_code: Option<u32>,
    pub description: Vec<u8>,
    pub headers: Vec<ApiHeader>,
    pub content: Vec<ApiMediaType>,
}
impl ApiResponse {
    pub(super) fn lower(
        &self,
        store: &mut Descriptors,
        schemas: &[coakka_http_host_api_schema_t],
    ) -> Result<coakka_http_host_api_response_t> {
        let mut value = coakka_http_host_api_response_t::default();
        unsafe { coakka_http_host_api_response_init(&mut value) };
        if let Some(x) = self.selector {
            value.selector = x.0;
        }
        if let Some(x) = self.status_code {
            value.status_code = x;
        }
        if !self.description.is_empty() {
            value.description = span(&self.description);
        }
        value.header_count = count(self.headers.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.headers.len())?;
        for item in &self.headers {
            list.push(item.lower(store, schemas)?);
        }
        value.headers = keep(&mut store.api_header, list)?;
        value.content_count = count(self.content.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.content.len())?;
        for item in &self.content {
            list.push(item.lower(store, schemas)?);
        }
        value.content = keep(&mut store.api_media_type, list)?;

        Ok(value)
    }
}
#[derive(Default)]
pub struct ApiSecurityUse {
    pub scheme_reference: Vec<u8>,
    pub scopes: Vec<Vec<u8>>,
}
impl ApiSecurityUse {
    pub(super) fn lower(
        &self,
        store: &mut Descriptors,
    ) -> Result<coakka_http_host_api_security_use_t> {
        let mut value = coakka_http_host_api_security_use_t::default();
        unsafe { coakka_http_host_api_security_use_init(&mut value) };
        if !self.scheme_reference.is_empty() {
            value.scheme_reference = span(&self.scheme_reference);
        }
        value.scope_count = count(self.scopes.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.scopes.len())?;
        for item in &self.scopes {
            list.push(span(item));
        }
        value.scopes = keep(&mut store.bytes, list)?;

        Ok(value)
    }
}
#[derive(Default)]
pub struct ApiSecurityRequirement {
    pub uses: Vec<ApiSecurityUse>,
}
impl ApiSecurityRequirement {
    pub(super) fn lower(
        &self,
        store: &mut Descriptors,
    ) -> Result<coakka_http_host_api_security_requirement_t> {
        let mut value = coakka_http_host_api_security_requirement_t::default();
        unsafe { coakka_http_host_api_security_requirement_init(&mut value) };
        value.use_count = count(self.uses.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.uses.len())?;
        for item in &self.uses {
            list.push(item.lower(store)?);
        }
        value.uses = keep(&mut store.api_security_use, list)?;

        Ok(value)
    }
}
/// Schemas are projected in order without recursive Rust traversal.
#[derive(Default)]
pub struct RouteApiMetadata {
    pub schemas: Vec<ApiSchema>,
    pub deprecated: Option<bool>,
    pub operation_id: Vec<u8>,
    pub summary: Vec<u8>,
    pub description: Vec<u8>,
    pub tags: Vec<Vec<u8>>,
    pub parameters: Vec<ApiParameter>,
    pub request_body: Option<ApiRequestBody>,
    pub responses: Vec<ApiResponse>,
    pub security_requirements: Vec<ApiSecurityRequirement>,
    pub schema_definitions: Vec<ApiSchemaDefinition>,
}
impl RouteApiMetadata {
    pub(super) fn lower(
        &self,
        store: &mut Descriptors,
    ) -> Result<coakka_http_host_route_api_metadata_t> {
        let mut value = coakka_http_host_route_api_metadata_t::default();
        unsafe { coakka_http_host_route_api_metadata_init(&mut value) };
        let mut definitions = Vec::new();
        // Reserve once before resolving any earlier schema by address.
        // The prefix may never move while later items refer to it.
        definitions.try_reserve_exact(self.schemas.len())?;
        for item in &self.schemas {
            definitions.push(item.lower(store, &definitions)?);
        }
        let schemas = &definitions;
        if let Some(x) = self.deprecated {
            value.deprecated = u8::from(x);
        }
        if !self.operation_id.is_empty() {
            value.operation_id = span(&self.operation_id);
        }
        if !self.summary.is_empty() {
            value.summary = span(&self.summary);
        }
        if !self.description.is_empty() {
            value.description = span(&self.description);
        }
        value.tag_count = count(self.tags.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.tags.len())?;
        for item in &self.tags {
            list.push(span(item));
        }
        value.tags = keep(&mut store.bytes, list)?;
        value.parameter_count = count(self.parameters.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.parameters.len())?;
        for item in &self.parameters {
            list.push(item.lower(store, schemas)?);
        }
        value.parameters = keep(&mut store.api_parameter, list)?;
        if let Some(input) = &self.request_body {
            let item = input.lower(store, schemas)?;
            value.request_body = one(&mut store.api_request_body, item)?;
        }
        value.response_count = count(self.responses.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.responses.len())?;
        for item in &self.responses {
            list.push(item.lower(store, schemas)?);
        }
        value.responses = keep(&mut store.api_response, list)?;
        value.security_requirement_count = count(self.security_requirements.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.security_requirements.len())?;
        for item in &self.security_requirements {
            list.push(item.lower(store)?);
        }
        value.security_requirements = keep(&mut store.api_security_requirement, list)?;
        value.schema_definition_count = count(self.schema_definitions.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.schema_definitions.len())?;
        for item in &self.schema_definitions {
            list.push(item.lower(schemas)?);
        }
        value.schema_definitions = keep(&mut store.api_schema_definition, list)?;
        keep(&mut store.api_schema, definitions)?;
        Ok(value)
    }
}
/// Logical route and host-selected handler identity. Core owns admission and matching.
#[derive(Default)]
pub struct RouteSpec {
    pub flags: Option<RouteFlags>,
    pub route_id: Option<u64>,
    pub handler_binding_id: Option<u64>,
    pub method: Vec<u8>,
    pub encoded_path_pattern: Vec<u8>,
    pub body_policy: BodyPolicy,
    pub api_metadata: Option<RouteApiMetadata>,
}
impl RouteSpec {
    pub(super) fn lower(&self, store: &mut Descriptors) -> Result<coakka_http_host_route_t> {
        let mut value = coakka_http_host_route_t::default();
        unsafe { coakka_http_host_route_init(&mut value) };
        if let Some(x) = self.flags {
            value.flags = x.0;
        }
        if let Some(x) = self.route_id {
            value.route_id = x;
        }
        if let Some(x) = self.handler_binding_id {
            value.handler_binding_id = x;
        }
        if !self.method.is_empty() {
            value.method = span(&self.method);
        }
        if !self.encoded_path_pattern.is_empty() {
            value.encoded_path_pattern = span(&self.encoded_path_pattern);
        }
        self.body_policy.apply(&mut value.body_policy);
        if let Some(input) = &self.api_metadata {
            let item = input.lower(store)?;
            value.api_metadata = one(&mut store.route_api_metadata, item)?;
        }

        Ok(value)
    }
}
#[derive(Default)]
pub struct StaticMount {
    pub flags: Option<StaticMountFlags>,
    pub url_prefix: Vec<u8>,
    pub root_path: Vec<u8>,
    pub index_file: Vec<u8>,
    pub spa_fallback_file: Vec<u8>,
    pub cache_control: Vec<u8>,
}
impl StaticMount {
    pub(super) fn lower(&self) -> Result<coakka_http_host_static_mount_t> {
        let mut value = coakka_http_host_static_mount_t::default();
        unsafe { coakka_http_host_static_mount_init(&mut value) };
        if let Some(x) = self.flags {
            value.flags = x.0;
        }
        if !self.url_prefix.is_empty() {
            value.url_prefix = span(&self.url_prefix);
        }
        if !self.root_path.is_empty() {
            value.root_path = span(&self.root_path);
        }
        if !self.index_file.is_empty() {
            value.index_file = span(&self.index_file);
        }
        if !self.spa_fallback_file.is_empty() {
            value.spa_fallback_file = span(&self.spa_fallback_file);
        }
        if !self.cache_control.is_empty() {
            value.cache_control = span(&self.cache_control);
        }

        Ok(value)
    }
}
#[derive(Default)]
pub struct MonitorOptions {
    pub event_capacity: Option<u32>,
    pub max_events_per_read: Option<u32>,
    pub categories: Option<MonitorCategory>,
    pub initial_collection: Option<MonitorCollection>,
    pub signal_reserved: Option<bool>,
    pub fixed_latency_buckets: Option<bool>,
}
impl MonitorOptions {
    fn apply(&self, value: &mut coakka_http_host_monitor_options_t) {
        if let Some(x) = self.event_capacity {
            value.event_capacity = x;
        }
        if let Some(x) = self.max_events_per_read {
            value.max_events_per_read = x;
        }
        if let Some(x) = self.categories {
            value.categories = x.0;
        }
        if let Some(x) = self.initial_collection {
            value.initial_collection = x.0;
        }
        if let Some(x) = self.signal_reserved {
            value.signal_reserved = u8::from(x);
        }
        if let Some(x) = self.fixed_latency_buckets {
            value.fixed_latency_buckets = u8::from(x);
        }
    }
}
/// Only supplied limits override SDK initialization. Units are part of the names.
#[derive(Default)]
pub struct LimitOptions {
    pub max_routes: Option<u32>,
    pub max_total_segments: Option<u32>,
    pub max_route_bytes: Option<u32>,
    pub max_total_route_metadata_bytes: Option<u64>,
    pub max_captures_per_route: Option<u32>,
    pub activation_history_capacity: Option<u32>,
    pub max_connections: Option<u32>,
    pub max_active_requests: Option<u32>,
    pub request_queue_capacity: Option<u32>,
    pub completion_queue_capacity: Option<u32>,
    pub completion_batch_size: Option<u32>,
    pub max_header_count: Option<u32>,
    pub max_header_bytes: Option<u32>,
    pub request_stream_chunk_slots: Option<u32>,
    pub request_stream_max_retained_items: Option<u32>,
    pub response_stream_chunk_slots: Option<u32>,
    pub response_stream_max_retained_items: Option<u32>,
    pub route_control_capacity: Option<u32>,
    pub route_control_history_capacity: Option<u32>,
    pub route_control_max_commands_per_turn: Option<u32>,
    pub terminal_queue_capacity: Option<u32>,
    pub deadline_tick_ms: Option<u32>,
    pub connection_timeout_batch_size: Option<u32>,
    pub max_request_body_bytes: Option<u64>,
    pub max_response_body_bytes: Option<u64>,
    pub keep_alive_timeout_ms: Option<u64>,
    pub header_timeout_ms: Option<u64>,
    pub body_timeout_ms: Option<u64>,
    pub handler_timeout_ms: Option<u64>,
    pub idle_timeout_ms: Option<u64>,
    pub drain_timeout_ms: Option<u64>,
    pub stop_timeout_ms: Option<u64>,
    pub response_write_timeout_ms: Option<u64>,
    pub request_stream_max_chunk_bytes: Option<u64>,
    pub request_stream_max_trailer_bytes: Option<u64>,
    pub request_stream_max_retained_bytes: Option<u64>,
    pub request_stream_max_total_retained_bytes: Option<u64>,
    pub response_stream_max_chunk_bytes: Option<u64>,
    pub response_stream_max_trailer_bytes: Option<u64>,
    pub response_stream_max_retained_bytes: Option<u64>,
    pub response_stream_max_total_retained_bytes: Option<u64>,
    pub request_notification_profile: Option<NotificationProfile>,
    pub terminal_notification_profile: Option<NotificationProfile>,
    pub event_loop_cpu_mask: Option<u64>,
}
impl LimitOptions {
    fn apply(&self, value: &mut coakka_http_host_limits_t) {
        if let Some(x) = self.max_routes {
            value.max_routes = x;
        }
        if let Some(x) = self.max_total_segments {
            value.max_total_segments = x;
        }
        if let Some(x) = self.max_route_bytes {
            value.max_route_bytes = x;
        }
        if let Some(x) = self.max_total_route_metadata_bytes {
            value.max_total_route_metadata_bytes = x;
        }
        if let Some(x) = self.max_captures_per_route {
            value.max_captures_per_route = x;
        }
        if let Some(x) = self.activation_history_capacity {
            value.activation_history_capacity = x;
        }
        if let Some(x) = self.max_connections {
            value.max_connections = x;
        }
        if let Some(x) = self.max_active_requests {
            value.max_active_requests = x;
        }
        if let Some(x) = self.request_queue_capacity {
            value.request_queue_capacity = x;
        }
        if let Some(x) = self.completion_queue_capacity {
            value.completion_queue_capacity = x;
        }
        if let Some(x) = self.completion_batch_size {
            value.completion_batch_size = x;
        }
        if let Some(x) = self.max_header_count {
            value.max_header_count = x;
        }
        if let Some(x) = self.max_header_bytes {
            value.max_header_bytes = x;
        }
        if let Some(x) = self.request_stream_chunk_slots {
            value.request_stream_chunk_slots = x;
        }
        if let Some(x) = self.request_stream_max_retained_items {
            value.request_stream_max_retained_items = x;
        }
        if let Some(x) = self.response_stream_chunk_slots {
            value.response_stream_chunk_slots = x;
        }
        if let Some(x) = self.response_stream_max_retained_items {
            value.response_stream_max_retained_items = x;
        }
        if let Some(x) = self.route_control_capacity {
            value.route_control_capacity = x;
        }
        if let Some(x) = self.route_control_history_capacity {
            value.route_control_history_capacity = x;
        }
        if let Some(x) = self.route_control_max_commands_per_turn {
            value.route_control_max_commands_per_turn = x;
        }
        if let Some(x) = self.terminal_queue_capacity {
            value.terminal_queue_capacity = x;
        }
        if let Some(x) = self.deadline_tick_ms {
            value.deadline_tick_ms = x;
        }
        if let Some(x) = self.connection_timeout_batch_size {
            value.connection_timeout_batch_size = x;
        }
        if let Some(x) = self.max_request_body_bytes {
            value.max_request_body_bytes = x;
        }
        if let Some(x) = self.max_response_body_bytes {
            value.max_response_body_bytes = x;
        }
        if let Some(x) = self.keep_alive_timeout_ms {
            value.keep_alive_timeout_ms = x;
        }
        if let Some(x) = self.header_timeout_ms {
            value.header_timeout_ms = x;
        }
        if let Some(x) = self.body_timeout_ms {
            value.body_timeout_ms = x;
        }
        if let Some(x) = self.handler_timeout_ms {
            value.handler_timeout_ms = x;
        }
        if let Some(x) = self.idle_timeout_ms {
            value.idle_timeout_ms = x;
        }
        if let Some(x) = self.drain_timeout_ms {
            value.drain_timeout_ms = x;
        }
        if let Some(x) = self.stop_timeout_ms {
            value.stop_timeout_ms = x;
        }
        if let Some(x) = self.response_write_timeout_ms {
            value.response_write_timeout_ms = x;
        }
        if let Some(x) = self.request_stream_max_chunk_bytes {
            value.request_stream_max_chunk_bytes = x;
        }
        if let Some(x) = self.request_stream_max_trailer_bytes {
            value.request_stream_max_trailer_bytes = x;
        }
        if let Some(x) = self.request_stream_max_retained_bytes {
            value.request_stream_max_retained_bytes = x;
        }
        if let Some(x) = self.request_stream_max_total_retained_bytes {
            value.request_stream_max_total_retained_bytes = x;
        }
        if let Some(x) = self.response_stream_max_chunk_bytes {
            value.response_stream_max_chunk_bytes = x;
        }
        if let Some(x) = self.response_stream_max_trailer_bytes {
            value.response_stream_max_trailer_bytes = x;
        }
        if let Some(x) = self.response_stream_max_retained_bytes {
            value.response_stream_max_retained_bytes = x;
        }
        if let Some(x) = self.response_stream_max_total_retained_bytes {
            value.response_stream_max_total_retained_bytes = x;
        }
        if let Some(x) = self.request_notification_profile {
            value.request_notification_profile = x.0;
        }
        if let Some(x) = self.terminal_notification_profile {
            value.terminal_notification_profile = x.0;
        }
        if let Some(x) = self.event_loop_cpu_mask {
            value.event_loop_cpu_mask = x;
        }
    }
}
#[derive(Default)]
pub struct Compression {
    pub enabled: Option<bool>,
    pub minimum_body_bytes: Option<u64>,
    pub maximum_body_bytes: Option<u64>,
    pub maximum_encoded_bytes: Option<u64>,
    pub workspace_bytes: Option<u64>,
    pub gzip_level: Option<i32>,
}
impl Compression {
    fn apply(&self, value: &mut coakka_http_host_compression_t) {
        if let Some(x) = self.enabled {
            value.enabled = u8::from(x);
        }
        if let Some(x) = self.minimum_body_bytes {
            value.minimum_body_bytes = x;
        }
        if let Some(x) = self.maximum_body_bytes {
            value.maximum_body_bytes = x;
        }
        if let Some(x) = self.maximum_encoded_bytes {
            value.maximum_encoded_bytes = x;
        }
        if let Some(x) = self.workspace_bytes {
            value.workspace_bytes = x;
        }
        if let Some(x) = self.gzip_level {
            value.gzip_level = x;
        }
    }
}
#[derive(Default)]
pub struct InspectionOptions {
    pub allow_plaintext_loopback: Option<bool>,
    pub runtime_instance_id: Option<u64>,
    pub runtime_generation: Option<u64>,
    pub bearer_file: Vec<u8>,
}
impl InspectionOptions {
    pub(super) fn lower(&self) -> Result<coakka_http_host_inspection_options_t> {
        let mut value = coakka_http_host_inspection_options_t::default();
        unsafe { coakka_http_host_inspection_options_init(&mut value) };
        if let Some(x) = self.allow_plaintext_loopback {
            value.allow_plaintext_loopback = u8::from(x);
        }
        if let Some(x) = self.runtime_instance_id {
            value.runtime_instance_id = x;
        }
        if let Some(x) = self.runtime_generation {
            value.runtime_generation = x;
        }
        if !self.bearer_file.is_empty() {
            value.bearer_file = span(&self.bearer_file);
        }

        Ok(value)
    }
}
/// Standalone or shared listener options. Omit fields to retain the SDK defaults.
#[derive(Default)]
pub struct Configuration {
    /// Enter the optional Core CPU scope before starting child threads.
    /// Closing the service releases the scope on this same OS thread.
    pub cpu_policy: Option<CpuPolicy>,
    pub port: Option<u16>,
    pub protocol: Option<Protocol>,
    pub security: Option<Security>,
    pub bind_address: Vec<u8>,
    pub credential_generation: Option<u64>,
    pub credential_id: Vec<u8>,
    pub certificate_chain_file: Vec<u8>,
    pub private_key_file: Vec<u8>,
    pub trust_roots_file: Vec<u8>,
    pub use_io_uring: Option<bool>,
    pub limits: LimitOptions,
    pub monitor: MonitorOptions,
    pub static_mounts: Vec<StaticMount>,
    pub max_total_static_assets: Option<u32>,
    pub file_authorities: Vec<FileAuthority>,
    pub outbound_targets: Vec<OutboundTarget>,
    pub outbound_trusts: Vec<OutboundTrust>,
    pub outbound_identities: Vec<OutboundIdentity>,
    pub compression: Compression,
    pub reserve_websocket: Option<bool>,
    pub omit_buffered_success_events: Option<bool>,
    pub execution: Option<ExecutionOptions>,
}
impl Configuration {
    pub(super) fn lower(
        &self,
        store: &mut Descriptors,
    ) -> Result<coakka_http_host_configuration_t> {
        let mut value = coakka_http_host_configuration_t::default();
        unsafe { coakka_http_host_configuration_init(&mut value) };
        if let Some(x) = self.port {
            value.port = x;
        }
        if let Some(x) = self.protocol {
            value.protocol = x.0;
        }
        if let Some(x) = self.security {
            value.security = x.0;
        }
        if !self.bind_address.is_empty() {
            value.bind_address = span(&self.bind_address);
        }
        if let Some(x) = self.credential_generation {
            value.credential_generation = x;
        }
        if !self.credential_id.is_empty() {
            value.credential_id = span(&self.credential_id);
        }
        if !self.certificate_chain_file.is_empty() {
            value.certificate_chain_file = span(&self.certificate_chain_file);
        }
        if !self.private_key_file.is_empty() {
            value.private_key_file = span(&self.private_key_file);
        }
        if !self.trust_roots_file.is_empty() {
            value.trust_roots_file = span(&self.trust_roots_file);
        }
        if let Some(x) = self.use_io_uring {
            value.use_io_uring = u8::from(x);
        }
        self.limits.apply(&mut value.limits);
        self.monitor.apply(&mut value.monitor);
        value.static_mount_count = count(self.static_mounts.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.static_mounts.len())?;
        for item in &self.static_mounts {
            list.push(item.lower()?);
        }
        value.static_mounts = keep(&mut store.static_mount, list)?;
        if let Some(x) = self.max_total_static_assets {
            value.max_total_static_assets = x;
        }
        value.file_authority_count = count(self.file_authorities.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.file_authorities.len())?;
        for item in &self.file_authorities {
            list.push(item.lower()?);
        }
        value.file_authorities = keep(&mut store.file_authority, list)?;
        value.outbound_target_count = count(self.outbound_targets.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.outbound_targets.len())?;
        for item in &self.outbound_targets {
            list.push(item.lower(store)?);
        }
        value.outbound_targets = keep(&mut store.outbound_target, list)?;
        value.outbound_trust_count = count(self.outbound_trusts.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.outbound_trusts.len())?;
        for item in &self.outbound_trusts {
            list.push(item.lower()?);
        }
        value.outbound_trusts = keep(&mut store.outbound_trust, list)?;
        value.outbound_identity_count = count(self.outbound_identities.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.outbound_identities.len())?;
        for item in &self.outbound_identities {
            list.push(item.lower()?);
        }
        value.outbound_identities = keep(&mut store.outbound_identity, list)?;
        self.compression.apply(&mut value.compression);
        if let Some(x) = self.reserve_websocket {
            value.reserve_websocket = u8::from(x);
        }
        if let Some(x) = self.omit_buffered_success_events {
            value.omit_buffered_success_events = u8::from(x);
        }
        if let Some(input) = &self.execution {
            let item = input.lower()?;
            value.execution = one(&mut store.execution_options, item)?;
        }

        Ok(value)
    }
}
#[derive(Default)]
pub struct TlsReloadRequest {
    pub mode: Option<TlsReloadMode>,
    pub security: Option<Security>,
    pub expected_generation: Option<u64>,
    pub credential_generation: Option<u64>,
    pub credential_id: Vec<u8>,
    pub certificate_chain_file: Vec<u8>,
    pub private_key_file: Vec<u8>,
    pub trust_roots_file: Vec<u8>,
}
impl TlsReloadRequest {
    pub(super) fn lower(&self) -> Result<coakka_http_host_tls_reload_request_t> {
        let mut value = coakka_http_host_tls_reload_request_t::default();
        unsafe { coakka_http_host_tls_reload_request_init(&mut value) };
        if let Some(x) = self.mode {
            value.mode = x.0;
        }
        if let Some(x) = self.security {
            value.security = x.0;
        }
        if let Some(x) = self.expected_generation {
            value.expected_generation = x;
        }
        if let Some(x) = self.credential_generation {
            value.credential_generation = x;
        }
        if !self.credential_id.is_empty() {
            value.credential_id = span(&self.credential_id);
        }
        if !self.certificate_chain_file.is_empty() {
            value.certificate_chain_file = span(&self.certificate_chain_file);
        }
        if !self.private_key_file.is_empty() {
            value.private_key_file = span(&self.private_key_file);
        }
        if !self.trust_roots_file.is_empty() {
            value.trust_roots_file = span(&self.trust_roots_file);
        }

        Ok(value)
    }
}
#[derive(Default)]
pub struct FileAuthority {
    pub max_active_files: Option<u32>,
    pub authority_id: Option<u64>,
    pub root_path: Vec<u8>,
    pub max_file_bytes: Option<u64>,
}
impl FileAuthority {
    pub(super) fn lower(&self) -> Result<coakka_http_host_file_authority_t> {
        let mut value = coakka_http_host_file_authority_t::default();
        unsafe { coakka_http_host_file_authority_init(&mut value) };
        if let Some(x) = self.max_active_files {
            value.max_active_files = x;
        }
        if let Some(x) = self.authority_id {
            value.authority_id = x;
        }
        if !self.root_path.is_empty() {
            value.root_path = span(&self.root_path);
        }
        if let Some(x) = self.max_file_bytes {
            value.max_file_bytes = x;
        }

        Ok(value)
    }
}
#[derive(Default)]
pub struct OutboundEndpoint {
    pub weight: Option<u32>,
    pub node_id: Vec<u8>,
    pub connect_host: Vec<u8>,
    pub connect_port: Option<u16>,
    pub http_authority: Vec<u8>,
    pub security: Option<Security>,
    pub available: Option<u32>,
    pub tls_peer_identity: Vec<u8>,
    pub tls_trust_generation: Option<u64>,
    pub tls_client_identity_generation: Option<u64>,
}
impl OutboundEndpoint {
    pub(super) fn lower(&self) -> Result<coakka_http_host_outbound_endpoint_t> {
        let mut value = coakka_http_host_outbound_endpoint_t::default();
        unsafe { coakka_http_host_outbound_endpoint_init(&mut value) };
        if let Some(x) = self.weight {
            value.weight = x;
        }
        if !self.node_id.is_empty() {
            value.node_id = span(&self.node_id);
        }
        if !self.connect_host.is_empty() {
            value.connect_host = span(&self.connect_host);
        }
        if let Some(x) = self.connect_port {
            value.connect_port = x;
        }
        if !self.http_authority.is_empty() {
            value.http_authority = span(&self.http_authority);
        }
        if let Some(x) = self.security {
            value.security = x.0;
        }
        if let Some(x) = self.available {
            value.available = x;
        }
        if !self.tls_peer_identity.is_empty() {
            value.tls_peer_identity = span(&self.tls_peer_identity);
        }
        if let Some(x) = self.tls_trust_generation {
            value.tls_trust_generation = x;
        }
        if let Some(x) = self.tls_client_identity_generation {
            value.tls_client_identity_generation = x;
        }

        Ok(value)
    }
}
#[derive(Default)]
pub struct OutboundTarget {
    pub strategy: Option<OutboundStrategy>,
    pub name: Vec<u8>,
    pub generation: Option<u64>,
    pub endpoints: Vec<OutboundEndpoint>,
}
impl OutboundTarget {
    pub(super) fn lower(
        &self,
        store: &mut Descriptors,
    ) -> Result<coakka_http_host_outbound_target_t> {
        let mut value = coakka_http_host_outbound_target_t::default();
        unsafe { coakka_http_host_outbound_target_init(&mut value) };
        if let Some(x) = self.strategy {
            value.strategy = x.0;
        }
        if !self.name.is_empty() {
            value.name = span(&self.name);
        }
        if let Some(x) = self.generation {
            value.generation = x;
        }
        value.endpoint_count = count(self.endpoints.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.endpoints.len())?;
        for item in &self.endpoints {
            list.push(item.lower()?);
        }
        value.endpoints = keep(&mut store.outbound_endpoint, list)?;

        Ok(value)
    }
}
#[derive(Default)]
pub struct OutboundTrust {
    pub generation: Option<u64>,
    pub ca_pem: Vec<u8>,
}
impl OutboundTrust {
    pub(super) fn lower(&self) -> Result<coakka_http_host_outbound_trust_t> {
        let mut value = coakka_http_host_outbound_trust_t::default();
        unsafe { coakka_http_host_outbound_trust_init(&mut value) };
        if let Some(x) = self.generation {
            value.generation = x;
        }
        if !self.ca_pem.is_empty() {
            value.ca_pem = span(&self.ca_pem);
        }

        Ok(value)
    }
}
/// PEM material is borrowed only during startup. Avoid logging private keys.
#[derive(Default)]
pub struct OutboundIdentity {
    pub generation: Option<u64>,
    pub certificate_chain_pem: Vec<u8>,
    pub private_key_pem: Vec<u8>,
}
impl OutboundIdentity {
    pub(super) fn lower(&self) -> Result<coakka_http_host_outbound_identity_t> {
        let mut value = coakka_http_host_outbound_identity_t::default();
        unsafe { coakka_http_host_outbound_identity_init(&mut value) };
        if let Some(x) = self.generation {
            value.generation = x;
        }
        if !self.certificate_chain_pem.is_empty() {
            value.certificate_chain_pem = span(&self.certificate_chain_pem);
        }
        if !self.private_key_pem.is_empty() {
            value.private_key_pem = span(&self.private_key_pem);
        }

        Ok(value)
    }
}
#[derive(Default)]
pub struct ExecutionOptions {
    pub mode: Option<ExecutionMode>,
    pub event_loop_count: Option<u32>,
}
impl ExecutionOptions {
    pub(super) fn lower(&self) -> Result<coakka_http_execution_options_t> {
        let mut value = coakka_http_execution_options_t::default();
        value.struct_size = std::mem::size_of_val(&value) as u32;
        if let Some(x) = self.mode {
            value.mode = x.0;
        }
        if let Some(x) = self.event_loop_count {
            value.event_loop_count = x;
        }

        Ok(value)
    }
}
#[derive(Default)]
pub struct RebindRequest {
    pub activation_id: Option<u64>,
    pub expected_route_generation: Option<u64>,
    pub route_id: Option<u64>,
    pub expected_binding_revision: Option<u64>,
    pub new_handler_binding_id: Option<u64>,
}
impl RebindRequest {
    pub(super) fn lower(&self) -> Result<coakka_http_host_rebind_request_t> {
        let mut value = coakka_http_host_rebind_request_t::default();
        unsafe { coakka_http_host_rebind_request_init(&mut value) };
        if let Some(x) = self.activation_id {
            value.activation_id = x;
        }
        if let Some(x) = self.expected_route_generation {
            value.expected_route_generation = x;
        }
        if let Some(x) = self.route_id {
            value.route_id = x;
        }
        if let Some(x) = self.expected_binding_revision {
            value.expected_binding_revision = x;
        }
        if let Some(x) = self.new_handler_binding_id {
            value.new_handler_binding_id = x;
        }

        Ok(value)
    }
}
#[derive(Default)]
pub struct PublicationRequest {
    pub activation_id: Option<u64>,
    pub expected_route_generation: Option<u64>,
    pub expected_metadata_generation: Option<u64>,
    pub expected_binding_change_sequence: Option<u64>,
    pub routes: Vec<RouteSpec>,
}
impl PublicationRequest {
    pub(super) fn lower(
        &self,
        store: &mut Descriptors,
    ) -> Result<coakka_http_host_publication_request_t> {
        let mut value = coakka_http_host_publication_request_t::default();
        unsafe { coakka_http_host_publication_request_init(&mut value) };
        if let Some(x) = self.activation_id {
            value.activation_id = x;
        }
        if let Some(x) = self.expected_route_generation {
            value.expected_route_generation = x;
        }
        if let Some(x) = self.expected_metadata_generation {
            value.expected_metadata_generation = x;
        }
        if let Some(x) = self.expected_binding_change_sequence {
            value.expected_binding_change_sequence = x;
        }
        value.route_count = count(self.routes.len())?;
        let mut list = Vec::new();
        list.try_reserve_exact(self.routes.len())?;
        for item in &self.routes {
            list.push(item.lower(store)?);
        }
        value.routes = keep(&mut store.route, list)?;

        Ok(value)
    }
}
#[derive(Default)]
pub struct MonitorPolicyOptions {
    pub collection: Option<MonitorCollection>,
    pub notification: Option<MonitorNotification>,
    pub latency: Option<MonitorLatency>,
    pub active_event_capacity: Option<u32>,
    pub aggregate_categories: Option<MonitorCategory>,
    pub event_categories: Option<MonitorCategory>,
}
impl MonitorPolicyOptions {
    pub(super) fn lower(&self) -> Result<coakka_http_host_monitor_policy_t> {
        let mut value = coakka_http_host_monitor_policy_t::default();
        unsafe { coakka_http_host_monitor_policy_init(&mut value) };
        if let Some(x) = self.collection {
            value.collection = x.0;
        }
        if let Some(x) = self.notification {
            value.notification = x.0;
        }
        if let Some(x) = self.latency {
            value.latency = x.0;
        }
        if let Some(x) = self.active_event_capacity {
            value.active_event_capacity = x;
        }
        if let Some(x) = self.aggregate_categories {
            value.aggregate_categories = x.0;
        }
        if let Some(x) = self.event_categories {
            value.event_categories = x.0;
        }

        Ok(value)
    }
}
#[derive(Default)]
pub struct ServicePlanRequest {
    pub required_capabilities: Option<Capabilities>,
    pub adapter_capabilities: Option<Capabilities>,
}
impl ServicePlanRequest {
    pub(super) fn lower(&self) -> Result<coakka_http_host_service_plan_request_t> {
        let mut value = coakka_http_host_service_plan_request_t::default();
        unsafe { coakka_http_host_service_plan_request_init(&mut value) };
        if let Some(x) = self.required_capabilities {
            value.required_capabilities = x.0;
        }
        if let Some(x) = self.adapter_capabilities {
            value.adapter_capabilities = x.0;
        }

        Ok(value)
    }
}
