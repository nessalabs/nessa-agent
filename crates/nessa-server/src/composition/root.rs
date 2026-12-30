use crate::cli::entrypoint::{Command, LocalProvisioning, ServerOptions, HELP};
use crate::conversation::application::{
    CatalogueReadError, ConversationError, RecordReadError, ReviewNoticeAuditor,
};
#[cfg(any(target_os = "macos", target_os = "linux"))]
use crate::desktop_runtime::application::{restore_retirement, retire};
use crate::env::Environment;
use crate::mcp_servers::application::Unfinished;
use crate::product::ProductRouteState;
use crate::server::entrypoint::http;
use crate::timer::clock;
use crate::webhooks::infrastructure::WebhookRuntime;
use crate::{
    app::dependencies::RuntimeDependencies,
    core::{
        Launch, NativeFailure, NativeShutdownFailure, RunError, ServeAndShutdown, ShutdownFailure,
        ShutdownReport,
    },
    env::UptimeBackend,
};
use axum::{serve::Listener, Extension, Router};
#[cfg(any(target_os = "macos", target_os = "linux"))]
use nessa_conversation_local::desktop_runtime::{ConversationDirectory, RetirementFiles};
#[cfg(unix)]
use nessa_conversation_local::mcp_servers::relay_socket;
use nessa_gateway_desk::previews::preview_routes;
use nessa_gateway_endpoint::{
    application::PublishGatewayEndpoint,
    domain::{
        EndpointIdentity, GatewayEndpoint, GatewayEndpointAdvertisement, ListenRecord,
        ManagedRuntimeIdentity,
    },
    infrastructure::{listen_record, FileEndpointPublication},
};
use nessa_gateway_live::live_route;
use nessa_gateway_sessions::ServiceDecisions;
use std::future::Future;
use std::io::{Error, Write};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
#[cfg(unix)]
use tokio::signal::unix::{signal, SignalKind};
use tokio::{net::TcpStream, task::JoinError};
use uuid::Uuid;

fn print_limits() -> Result<(), RunError> {
    let directory = Environment::auth_directory_from_system()?;
    let config = super::runtime_config::RuntimeConfig::load(&directory)?;
    let limits = config.limits()?;
    let session = config.session()?;
    let review_wait = config
        .agents
        .as_ref()
        .map_or(super::agent::REVIEW_WAIT, |agents| agents.review_wait());
    let threads = config.subagents.limits();
    let document = crate::limits::effective_json(&limits, &session, review_wait, threads);
    let mut bytes = serde_json::to_vec(&document)
        .map_err(|error| RunError::RuntimeConfig(error.to_string()))?;
    bytes.push(b'\n');
    std::io::stdout().write_all(&bytes)?;
    Ok(())
}

pub struct CompositionRoot;

impl CompositionRoot {
    pub async fn run(command: Command, launch: &Launch) -> Result<(), RunError> {
        match command {
            Command::Help => {
                std::io::stdout().write_all(HELP.as_bytes())?;
                Ok(())
            }
            Command::Server(options) => Self::serve(options, launch).await,
            Command::Desktop(directory) => Self::serve_desktop(&directory, launch).await,
            Command::Offline(mut args) => {
                if args.get(1).is_some_and(|v| v == "init")
                    && !args.iter().any(|v| v == "--owner-token-file")
                {
                    let directory = Environment::auth_directory_from_system()?.join("surfaces");
                    nessa_local_storage::create_directory(&directory)
                        .map_err(|e| RunError::Authentication(e.to_string()))?;
                    args.splice(
                        2..2,
                        [
                            "--owner-token-file".into(),
                            directory
                                .join("nessa-cli.token")
                                .to_string_lossy()
                                .into_owned(),
                        ],
                    );
                }
                let config = Environment::from_system()?;
                if config.shared_deployment().is_none() {
                    return super::auth_command::execute(
                        &args,
                        &super::credential_registry::RegistrySource::File,
                    );
                }
                let leader = super::leader::lead_now(&config).await?;
                let done = super::auth_command::execute_with_leader(
                    &args,
                    super::credential_registry::RegistryOpenContext::LocalAuthCommand,
                    &leader.registry_source(),
                    Some(&leader),
                );
                leader.release().await?;
                done
            }
            Command::Token {
                credential_file,
                ttl_seconds,
            } => super::cli::online(true, credential_file, ttl_seconds),
            Command::VaultSession => super::vault_session::serve(),
            Command::Doctor { credential_file } => super::cli::online(false, credential_file, None),
            Command::Call {
                method,
                params,
                credential_file,
                gateway: None,
            } => super::cli::call(&method, &params, credential_file),
            Command::Call {
                method,
                params,
                gateway: Some(gateway),
                ..
            } => blocking(move || super::cli::hosted_call(&method, &params, &gateway)).await,
            #[cfg(unix)]
            Command::ServeFolder { root } => nessa_away::infrastructure::serve_folder(&root)
                .await
                .map_err(|error| RunError::Agent(error.to_string())),
            #[cfg(not(unix))]
            Command::ServeFolder { .. } => Err(RunError::Agent(
                "moving a folder needs a Unix system".into(),
            )),
            Command::Login { gateway } => blocking(move || super::cli::login(&gateway)).await,
            Command::Logout { gateway } => blocking(move || super::cli::logout(&gateway)).await,
            Command::Mcp { credential_file } => super::cli::mcp(credential_file),
            Command::WebLink { credential_file } => super::cli::print_web_link(credential_file),
            Command::Limits => print_limits(),
            Command::IssueProvider(command) => super::github_issue_provider::execute(command).await,
            Command::GithubConnect {
                repository,
                accept_gap,
                passphrase_stdin,
            } => super::github_relay::connect(repository, accept_gap, passphrase_stdin).await,
            Command::GithubEvents {
                repository,
                passphrase_stdin,
            } => super::github_relay::events(repository, passphrase_stdin).await,
            Command::GithubDisconnect {
                repository,
                passphrase_stdin,
            } => super::github_relay::disconnect(repository, passphrase_stdin).await,
            #[cfg(unix)]
            Command::McpRelay {
                socket,
                server,
                configuration,
            } => {
                let ended = relay_socket::run(&socket, &server, &configuration).await;
                let status = match ended {
                    Ok(()) => 0,
                    Err(failure) => {
                        tracing::error!(%failure, "MCP stand-in ended without serving");
                        1
                    }
                };
                std::process::exit(status)
            }
            #[cfg(not(unix))]
            Command::McpRelay { .. } => {
                Err(RunError::Agent("MCP stand-ins require Unix sockets".into()))
            }
            Command::LentTool(command) => super::cli::lent_tool(command).await,
            Command::EgressServe { help } => super::egress::execute(help).await,
            Command::Enterprise(command) => super::enterprise_command::execute(command).await,
            #[cfg(unix)]
            Command::TokenHelper { provider } => {
                std::process::exit(nessa_sandbox_host::local_team::print_token(&provider))
            }
            #[cfg(not(unix))]
            Command::TokenHelper { .. } => Err(RunError::Agent(
                "the token helper requires Unix sockets".into(),
            )),
            Command::Deployment(command) => super::deployment_command::execute(command).await,
            #[cfg(unix)]
            Command::Cell(command) => super::cell::execute(command).await,
            #[cfg(not(unix))]
            Command::Cell(_) => Err(RunError::Agent(
                "nessa cell: a cell runs on a unix machine".into(),
            )),
            Command::RelayServe { listen, org } => {
                super::relay_command::execute(&listen, org).await
            }
            Command::Service(invocation) => {
                nessa_telemetry::blocking(move || super::host_service::execute(invocation))
                    .await
                    .map_err(|error| RunError::Runtime(error.to_string()))?
            }
            Command::Host(invocation) => {
                nessa_telemetry::blocking(move || super::host_command::execute(invocation))
                    .await
                    .map_err(|error| RunError::Runtime(error.to_string()))?
            }
        }
    }

