//! Control operations expose the call status separately from the native
//! outcome. An unresolved activation is not a refusal or an implicit retry.
use super::*;

/// Inspect both the call status and the initialized SDK outcome. A rejected
/// policy can include the still-effective generation. A timeout alone never
/// proves whether an activation was applied.
#[must_use]
#[derive(Debug)]
pub struct Outcome<T> {
    pub status: Status,
    pub value: T,
}

#[derive(Debug)]
pub struct RouteSnapshot {
    pub identity: RouteIdentity,
    pub routes: Vec<RouteState>,
}

#[derive(Debug)]
pub struct MonitorRead {
    pub page: MonitorPage,
    pub events: Vec<MonitorEvent>,
}

// One initialized, pointer-free SDK output per call. Do not project an
// unchanged initializer as a successful observation on a failed read.
macro_rules! snapshot {
    ($method:ident,$ty:ident,$init:ident,$get:ident) => {
        pub fn $method(&self) -> Result<$ty> {
            let service = self.host.handle()?;
            let mut out = Default::default();
            unsafe {
                $init(&mut out);
                check($get(service, &mut out))?;
            }
            Ok($ty::read(&out))
        }
    };
}

impl Runtime {
    pub fn features() -> Result<Capabilities> {
        abi()?;
        Ok(Capabilities(unsafe { coakka_http_host_features() }))
    }
    pub fn runtime_info() -> Result<RuntimeInfo> {
        abi()?;
        let mut out = Default::default();
        unsafe {
            coakka_http_host_runtime_info_init(&mut out);
            check(coakka_http_host_runtime_inspect(&mut out))?;
        }
        Ok(RuntimeInfo::read(&out))
    }
    pub fn plan(request: &ServicePlanRequest) -> Result<ServicePlan> {
        abi()?;
        let input = request.lower()?;
        let mut out = Default::default();
        unsafe {
            coakka_http_host_service_plan_init(&mut out);
            check(coakka_http_host_plan_service(&input, &mut out))?;
        }
        Ok(ServicePlan::read(&out))
    }
    pub fn multi_supported() -> Result<bool> {
        abi()?;
        Ok(multi()?.supported_profiles & RUST_HTTP_MULTI_LISTENER_HTTPS_ALL_THREE != 0)
    }
    pub fn listener_info(&self) -> Result<ListenerInfo> {
        let inspect = multi()?.inspect.ok_or(Error::Core(Status::UNSUPPORTED))?;
        let mut out = coakka_http_host_multi_listener_info_v1_t::default();
        out.struct_size = std::mem::size_of_val(&out) as u32;
        check(unsafe { inspect(self.host.handle()?, &mut out) })?;
        Ok(ListenerInfo::read(&out))
    }
    pub fn cpu_info(&self) -> Result<Option<CpuInfo>> {
        self.host.handle()?;
        let Some(scope) = &self.host.cpu else {
            return Ok(None);
        };
        let mut out = coakka_http_host_cpu_info_t::default();
        out.struct_size = std::mem::size_of_val(&out) as u32;
        check(unsafe { coakka_http_host_cpu_scope_info(scope.0, &mut out) })?;
        Ok(Some(CpuInfo::read(&out)))
    }
    pub fn info(&self) -> Result<ServiceInfo> {
        self.host.info()
    }
    snapshot!(
        limits,
        EffectiveLimits,
        coakka_http_host_limits_init,
        coakka_http_host_service_limits
    );
    snapshot!(
        health,
        Health,
        coakka_http_host_health_init,
        coakka_http_host_service_health
    );
    snapshot!(
        tls_credentials,
        TlsCredentials,
        coakka_http_host_tls_credentials_init,
        coakka_http_host_tls_credentials
    );
    snapshot!(
        monitor_config,
        MonitorConfig,
        coakka_http_host_monitor_config_init,
        coakka_http_host_monitor_config
    );
    snapshot!(
        monitor_snapshot,
        MonitorSnapshot,
        coakka_http_host_monitor_snapshot_init,
        coakka_http_host_monitor_snapshot
    );
    pub fn probe_liveness(&self, wait: Duration) -> Result<Health> {
        let mut out = Default::default();
        unsafe {
            coakka_http_host_health_init(&mut out);
            check(coakka_http_host_probe_liveness(
                self.host.handle()?,
                millis(wait)?,
                &mut out,
            ))?;
        }
        Ok(Health::read(&out))
    }
    pub fn route_snapshot(&self) -> Result<RouteSnapshot> {
        let service = self.host.handle()?;
        let capacity = self.limits()?.max_routes;
        let mut items = Vec::new();
        items.try_reserve_exact(capacity as usize)?;
        items.resize(capacity as usize, coakka_http_host_route_state_t::default());
        let mut out = Default::default();
        unsafe {
            coakka_http_host_route_identity_init(&mut out);
            check(coakka_http_host_route_snapshot(
                service,
                items.as_mut_ptr(),
                capacity,
                &mut out,
            ))?;
        }
        let rows = items
            .get(..out.route_count as usize)
            .ok_or(Error::Projection("route count exceeds storage"))?;
        let mut routes = Vec::new();
        routes.try_reserve_exact(rows.len())?;
        routes.extend(rows.iter().map(RouteState::read));
        Ok(RouteSnapshot {
            identity: RouteIdentity::read(&out),
            routes,
        })
    }
    pub fn rebind(&mut self, request: &RebindRequest) -> Result<Outcome<RebindOutcome>> {
        let input = request.lower()?;
        let mut out = Default::default();
        let status = unsafe {
            coakka_http_host_rebind_outcome_init(&mut out);
            coakka_http_host_rebind(self.host.handle()?, &input, &mut out)
        };
        Ok(Outcome {
            status: Status(status),
            value: RebindOutcome::read(&out),
        })
    }
    pub fn publish_routes(
        &mut self,
        request: &PublicationRequest,
    ) -> Result<Outcome<PublicationOutcome>> {
        let mut store = Descriptors::default();
        let input = request.lower(&mut store)?;
        let mut out = Default::default();
        let status = unsafe {
            coakka_http_host_publication_outcome_init(&mut out);
            coakka_http_host_publish_routes(self.host.handle()?, &input, &mut out)
        };
        Ok(Outcome {
            status: Status(status),
            value: PublicationOutcome::read(&out),
        })
    }
    pub fn reload_tls(&mut self, request: &TlsReloadRequest) -> Result<Outcome<TlsReloadOutcome>> {
        let input = request.lower()?;
        let mut out = Default::default();
        let status = unsafe {
            coakka_http_host_tls_reload_outcome_init(&mut out);
            coakka_http_host_tls_reload(self.host.handle()?, &input, &mut out)
        };
        Ok(Outcome {
            status: Status(status),
            value: TlsReloadOutcome::read(&out),
        })
    }
    pub fn monitor_enabled(&self) -> Result<bool> {
        Ok(unsafe { coakka_http_host_monitor_enabled(self.host.handle()?) != 0 })
    }
    pub fn monitor_apply(
        &mut self,
        expected_generation: u64,
        policy: &MonitorPolicyOptions,
    ) -> Result<Outcome<MonitorApplyOutcome>> {
        let input = policy.lower()?;
        let mut out = Default::default();
        let status = unsafe {
            coakka_http_host_monitor_apply_outcome_init(&mut out);
            coakka_http_host_monitor_apply(
                self.host.handle()?,
                expected_generation,
                &input,
                &mut out,
            )
        };
        Ok(Outcome {
            status: Status(status),
            value: MonitorApplyOutcome::read(&out),
        })
    }
    pub fn monitor_read(&mut self, after: u64, maximum: u32) -> Result<MonitorRead> {
        let mut buffer =
            [coakka_http_host_monitor_event_t::default(); RUST_HTTP_MAX_MONITOR_READ as usize];
        let mut page = Default::default();
        unsafe {
            for item in &mut buffer {
                coakka_http_host_monitor_event_init(item);
            }
            coakka_http_host_monitor_page_init(&mut page);
            check(coakka_http_host_monitor_read(
                self.host.handle()?,
                after,
                maximum,
                buffer.as_mut_ptr(),
                RUST_HTTP_MAX_MONITOR_READ,
                &mut page,
            ))?;
        }
        let rows = buffer
            .get(..page.count as usize)
            .ok_or(Error::Projection("monitor page exceeds storage"))?;
        let mut events = Vec::new();
        events.try_reserve_exact(rows.len())?;
        events.extend(rows.iter().map(MonitorEvent::read));
        Ok(MonitorRead {
            page: MonitorPage::read(&page),
            events,
        })
    }
    pub fn monitor_wait(&mut self, wait: Duration) -> Result<()> {
        check(unsafe { coakka_http_host_monitor_wait(self.host.handle()?, millis(wait)?) })
    }
    pub fn monitor_interrupt(&mut self) -> Result<()> {
        check(unsafe { coakka_http_host_monitor_interrupt(self.host.handle()?) })
    }
    pub fn interrupt_requests(&mut self) -> Result<()> {
        check(unsafe { coakka_http_host_interrupt_requests(self.host.handle()?) })
    }
    pub fn interrupt_outbound(&mut self) -> Result<()> {
        check(unsafe { coakka_http_host_interrupt_outbound(self.host.handle()?) })
    }
}