    pub async fn serve(options: ServerOptions, launch: &Launch) -> Result<(), RunError> {
        let runtime = options
            .runtime
            .as_deref()
            .map(std::fs::canonicalize)
            .transpose()
            .map_err(|error| {
                RunError::Runtime(format!("--runtime could not be resolved: {error}"))
            })?;
        Self::serve_runtime(runtime.as_deref(), Service::Headless, options, launch).await
    }

    async fn serve_desktop(bundle: &std::path::Path, launch: &Launch) -> Result<(), RunError> {
        Self::serve_runtime(
            Some(bundle),
            Service::Desktop,
            ServerOptions::new(LocalProvisioning::Automatic),
            launch,
        )
        .await
    }

    async fn serve_runtime(
        bundle: Option<&std::path::Path>,
        service: Service,
        options: ServerOptions,
        launch: &Launch,
    ) -> Result<(), RunError> {
        launch.forget_startup_failure();
        let config = Environment::from_system()?;
        check_server_options(&options, &config)?;
        let leader = super::leader::lead(&config).await?;
        leader.stop_when_deposed();
        let namespace = config
            .auth_directory
            .as_ref()
            .and_then(|directory| directory.parent())
            .map(std::path::Path::to_path_buf);
        let accepted_restore = leader.accepted_restore().cloned();
        let deferred_open = match (namespace, accepted_restore) {
            (Some(namespace), Some(binding)) => {
                let policy =
                    nessa_backup::infrastructure::CedarInventoryPolicy::new().map_err(|_| {
                        crate::core::RunError::Restore("restore policy could not be loaded".into())
                    })?;
                Some(std::sync::Arc::new(
                    nessa_server_backup::GatewayDeferredOpen::new(namespace, binding, policy),
                ))
            }
            _ => None,
        };
        if options.provisioning == LocalProvisioning::Automatic {
            super::provisioning::ensure_local_credentials(
                &config,
                leader.registry_source(),
                Some(&leader),
            )?;
        }
        let dependencies = runtime_dependencies(&config);
        let (desktop_identity, composed) = tokio::try_join!(
            desktop_identity(bundle, service),
            super::local_auth::product_state(
                &config,
                dependencies.clock.clone(),
                bundle,
                &leader,
                deferred_open.map(nessa_server_backup::preparation_for),
            ),
        )?;
        let mut headless_vault_session = match options.vault_passphrase_file {
            Some(passphrase_file) => {
                let vault = composed.vault.clone();
                let session = nessa_telemetry::blocking(move || {
                    super::vault::bootstrap_headless(
                        &vault,
                        &super::vault::FilePassphraseSource(passphrase_file),
                    )
                })
                .await
                .map_err(|error| RunError::Runtime(format!("headless vault task failed: {error}")))?
                .map_err(|error| RunError::Authentication(error.to_string()))?;
                if let Some(github) = &composed.routes.accounts.github {
                    if github.restore().await.is_err() {
                        tracing::warn!(
                            "headless vault unlocked; saved GitHub connection could not be restored"
                        );
                    }
                }
                Some(session)
            }
            None => None,
        };
        let super::local_auth::LocalProduct {
            routes: product,
            vault: _,
            devices,
            compute,
            desk,
            agent_updates,
            webhooks,
            webhook_delivery,
            record_reader,
            catalogue_reader,
            warm_ups,
            mcp,
            native,
            #[cfg(unix)]
            reserve,
            #[cfg(unix)]
            restart,
            sandboxes,
            deployment_secrets,
            github_app,
            voice,
            github_live,
            workflows,
            documents,
            grant_policy,
            auth_revisions,
        } = composed;
        let conversations = product.conversation.service.clone();
        let warm_ups = Arc::new(warm_ups);
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        let retirement_clock = product.clock.clone();
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        let retirement_files = if let Some(identity) = &desktop_identity {
            let root = config
                .auth_directory
                .as_ref()
                .and_then(|path| path.parent())
                .ok_or_else(|| RunError::Agent("missing desktop namespace".into()))?;
            let files = RetirementFiles::new(root, retirement_clock).map_err(RunError::Agent)?;
            let fence = files.fence().map_err(RunError::Agent)?;
            restore_retirement(fence.as_ref(), identity, conversations.as_deref())
                .await
                .map_err(RunError::Agent)?;
            Some(files)
        } else {
            None
        };
        let shutdown = shutdown_signal().map_err(RunError::Serve)?;
        let listen_addr = config.listen_addr();
        let listener = match leader.take_listener() {
            Some(listener) => listener,
            None => tokio::net::TcpListener::bind(&listen_addr)
                .await
                .map_err(|source| RunError::Bind {
                    addr: listen_addr.clone(),
                    source,
                })?,
        };
        let bound_address = listener.local_addr().map_err(|error| {
            tracing::error!(
                operation = "read bound listener address",
                error.kind = ?error.kind(),
                error.raw_os_code = ?error.raw_os_error(),
                error = %error,
                "gateway listener inspection failed",
            );
            RunError::Serve(error)
        })?;
        let product = super::team_connectors::compose(
            product,
            &leader,
            &config,
            bound_address,
            deployment_secrets.as_ref(),
            github_app.as_ref(),
        )
        .await?;
        #[cfg(unix)]
        if let (Some(mcp), Some(sandboxes)) = (&mcp, &sandboxes) {
            sandboxes.serve_mcp(mcp.relay.clone());
        }
        #[cfg(unix)]
        if let (Some(mcp), Some(service)) = (&mcp, product.conversation.service.clone()) {
            super::team_relay::fill(
                &mcp.team,
                (*service).clone(),
                mcp.servers.clone(),
                product.mcp.team.clone(),
            );
        }
        #[cfg(unix)]
        let socket = match config.gateway_socket() {
            Some(path) => Some(GatewaySocket::bind(path).map_err(RunError::Serve)?),
            None => None,
        };
        let (native_failure, native_failed) = tokio::sync::watch::channel(None);
        let mut native_failure = Some(native_failure);
        #[cfg(unix)]
        let native = match (native, &reserve) {
            (Some(prepared), Some(reserve)) => {
                if let Some(failure) = native_failure.take() {
                    reserve
                        .hold(super::linking_reserve::Held {
                            prepared,
                            clock: dependencies.clock.clone(),
                            product: product.clone(),
                            devices: devices.clone(),
                            failure,
                        })
                        .await;
                }
                None
            }
            (native, _) => native,
        };
        let native = match native {
            Some(prepared) => {
                let bound = super::native_pairing::bind(
                    prepared,
                    dependencies.clock.clone(),
                    product.clone(),
                )
                .await?;
                tracing::info!(
                    native_listen_addr = %bound.local_address(),
                    "native pairing listening"
                );
                devices.listening(bound.local_address());
                Some(
                    bound
                        .with_announcer(nessa_device_pairing::infrastructure::platform_announcer()),
                )
            }
            None => None,
        };
        let endpoint_identity = EndpointIdentity::new(
            desktop_identity
                .as_ref()
                .map(|identity| identity.instance().as_str().to_owned())
                .unwrap_or_else(|| Uuid::new_v4().to_string()),
            std::process::id(),
        )
        .map_err(|error| RunError::Runtime(error.into()))?;
        let served = product.browser.served.clone();
        let loopback_window =
            served == nessa_browser_sessions::served_origin::ServedOrigin::Loopback;
        if loopback_window {
            let endpoint =
                GatewayEndpoint::new(format!("ws://{bound_address}"), endpoint_identity.clone())
                    .map_err(|error| RunError::Runtime(error.into()))?;
            let managed = desktop_identity
                .as_ref()
                .map(|identity| {
                    ManagedRuntimeIdentity::new(
                        identity.fingerprint().as_str().to_owned(),
                        identity.generation().as_str().to_owned(),
                        identity.instance().as_str().to_owned(),
                        identity.process_id(),
                    )
                })
                .transpose()
                .map_err(|error| RunError::Runtime(error.into()))?;
            let (endpoint_root, endpoint_directory) =
                config.gateway_endpoint_storage().ok_or_else(|| {
                    RunError::Runtime("missing endpoint publication namespace".into())
                })?;
            let publication = FileEndpointPublication::new(endpoint_root, endpoint_directory);
            let advertisement = GatewayEndpointAdvertisement::new(endpoint.clone(), managed)
                .map_err(|error| RunError::Runtime(error.into()))?;
            nessa_telemetry::blocking(move || {
                PublishGatewayEndpoint::new(&publication).execute(&advertisement)
            })
            .await
            .map_err(|error| RunError::Serve(std::io::Error::other(error.to_string())))?
            .map_err(RunError::Serve)?;
        }
        let listen_path = config.namespace().map(crate::env::listen_record);
        let published_listen = if let Some(path) = &listen_path {
            let record = ListenRecord {
                gateway_id: product.gateway_id().as_str().to_owned(),
                build_version: crate::env::VERSION.to_owned(),
                #[cfg(unix)]
                socket: socket.as_ref().map(|socket| socket.path().to_path_buf()),
                #[cfg(not(unix))]
                socket: None,
                tcp: bound_address.to_string(),
                pid: std::process::id(),
                executable: std::env::current_exe().ok(),
                started_at: nessa_auth::application::ports::Clock::unix_milliseconds(
                    &super::local_auth::SystemClock,
                ),
            };
            let path = path.clone();
            let instance =
                nessa_telemetry::blocking(move || listen_record::publish_instance(&path, &record))
                    .await
                    .map_err(|error| RunError::Serve(std::io::Error::other(error.to_string())))?
                    .map_err(RunError::Serve)?;
            Some(instance)
        } else {
            None
        };

        let _github_relay = github_live.and_then(|live| {
            let sources = product
                .issues
                .as_ref()
                .and_then(|issues| issues.sources().cloned());
            let linked = product
                .issues
                .as_ref()
                .and_then(|issues| issues.linked().cloned());
            super::github_relay::start(&config, live, sources, linked)
        });
        let shutdown_product = product.clone();
        let (feeds, within) = (product.feeds.clone(), product.settings.handshake_timeout());
        let binary_ws_auth = super::live_docs_ws::BinaryWsAuth {
            verifier: product.verifier.clone(),
            access: product.access.clone(),
            clock: product.clock.clone(),
            policy: product.policy.clone(),
            grant_policy,
            gateway: product.gateway.clone(),
            audience: product.audience.clone(),
            browser_sessions: product.browser.sessions.clone(),
            revisions: Some(auth_revisions),
            library: Some(std::sync::Arc::new(
                nessa_gateway::product::WhoseLibrary::new(product.clone()),
            )),
        };
        let live = live_route(feeds, served.clone(), within);
        let mut router = http::router(product).merge(preview_routes(desk.previews).merge(live));
        if let Some(hub) = documents {
            let tickets = std::sync::Arc::new(super::live_docs_ws::BinaryDocTickets::new());
            router = router.merge(super::live_docs_ws::router(
                hub,
                tickets,
                Some(binary_ws_auth),
                served.clone(),
                within,
            ));
        }
        if let Some(sandboxes) = &sandboxes {
            router = router.merge(sandboxes.router(served.clone()));
        }
        let mut serves_window = false;
        if let Some(web) = options.web.clone().or_else(|| {
            bundle
                .map(|runtime| runtime.join("web"))
                .filter(|web| web.is_dir())
        }) {
            match crate::web_app::infrastructure::open_web_app(&web) {
                Ok(mut app) => {
                    if let Some(origin) = config
                        .hosted_identity()
                        .and_then(|hosted| reqwest::Url::parse(hosted.issuer()).ok())
                        .map(|issuer| issuer.origin().ascii_serialization())
                    {
                        app = app.reaching(origin);
                    }
                    if let Some(origin) = voice.as_ref().and_then(|voice| voice.origin.clone()) {
                        app = app.reaching(origin);
                    }
                    app = app.with_served(served.clone());
                    tracing::info!(bundle = %web.display(), "serving the desktop window to browsers");
                    router =
                        router.merge(crate::web_app::entrypoint::router(std::sync::Arc::new(app)));
                    serves_window = true;
                }
                Err(error) => {
                    tracing::error!(bundle = %web.display(), %error, "the desktop window will not be served to browsers");
                }
            }
        }
        let mut router = router
            .layer(axum::middleware::from_fn_with_state(
                served,
                crate::server::entrypoint::origin::pin_host,
            ))
            .layer(Extension(endpoint_identity));
        if let Some(identity) = &desktop_identity {
            router = router.layer(Extension(identity.clone()));
        }
        leader.serve_relayed(router.clone());

        tracing::info!(
            listen_addr = %bound_address,
            stage = config.stage.as_str(),
            "nessa server listening",
        );
        if should_announce_web_sign_in(serves_window, loopback_window, &config) {
            nessa_telemetry::blocking(|| {
                super::cli::announce_sign_in(&super::cli::Stderr, || super::cli::sign_in_link(None))
            });
        }

        for warm_up in warm_ups.iter() {
            warm_up.start();
        }
        let scheduler = leader.scheduler();
        #[cfg(unix)]
        let mcp_servers = mcp.map(|mcp| {
            scheduler.spawn(
                "mcp_relay_socket",
                Box::pin(relay_socket::listen(mcp.relay, mcp.listener)),
            );
            scheduler.spawn(
                "mcp_resource_ticket_sweep",
                Box::pin(
                    nessa_conversation_local::mcp_servers::infrastructure::ResourceTicketStore::sweep_periodically(
                        std::sync::Arc::downgrade(&mcp.resource_tickets),
                        super::mcp_servers::RESOURCE_TICKET_SWEEP,
                    ),
                ),
            );
            (mcp.servers, mcp.ticket_recorder, mcp.context_drop_recorder)
        });
        #[cfg(not(unix))]
        let _ = mcp;
        if let Some(sandboxes) = &sandboxes {
            sandboxes.run(&scheduler);
        }
        scheduler.spawn(
            "compute_sweep",
            Box::pin(async move { compute.run_sweep().await }),
        );
        if let Some(workflows) = workflows {
            let due = workflows.clone();
            scheduler.spawn(
                "workflow_schedules",
                Box::pin(async move { due.keep_time().await }),
            );
            scheduler.spawn(
                "workflow_runs",
                Box::pin(async move {
                    if let Err(problem) = workflows.go_on_with_all().await {
                        tracing::error!(?problem, "workflow runs could not be read to go on");
                    }
                }),
            );
        }
        if let Some(service) = conversations.clone() {
            scheduler.spawn("resume", Box::pin(async move {
                if let Err(error) = service.resume_background_tasks().await {
                    tracing::error!(?error, "saved background tasks could not be recovered");
                }
                if let Err(error) = service.resume_thread_reports().await {
                    tracing::error!(%error, "saved thread reports could not be read to resume them");
                }
                if let Err(error) = service.resume_project_notices().await {
                    tracing::error!(%error, "saved project notices could not be read to resume them");
                }
            }));
        }
        if let Some(service) = conversations.clone() {
            scheduler.spawn("finish_deletions", Box::pin(async move {
                match service.finish_deletions().await {
                    Ok(left) if left.unfinished.is_empty() && left.unreadable == 0 => {}
                    Ok(left) => tracing::warn!(
                        unfinished = left.unfinished.len(),
                        unreadable = left.unreadable,
                        "some deleted conversations are still not fully erased, or their tombstones could not be read"
                    ),
                    Err(error) => tracing::error!(
                        %error,
                        "deleted conversations could not be listed to finish their erasure"
                    ),
                }
            }));
        }
        if let Some(service) = conversations.clone() {
            let retries = service.clone();
            scheduler.spawn(
                "failure_retries",
                Box::pin(async move { retries.run_failure_retries().await }),
            );
            let continuations = service.clone();
            scheduler.spawn(
                "scheduled_messages",
                Box::pin(async move { continuations.run_scheduled_messages().await }),
            );
            let parking = service.clone();
            scheduler.spawn(
                "parking",
                Box::pin(async move { parking.run_parking().await }),
            );
            let picks = service.clone();
            scheduler.spawn(
                "auto_picks",
                Box::pin(async move { picks.run_auto_picks().await }),
            );
            let screening = service.clone();
            scheduler.spawn(
                "helper_screening_sweeper",
                Box::pin(async move { screening.run_screening_sweeper().await }),
            );
            let owed_turns = service.clone();
            scheduler.spawn(
                "helper_owed_turns",
                Box::pin(async move { owed_turns.run_owed_helper_turns().await }),
            );
            if let Some(voice) = voice {
                let pause = Arc::new(ServiceDecisions(service.as_ref().clone()));
                scheduler.spawn(
                    "voice_lease_sweeper",
                    Box::pin(async move { voice.calls.run_lease_sweeper(pause).await }),
                );
            }
            scheduler.spawn(
                "resume_unfinished",
                Box::pin(async move {
                    match service.resume_unfinished().await {
                        Ok(0) => {}
                        Ok(marked) => {
                            tracing::info!(marked, "resumed conversations with unfinished turns")
                        }
                        Err(error) => tracing::error!(
                            %error,
                            "conversations with unfinished turns could not be listed to resume them"
                        ),
                    }
                }),
            );
        }

        #[cfg(any(target_os = "macos", target_os = "linux"))]
        if bundle.is_some() {
            if let Some(service) = conversations.clone() {
                let mut requests = signal(SignalKind::user_defined1()).map_err(RunError::Serve)?;
                scheduler.spawn(
                    "sigusr1_stop_agents",
                    Box::pin(async move {
                        while requests.recv().await.is_some() {
                            if let Err(error) = service.stop_active_agents().await {
                                tracing::error!(%error, "could not stop active agents");
                            }
                        }
                    }),
                );
            }
        }
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        if let Some(identity) = desktop_identity {
            let files = retirement_files.expect("desktop files initialized before admission");
            let background = StartupWarmUps(warm_ups.clone());
            let conversation_data =
                ConversationDirectory::new(super::local_auth::conversation_root(
                    config
                        .auth_directory
                        .as_ref()
                        .and_then(|path| path.parent())
                        .ok_or_else(|| RunError::Agent("missing desktop namespace".into()))?,
                ));
            let service = conversations.clone();
            let mut requests = signal(SignalKind::user_defined2()).map_err(RunError::Serve)?;
            scheduler.spawn(
                "sigusr2_desktop_retire",
                Box::pin(async move {
                    while requests.recv().await.is_some() {
                        let request = match files.request() {
                            Ok(request) => request,
                            Err(error) => {
                                tracing::error!(%error, "invalid desktop retirement request");
                                continue;
                            }
                        };
                        let result = retire(
                            request,
                            identity.clone(),
                            service.as_deref(),
                            &conversation_data,
                            &background,
                            &files,
                        )
                        .await;
                        if let Err(error) = files.result(&result) {
                            tracing::error!(%error, "could not acknowledge desktop retirement");
                        }
                    }
                }),
            );
        }
        let mut native = native
            .zip(native_failure.take())
            .map(|(bound, failure)| super::native_pairing::start(bound, failure));
        let watched = native.is_some();
        #[cfg(unix)]
        let watched = watched || reserve.is_some();
        let native_watch = watched.then(|| native_failed.clone());
        let report: Arc<ReportSlot> = Arc::new(Mutex::new(None));
        let slot = report.clone();
        #[cfg(unix)]
        let asked = crate::core::self_restart::stop_or_restart(shutdown, restart.clone());
        #[cfg(not(unix))]
        let asked = shutdown;
        let stop = stop_signal(asked, native_watch);
        #[cfg(unix)]
        let stop = {
            let restart = restart.clone();
            async move {
                stop.await;
                restart.stop_unless_restarting();
            }
        };
        if let Some(delivery) = webhook_delivery {
            webhooks
                .as_ref()
                .ok_or_else(|| RunError::Agent("missing webhook owner".into()))?
                .start_delivery(delivery)
                .map_err(|error| {
                    RunError::Agent(format!("webhook delivery unavailable: {error:?}"))
                })?;
        }
        #[cfg(unix)]
        let unix_listener = socket
            .as_ref()
            .map(GatewaySocket::listener)
            .transpose()
            .map_err(RunError::Serve)?;
        #[cfg(not(unix))]
        let unix_listener = None;
        let leader_tasks = leader.tasks();
        let (served, cleanup) =
            serve_with_cleanup(listener, unix_listener, router, stop, async move {
                desk.hub.freeze();
                #[cfg(unix)]
                if let (None, Some(reserve)) = (&native, &reserve) {
                    native = reserve.close().await;
                }
                if let Some(native) = native.as_mut() {
                    native.signal_stop();
                }
                if let Some(updates) = agent_updates {
                    updates.stop().await;
                }
                cleanup_product(
                    &slot,
                    &shutdown_product,
                    webhooks.as_deref(),
                    async {
                        match record_reader {
                            Some(reader) => reader.shutdown().await,
                            None => Ok(()),
                        }
                    },
                    async {
                        match catalogue_reader {
                            Some(reader) => reader.shutdown().await,
                            None => Ok(()),
                        }
                    },
                    conversations.map(|service| {
                        let held_reads = shutdown_product.files.held_reads.clone();
                        let slot = &slot;
                        async move {
                            let drained = service.shutdown().await;
                            if let Some(reads) = held_reads {
                                let result = reads.shutdown().await;
                                update_report(slot, |report| report.observe_held_reads(result));
                            }
                            drained
                        }
                    }),
                    async {
                        #[cfg(unix)]
                        if let Some((servers, tickets, drops)) = mcp_servers {
                            let stopped = super::mcp_servers::stop(
                                shutdown_product.mcp.settings.as_deref(),
                                &servers,
                            )
                            .await;
                            super::mcp_servers::finish_recorders(
                                [tickets, drops].into_iter().flatten(),
                                super::mcp_servers::RECORDERS_FINISH,
                            )
                            .await;
                            return stopped;
                        }
                        Ok(())
                    },
                    async {
                        match native {
                            Some(native) => native.join().await,
                            None => Ok(()),
                        }
                    },
                    Duration::from_secs(30),
                )
                .await;
                let _ = leader_tasks.drain(Duration::from_millis(250)).await;
                if let Some(mut session) = headless_vault_session.take() {
                    if let Err(error) = session.close() {
                        tracing::warn!(?error, "headless vault session close failed");
                    }
                }
            })
            .await;
        if let (Some(path), Some(instance)) = (&listen_path, &published_listen) {
            if let Err(error) = listen_record::withdraw_instance(path, instance) {
                tracing::warn!(%error, "listen record could not be withdrawn");
            }
        }
        #[cfg(unix)]
        drop(socket);
        let native_failed = *native_failed.borrow();
        let ended = compose_run_result(served, native_failed, &report, cleanup);
        #[cfg(unix)]
        if ended.is_ok() && restart.restarts() {
            use crate::core::self_restart::RestartEnd;
            tracing::info!("nessa starting again to apply its saved configuration");
            restart.finish(RestartEnd::Exec);
            super::telemetry::flush_at_exit();
            let error = crate::core::self_restart::exec_again();
            restart.finish(RestartEnd::ExecFailed);
            return Err(RunError::Serve(std::io::Error::new(
                error.kind(),
                format!("nessa could not start itself again: {error}"),
            )));
        }
        #[cfg(unix)]
        restart.finish(crate::core::self_restart::RestartEnd::Cancelled);
        ended
    }
}

async fn desktop_identity(
    bundle: Option<&std::path::Path>,
    service: Service,
) -> Result<Option<crate::desktop_runtime::domain::RunningRuntime>, RunError> {
    let (Some(bundle), Service::Desktop) = (bundle, service) else {
        return Ok(None);
    };
    let configured = std::env::var("NESSA_RUNTIME_FINGERPRINT")
        .map_err(|_| RunError::Runtime("missing desktop runtime fingerprint".into()))?;
    let generation = Environment::service_generation_from_system()
        .ok_or_else(|| RunError::Runtime("missing desktop service generation".into()))?;
    let bundle = bundle.to_path_buf();
    nessa_telemetry::blocking(move || {
        super::desktop::runtime_identity(
            &bundle,
            configured,
            generation,
            Uuid::new_v4().to_string(),
            std::process::id(),
        )
    })
    .await
    .map_err(|error| RunError::Runtime(format!("desktop runtime check failed: {error}")))?
    .map(Some)
}

fn compose_run_result(
    served: std::io::Result<()>,
    native_failed: Option<std::io::ErrorKind>,
    report: &ReportSlot,
    cleanup: Result<(), JoinError>,
) -> Result<(), RunError> {
    let cleanup = cleanup.map_err(|error| {
        tracing::error!(%error, "gateway cleanup owner failed");
        RunError::Shutdown(None)
    });
    serve_outcome(served, native_failed, report)?;
    cleanup
}

#[cfg(unix)]
type UnixListener = tokio::net::UnixListener;
#[cfg(not(unix))]
type UnixListener = std::convert::Infallible;

async fn serve_with_cleanup(
    listener: impl Listener<Io = TcpStream, Addr = SocketAddr>,
    unix: Option<UnixListener>,
    router: Router,
    signal: impl Future<Output = ()> + Send + 'static,
    cleanup: impl Future<Output = ()> + Send + 'static,
) -> (Result<(), Error>, Result<(), JoinError>) {
    let (stop, stopped) = tokio::sync::watch::channel(false);
    let stop = Arc::new(stop);
    let cleanup = {
        let stop = Arc::clone(&stop);
        let mut stopped = stopped.clone();
        tokio::spawn(async move {
            tokio::select! {
                () = signal => {
                    let _ = stop.send(true);
                }
                _ = stopped.wait_for(|stopped| *stopped) => {}
            }
            cleanup.await;
        })
    };
    let until_stopped = |mut stopped: tokio::sync::watch::Receiver<bool>| async move {
        let _ = stopped.wait_for(|stopped| *stopped).await;
    };
    #[cfg(unix)]
    let unix = unix.map(|unix| {
        let stop = Arc::clone(&stop);
        let serving = axum::serve(unix, router.clone())
            .with_graceful_shutdown(until_stopped(stopped.clone()));
        tokio::spawn(async move {
            let result = serving.await;
            let _ = stop.send(true);
            result
        })
    });
    #[cfg(not(unix))]
    let unix: Option<tokio::task::JoinHandle<Result<(), Error>>> = unix.map(|never| match never {});
    let served = axum::serve(listener, router)
        .with_graceful_shutdown(until_stopped(stopped))
        .await;
    let _ = stop.send(true);
    let served = match unix {
        Some(unix) => match unix.await {
            Ok(unix_served) => served.and(unix_served),
            Err(error) => served.and(Err(Error::other(error.to_string()))),
        },
        None => served,
    };
    (served, cleanup.await)
}

#[cfg(unix)]
pub(super) fn private_directory(directory: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)?;
    let metadata = std::fs::symlink_metadata(directory)?;
    // SAFETY: geteuid has no preconditions and cannot fail.
    let user = unsafe { libc::geteuid() };
    if !metadata.is_dir() || metadata.uid() != user {
        return Err(Error::other(format!(
            "{} is not a directory this user owns",
            directory.display()
        )));
    }
    std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700))
}

#[cfg(unix)]
struct GatewaySocket {
    path: std::path::PathBuf,
    listener: std::sync::Mutex<Option<std::os::unix::net::UnixListener>>,
}

#[cfg(unix)]
impl GatewaySocket {
    fn bind(path: std::path::PathBuf) -> std::io::Result<Self> {
        use std::os::unix::fs::PermissionsExt;
        let directory = path
            .parent()
            .ok_or_else(|| Error::other("gateway socket has no directory"))?;
        private_directory(directory)?;
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        let listener = std::os::unix::net::UnixListener::bind(&path)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        listener.set_nonblocking(true)?;
        Ok(Self {
            path,
            listener: std::sync::Mutex::new(Some(listener)),
        })
    }

    fn path(&self) -> &std::path::Path {
        &self.path
    }

    fn listener(&self) -> std::io::Result<UnixListener> {
        let listener = self
            .listener
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .ok_or_else(|| Error::other("gateway socket already served"))?;
        UnixListener::from_std(listener)
    }
}

#[cfg(unix)]
impl Drop for GatewaySocket {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn serve_outcome(
    served: std::io::Result<()>,
    native_failed: Option<std::io::ErrorKind>,
    report: &ReportSlot,
) -> Result<(), RunError> {
    match (served, native_failed) {
        (Ok(()), None) => shutdown_result(report),
        (Err(serve), _) => Err(match take_shutdown(report) {
            ShutdownRead::Confirmed => RunError::Serve(serve),
            ShutdownRead::Unconfirmed(shutdown) => {
                RunError::ServeAndShutdown(Box::new(ServeAndShutdown::new(serve, shutdown)))
            }
        }),
        (Ok(()), Some(kind)) => {
            let _ = take_shutdown(report);
            Err(RunError::Native(NativeFailure::Listener(kind)))
        }
    }
}

async fn stop_signal(
    signal: impl Future<Output = ()>,
    native: Option<tokio::sync::watch::Receiver<Option<std::io::ErrorKind>>>,
) {
    let native_ended = async {
        match native {
            Some(mut native) => {
                let _ = native.changed().await;
            }
            None => std::future::pending().await,
        }
    };
    tokio::select! {
        biased;
        () = signal => {}
        () = native_ended => {}
    }
}

type ReportSlot = Mutex<Option<ShutdownReport>>;

#[derive(Clone, Copy)]
enum Service {
    Desktop,
    Headless,
}

enum ShutdownRead {
    Confirmed,
    Unconfirmed(Option<ShutdownFailure>),
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn cleanup_product(
    slot: &ReportSlot,
    product: &ProductRouteState,
    webhooks: Option<&WebhookRuntime>,
    record: impl Future<Output = Result<(), RecordReadError>>,
    catalogue: impl Future<Output = Result<(), CatalogueReadError>>,
    conversations: Option<impl Future<Output = Result<(), ConversationError>>>,
    servers: impl Future<Output = Result<(), Unfinished>>,
    native: impl Future<Output = Result<(), NativeShutdownFailure>>,
    deadline: Duration,
) {
    product.close_sockets();
    if let Some(auditor) = &product.reads.review_auditor {
        auditor.close();
    }
    product.close_mcp_server_admission();
    passive_cleanup(
        webhooks,
        slot,
        product.reads.review_auditor.as_deref(),
        record,
        catalogue,
        conversations,
        servers,
        native,
        deadline,
    )
    .await;
}

#[allow(clippy::too_many_arguments)]
async fn passive_cleanup(
    webhooks: Option<&WebhookRuntime>,
    slot: &ReportSlot,
    review_auditor: Option<&ReviewNoticeAuditor>,
    record: impl Future<Output = Result<(), RecordReadError>>,
    catalogue: impl Future<Output = Result<(), CatalogueReadError>>,
    conversations: Option<impl Future<Output = Result<(), ConversationError>>>,
    servers: impl Future<Output = Result<(), Unfinished>>,
    native: impl Future<Output = Result<(), NativeShutdownFailure>>,
    deadline: Duration,
) {
    *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(ShutdownReport::default());
    let webhook_drain = async {
        match webhooks {
            Some(runtime) => runtime.shutdown().await,
            None => Ok(()),
        }
    };
    let review_audit = async {
        match review_auditor {
            Some(auditor) => auditor.drain().await,
            None => Ok(()),
        }
    };
    tokio::pin!(record, catalogue, review_audit, webhook_drain);
    let timeout = clock::sleep(deadline);
    tokio::pin!(timeout);
    let mut deadline_passed = false;
    loop {
        let (record_pending, catalogue_pending, audit_pending, webhook_pending) =
            read_report(slot, |report| {
                (
                    !report.readers().record().is_known(),
                    !report.readers().catalogue().is_known(),
                    !report.review_audit().is_known(),
                    !report.webhooks().is_known(),
                )
            });
        let deadline_pending = !deadline_passed;
        if !record_pending && !catalogue_pending && !audit_pending && !webhook_pending {
            break;
        }
        tokio::select! {
            biased;
            result = &mut webhook_drain, if webhook_pending => update_report(slot, |report| report.observe_webhooks(result)),
            result = &mut record, if record_pending => update_report(slot, |report| report.observe_record(result)),
            result = &mut catalogue, if catalogue_pending => update_report(slot, |report| report.observe_catalogue(result)),
            result = &mut review_audit, if audit_pending => update_report(slot, |report| report.observe_review_audit(result)),
            _ = &mut timeout, if deadline_pending => {
                deadline_passed = true;
                update_report(slot, |report| {
                    report.observe_drain_deadline();
                    if audit_pending {
                        let failure = review_auditor.expect("pending audit has an owner").expire();
                        report.observe_review_audit(Err(failure));
                    }
                });
            }
        }
    }
    let conversations = match conversations {
        Some(conversations) => conversations.await,
        None => Ok(()),
    };
    update_report(slot, |report| report.observe_conversations(conversations));
    let servers = servers.await;
    update_report(slot, |report| report.observe_servers(servers));
    let native = native.await;
    update_report(slot, |report| {
        report.observe_native(native);
        if !report.confirmed() {
            tracing::error!(error = %report, "gateway shutdown did not confirm all cleanup");
        }
    });
}

fn read_report<T>(slot: &ReportSlot, read: impl FnOnce(&ShutdownReport) -> T) -> T {
    let report = slot.lock().unwrap_or_else(PoisonError::into_inner);
    read(report.as_ref().expect("published at cleanup start"))
}

fn update_report(slot: &ReportSlot, update: impl FnOnce(&mut ShutdownReport)) {
    let mut report = slot.lock().unwrap_or_else(PoisonError::into_inner);
    update(report.as_mut().expect("published at cleanup start"));
}

fn shutdown_result(report: &ReportSlot) -> Result<(), RunError> {
    match take_shutdown(report) {
        ShutdownRead::Confirmed => Ok(()),
        ShutdownRead::Unconfirmed(failure) => Err(RunError::Shutdown(failure)),
    }
}

fn take_shutdown(report: &ReportSlot) -> ShutdownRead {
    let mut slot = report.lock().unwrap_or_else(PoisonError::into_inner);
    if slot.as_ref().is_some_and(ShutdownReport::confirmed) {
        return ShutdownRead::Confirmed;
    }
    ShutdownRead::Unconfirmed(slot.take().and_then(|report| report.into_result().err()))
}

fn runtime_dependencies(config: &Environment) -> RuntimeDependencies {
    match config.uptime_backend {
        UptimeBackend::Monotonic => RuntimeDependencies::default(),
        UptimeBackend::Fixed(ms) => RuntimeDependencies::fixed_uptime(ms),
    }
}

#[cfg(unix)]
fn shutdown_signal() -> std::io::Result<impl Future<Output = ()> + Send + 'static> {
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    Ok(async move {
        tokio::select! { _ = interrupt.recv() => {}, _ = terminate.recv() => {} }
    })
}

#[cfg(not(unix))]
fn shutdown_signal() -> std::io::Result<impl Future<Output = ()> + Send + 'static> {
    Ok(async {
        let _ = tokio::signal::ctrl_c().await;
    })
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
struct StartupWarmUps(Arc<Vec<super::local_auth::StartupWarmUp>>);

#[cfg(any(target_os = "macos", target_os = "linux"))]
impl crate::desktop_runtime::application::BackgroundWork for StartupWarmUps {
    fn may_hold_resources(&self) -> bool {
        self.0
            .iter()
            .any(super::local_auth::StartupWarmUp::may_hold_resources)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/root.rs"]
mod tests;

fn check_server_options(options: &ServerOptions, config: &Environment) -> Result<(), RunError> {
    if options.provisioning == LocalProvisioning::Automatic && config.hosted_identity().is_some() {
        return Err(RunError::Authentication(
            "--provision-local cannot be used with a hosted identity provider".into(),
        ));
    }
    Ok(())
}

fn should_announce_web_sign_in(
    serves_window: bool,
    loopback_window: bool,
    config: &Environment,
) -> bool {
    serves_window && loopback_window && config.hosted_identity().is_none()
}

#[cfg(test)]
#[path = "../../tests/composition/reader_shutdown.rs"]
mod reader_shutdown_tests;

#[cfg(all(test, unix))]
#[path = "../../tests/composition/mcp_shutdown.rs"]
mod mcp_shutdown_tests;

#[cfg(test)]
#[path = "../../tests/composition/review_notice_shutdown.rs"]
mod review_notice_shutdown_tests;

async fn blocking(
    work: impl FnOnce() -> Result<(), RunError> + Send + 'static,
) -> Result<(), RunError> {
    nessa_telemetry::blocking(work)
        .await
        .map_err(|error| RunError::Runtime(error.to_string()))?
}
