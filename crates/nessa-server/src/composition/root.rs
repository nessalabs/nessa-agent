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
    /// Dispatch the single CLI contract; local provisioning never contacts a server.
    ///
    /// `launch` is what started this process, resolved once at the edge. Only a
    /// launch the desktop host registered may touch that registration's
    /// recovery record, so it travels with the command rather than being
    /// re-derived from the environment wherever it is needed.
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
                // Exits here rather than returning: the harness's stdin is read
                // on a blocking thread nothing can cancel, and the runtime
                // would wait for it on the way out — leaving a relay whose
                // server has ended alive for as long as the harness keeps its
                // stdin open. Its stdout was flushed when the relay ended.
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
        // A headless gateway given `--runtime` runs that runtime's agents
        // but is no desktop service: it has no registration to identify.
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

    /// The packaged app owns its private namespace and has no operator to run the
    /// offline commands, so it always provisions what is missing.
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
        // A managed launch supersedes whatever its own registration last wrote
        // down about giving up. Nothing else may: a `nessa server` someone runs
        // in the same data directory while diagnosing exactly this problem
        // would otherwise erase the record the desktop host is about to recover
        // the service by. One launchd service per label means no second process
        // can be holding this generation while this one starts.
        launch.forget_startup_failure();
        let config = Environment::from_system()?;
        check_server_options(&options, &config)?;
        // The namespace lock on one machine, or a shared deployment's lease:
        // this process leads from here on, at a new epoch (ADR 1705).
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
                Some(std::sync::Arc::new(super::GatewayDeferredOpen::new(
                    namespace, binding, policy,
                )))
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
        let composed =
            super::local_auth::product_state(&config, dependencies.clock.clone(), bundle, &leader)
                .await?;
        if let Some(opener) = deferred_open {
            if let Some(service) = &composed.routes.conversation.service {
                service.set_open_preparation(super::preparation_for(opener));
            }
        }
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
            webhooks,
            webhook_delivery,
            record_reader,
            catalogue_reader,
            warm_ups,
            mcp,
            native,
            #[cfg(unix)]
            restart,
            sandboxes,
            deployment_secrets,
            github_app,
            voice,
            github_live,
            workflows,
        } = composed;
        let conversations = product.conversation.service.clone();
        // Shared with the retirement below, which asks whether any of them may
        // still hold an agent process (ADR 221).
        let warm_ups = Arc::new(warm_ups);
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        let retirement_clock = product.clock.clone();
        let desktop_identity = if let (Some(bundle), Service::Desktop) = (bundle, service) {
            let configured = std::env::var("NESSA_RUNTIME_FINGERPRINT")
                .map_err(|_| RunError::Runtime("missing desktop runtime fingerprint".into()))?;
            let generation = Environment::service_generation_from_system()
                .ok_or_else(|| RunError::Runtime("missing desktop service generation".into()))?;
            Some(super::desktop::runtime_identity(
                bundle,
                configured,
                generation,
                Uuid::new_v4().to_string(),
                std::process::id(),
            )?)
        } else {
            None
        };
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
        // On Unix the stop subscriptions must exist before any listener
        // address is visible to a caller. The existing cleanup owner below
        // still waits for and handles the stop request.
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
        // After the browser bind and before anything is advertised: a native
        // bind failure drops the browser listener unserved (design row S10).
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
        if let Some(path) = &listen_path {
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
            nessa_telemetry::blocking(move || listen_record::publish(&path, &record))
                .await
                .map_err(|error| RunError::Serve(std::io::Error::other(error.to_string())))?
                .map_err(RunError::Serve)?;
        }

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
        let live = live_route(feeds, served.clone(), within);
        let mut router = http::router(product).merge(preview_routes(desk.previews).merge(live));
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

        // Only now: the runtime's first launch is slow because the operating
        // system scans it, and that wait belongs here, with the window already
        // up, rather than inside the user's first message.
        for warm_up in warm_ups.iter() {
            warm_up.start();
        }
        // Stand-ins reach their servers through the relay from here on; each
        // opens a session, and a server process, of its own.
        #[cfg(unix)]
        let mcp_servers = mcp.map(|mcp| {
            tokio::spawn(relay_socket::listen(mcp.relay, mcp.listener));
            // Ends by itself once the last holder of the store lets go of it.
            tokio::spawn(
                nessa_conversation_local::mcp_servers::infrastructure::ResourceTicketStore::sweep_periodically(
                    std::sync::Arc::downgrade(&mcp.resource_tickets),
                    super::mcp_servers::RESOURCE_TICKET_SWEEP,
                ),
            );
            (mcp.servers, mcp.ticket_recorder, mcp.context_drop_recorder)
        });
        #[cfg(not(unix))]
        let _ = mcp;
        // Deletions a tombstone says did not finish — interrupted by the last
        // run's exit, or stopped short — are finished now, in the background:
        // a deletion that cannot finish is reported, never a reason to hold up
        // startup. Asking an agent about its own record of a session does not
        // wait for the warm-up just above; it spends its own launch budget.
        // Thread reports the last run saved are looked at again: delivered
        // when their turn finished, reported interrupted when it did not.
        // Only the leader runs these, and each ends with its term.
        let scheduler = leader.scheduler();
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
                    // A tombstone that could not be read is a deletion that
                    // cannot even be seen, so it is counted here too.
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
        // Turns the last run left unfinished — cut off by a crash, or
        // suspended by its shutdown — are carried on now, in the background,
        // each conversation opened as its owner's and its agent told what was
        // cut off (#970). Turns a failure left owed are retried after their
        // backoff, by the retry loop, for as long as the gateway runs.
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
            // Idle agents nobody watches are stopped after
            // `limits.agentIdleSeconds`; their conversations stay open (#998).
            let parking = service.clone();
            scheduler.spawn(
                "parking",
                Box::pin(async move { parking.run_parking().await }),
            );
            // Asks nobody answered in time are answered with their
            // recommended choice, where the agent allowed it.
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
                tokio::spawn(async move {
                    while requests.recv().await.is_some() {
                        if let Err(error) = service.stop_active_agents().await {
                            tracing::error!(%error, "could not stop active agents");
                        }
                    }
                });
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
            tokio::spawn(async move {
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
            });
        }
        // An accept failure that ends the native listener, or its task ending
        // any other way, stops the whole gateway through the same path as a
        // process signal (design rows S14, S15).
        let (native_failure, native_failed) = tokio::sync::watch::channel(None);
        let mut native = native.map(|bound| super::native_pairing::start(bound, native_failure));
        let native_watch = native.as_ref().map(|_| native_failed.clone());
        // Admission stops independently of physical reader drain. The process
        // joins the cleanup owner and carries its retained report into its exit.
        // A panic before publication leaves the report unconfirmed.
        let report: Arc<ReportSlot> = Arc::new(Mutex::new(None));
        let slot = report.clone();
        #[cfg(unix)]
        let asked = crate::core::self_restart::stop_or_restart(shutdown, restart.clone());
        #[cfg(not(unix))]
        let asked = shutdown;
        let stop = stop_signal(asked, native_watch);
        // The native listener ending stops the run too: a restart not yet
        // asked for does not happen.
        #[cfg(unix)]
        let stop = {
            let restart = restart.clone();
            async move {
                stop.await;
                restart.stop_unless_restarting();
            }
        };
        // Construction and every fallible bind/signal preparation have ended.
        // Start immediately before entering the existing retained serve/cleanup
        // owner, with no intervening await or fallible startup operation.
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
        let (served, cleanup) =
            serve_with_cleanup(listener, unix_listener, router, stop, async move {
                // Terminals end with the gateway; that is not the person ending
                // their programs, so the ones kept to come back stay kept.
                desk.hub.freeze();
                // Native peers are woken before anything else is waited on;
                // their drain is joined last, into the same report (row S12).
                if let Some(native) = native.as_mut() {
                    native.signal_stop();
                }
                // Then admission closes before any physical cleanup is polled
                // (cleanup_product), and every outcome joins one report.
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
                            // A held file's ranges are read for surfaces, not for
                            // conversations, but end with them: fenced, and the
                            // read under way finished, before the store goes. A
                            // drain that failed joins the report beside them.
                            if let Some(reads) = held_reads {
                                let result = reads.shutdown().await;
                                update_report(slot, |report| report.observe_held_reads(result));
                            }
                            drained
                        }
                    }),
                    async {
                        // After agents, whose stand-ins end with their servers.
                        #[cfg(unix)]
                        if let Some((servers, tickets, drops)) = mcp_servers {
                            let stopped = super::mcp_servers::stop(
                                shutdown_product.mcp.settings.as_deref(),
                                &servers,
                            )
                            .await;
                            // Last: the conversations' ends released their
                            // tickets and dropped their apps' contexts, and each
                            // end and each drop is recorded before exit, both
                            // recorders together under one bound.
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
                if let Some(mut session) = headless_vault_session.take() {
                    if let Err(error) = session.close() {
                        tracing::warn!(?error, "headless vault session close failed");
                    }
                }
            })
            .await;
        if let Some(path) = &listen_path {
            if let Err(error) = listen_record::withdraw(path, std::process::id()) {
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
            // exec replaces the process: what telemetry holds goes first.
            super::telemetry::flush_at_exit();
            let error = crate::core::self_restart::exec_again();
            restart.finish(RestartEnd::ExecFailed);
            // A serve failure: non-zero, so launchd starts a managed gateway
            // again, and a standalone one says why it ended.
            return Err(RunError::Serve(std::io::Error::new(
                error.kind(),
                format!("nessa could not start itself again: {error}"),
            )));
        }
        // A restart still held did not happen: a stop won, or the drain failed.
        #[cfg(unix)]
        restart.finish(crate::core::self_restart::RestartEnd::Cancelled);
        ended
    }
}

/// The process result from browser serving, the native listener, the shutdown
/// report, and the cleanup task's join.
///
/// A join failure is [`RunError::Shutdown`]`(None)` only when [`serve_outcome`]
/// succeeded. An unconfirmed report is returned instead, so the join does not
/// replace it.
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

/// Signal Axum before waiting for cleanup; retain and join the cleanup task.
async fn serve_with_cleanup(
    listener: impl Listener<Io = TcpStream, Addr = SocketAddr>,
    unix: Option<UnixListener>,
    router: Router,
    signal: impl Future<Output = ()> + Send + 'static,
    cleanup: impl Future<Output = ()> + Send + 'static,
) -> (Result<(), Error>, Result<(), JoinError>) {
    let (stop, stopped) = tokio::sync::watch::channel(false);
    let cleanup = tokio::spawn(async move {
        signal.await;
        let _ = stop.send(true);
        cleanup.await;
    });
    let until_stopped = |mut stopped: tokio::sync::watch::Receiver<bool>| async move {
        let _ = stopped.wait_for(|stopped| *stopped).await;
    };
    #[cfg(unix)]
    let unix = unix.map(|unix| {
        let serving = axum::serve(unix, router.clone())
            .with_graceful_shutdown(until_stopped(stopped.clone()));
        tokio::spawn(async move { serving.await })
    });
    #[cfg(not(unix))]
    let unix: Option<tokio::task::JoinHandle<Result<(), Error>>> = unix.map(|never| match never {});
    let served = axum::serve(listener, router)
        .with_graceful_shutdown(until_stopped(stopped))
        .await;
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

/// This process's result, from serving, from the native listener, and from
/// what shutdown reported.
///
/// The report is read before either failure is propagated. A browser serve
/// error keeps an unconfirmed shutdown beside it as
/// [`RunError::ServeAndShutdown`]; a confirmed shutdown leaves only the
/// browser error, because there is no shutdown failure to keep. Axum 0.8's
/// graceful-shutdown future always ends in `Ok(())`, so `served` is vestigial
/// today; it is taken and propagated rather than ignored in case a later axum
/// gives the serve loop an error path again. A native listener failure is what
/// stopped the gateway when browser serving itself succeeded (design row S14),
/// so it is the result ahead of the report. An unconfirmed report is taken, so
/// a later read is [`RunError::Shutdown`]`(None)` and cannot claim success.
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
            // Read the report even though the listener failure is the result,
            // so a later read cannot treat an unconfirmed shutdown as success.
            let _ = take_shutdown(report);
            Err(RunError::Native(NativeFailure::Listener(kind)))
        }
    }
}

/// Resolves on a process signal, or when the native listener's channel changes:
/// a published failure (row S14), or its closing because the listener task
/// ended without being asked to, as on a panic (row S15). With native pairing
/// off there is no channel, and only the process signal stops the gateway.
async fn stop_signal(
    signal: impl Future<Output = ()>,
    native: Option<tokio::sync::watch::Receiver<Option<std::io::ErrorKind>>>,
) {
    let native_ended = async {
        match native {
            // Either outcome means the listener is no longer serving.
            Some(mut native) => {
                let _ = native.changed().await;
            }
            None => std::future::pending().await,
        }
    };
    // The signal first: when it and the native listener end together, the
    // signal's own handling (a restart's drain keeps listening) still runs.
    tokio::select! {
        biased;
        () = signal => {}
        () = native_ended => {}
    }
}

/// What the joined cleanup owner has published: `None` until it starts, then
/// one report it updates as each owner returns.
type ReportSlot = Mutex<Option<ShutdownReport>>;

/// What [`take_shutdown`] found. A confirmed report stays in the slot.
/// Whether a gateway runs as the desktop app's registered service, which
/// carries the identity its launcher gave it, or headless on its own.
#[derive(Clone, Copy)]
enum Service {
    Desktop,
    Headless,
}

enum ShutdownRead {
    Confirmed,
    /// Not confirmed. The report was taken; `None` means it was never published.
    Unconfirmed(Option<ShutdownFailure>),
}

/// Normal host consumer: close the product sockets and review-audit and MCP
/// server admission before polling physical cleanup.
// Each argument is one independently owned cleanup stage (two readers,
// conversations, MCP, native) or the shared deadline; the report orders them,
// so they stay separate parameters.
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
    // A stored MCP server change or inspection admitted from here on would
    // outlive the drain before the servers stop; and the inspections under
    // way are stopped now, not after the conversations drain
    // (`x_early_admission_closes_and_inspections_are_cut_while_conversations_drain`).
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

/// Own reader drain, conversation/MCP cleanup, and their report together.
/// The report is published before the first await, and each result is
/// recorded in it synchronously before the next await, so an owner that ends
/// early leaves every known outcome behind and the rest `Unknown`.
// Each argument is one independently owned cleanup stage (two readers,
// conversations, MCP, native) or the shared deadline; the report orders them,
// so they stay separate parameters.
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
    // One deadline covers every drain: it stays armed while any is pending and
    // fires once, recording evidence only against the drains still pending.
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
        // Ready completions win over a simultaneous deadline, including zero.
        // Each observed result is published synchronously before another await.
        tokio::select! {
            biased;
            // Poll first: retained command admission seals before reader drains.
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
    // Absent conversations are successful no-work evidence.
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

/// Reads the report this cleanup owner published at its start.
fn read_report<T>(slot: &ReportSlot, read: impl FnOnce(&ShutdownReport) -> T) -> T {
    let report = slot.lock().unwrap_or_else(PoisonError::into_inner);
    read(report.as_ref().expect("published at cleanup start"))
}

/// Records one result in the report this cleanup owner published at its start.
fn update_report(slot: &ReportSlot, update: impl FnOnce(&mut ShutdownReport)) {
    let mut report = slot.lock().unwrap_or_else(PoisonError::into_inner);
    update(report.as_mut().expect("published at cleanup start"));
}

/// Turn what graceful shutdown reported into this process's result.
///
/// Serving finishing is not the same fact as conversations confirming their
/// cleanup and audit delivery. See [`take_shutdown`] for how the slot is read.
fn shutdown_result(report: &ReportSlot) -> Result<(), RunError> {
    match take_shutdown(report) {
        ShutdownRead::Confirmed => Ok(()),
        ShutdownRead::Unconfirmed(failure) => Err(RunError::Shutdown(failure)),
    }
}

/// Read the shutdown report once.
///
/// A poisoned slot is read through rather than discarded: the value is still
/// whatever was last written, and throwing away a recorded failure to report
/// "never reported" would be a worse answer than the one it replaced.
///
/// Taking an unconfirmed report leaves `None` behind. Only one read happens
/// today, but a second one must not be able to call a run confirmed on the
/// strength of having already reported that it was not — nor invent a failure
/// for one that was confirmed, which is why a confirmed report is left alone.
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

/// The startup warm-ups, as the work outside conversations a refused
/// retirement must account for (ADR 221).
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
mod tests {
    use super::*;
    use crate::core::{Outcome, ShutdownFailure, ShutdownStage};
    use crate::env::{MockEnv, Stage, STAGE};
    use nessa_auth::application::pairing::PairingWorkerFault;
    use std::future::Ready;
    use std::io::Result as IoResult;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::task::Poll;
    use tokio::net::TcpListener;
    use tokio::sync::oneshot::Sender;
    use tokio::sync::{oneshot, Notify};

    /// The unconfirmed report a process result carries.
    pub(super) fn failure(result: Result<(), RunError>) -> ShutdownFailure {
        match result {
            Err(RunError::Shutdown(Some(failure))) => failure,
            other => panic!("expected an unconfirmed shutdown report: {other:?}"),
        }
    }

    /// The conversation failure of a complete report in which every other
    /// owner confirmed.
    fn only_conversations_failed(result: Result<(), RunError>) -> ConversationError {
        let failure = failure(result);
        let report = failure.report();
        assert_eq!(report.stage(), ShutdownStage::Complete);
        assert!(report.readers().confirmed());
        assert!(report.webhooks().is_ok());
        assert!(report.servers().is_ok() && report.native().is_ok());
        report
            .conversations()
            .failed()
            .cloned()
            .expect("conversation cleanup failed")
    }

    /// A complete report: every owner returned success, conversations this.
    fn report_with(conversations: Result<(), ConversationError>) -> ShutdownReport {
        let mut report = ShutdownReport::default();
        report.observe_record(Ok(()));
        report.observe_catalogue(Ok(()));
        report.observe_webhooks(Ok(()));
        report.observe_review_audit(Ok(()));
        report.observe_conversations(conversations);
        report.observe_servers(Ok(()));
        report.observe_native(Ok(()));
        report
    }

    /// A slot holding a confirmed report.
    fn confirmed_slot() -> ReportSlot {
        Mutex::new(Some(report_with(Ok(()))))
    }

    async fn mcp_cleanup_stage(conversation_failure: bool) {
        let report = Arc::new(Mutex::new(None));
        let entered = Arc::new(Notify::new());
        let (release, gate) = oneshot::channel();
        let task_report = report.clone();
        let task_entered = entered.clone();
        let task = tokio::spawn(async move {
            let conversations = if conversation_failure {
                Some(std::future::ready(Err(ConversationError::Audit)))
            } else {
                None::<Ready<Result<(), ConversationError>>>
            };
            passive_cleanup(
                None,
                &task_report,
                None,
                async { Ok(()) },
                async { Ok(()) },
                conversations,
                async {
                    task_entered.notify_one();
                    gate.await.unwrap();
                    Ok(())
                },
                std::future::ready(Ok(())),
                Duration::from_secs(30),
            )
            .await;
        });
        let entered = tokio::time::timeout(Duration::from_secs(1), entered.notified())
            .await
            .is_ok();
        let pending = report.lock().unwrap().as_ref().is_some_and(|report| {
            report.stage() == ShutdownStage::Servers
                && report.readers().confirmed()
                && if conversation_failure {
                    matches!(
                        report.conversations(),
                        Outcome::Failed(ConversationError::Audit)
                    )
                } else {
                    report.conversations().is_ok()
                }
        });
        let unfinished = !task.is_finished();
        let released = release.send(()).is_ok();
        task.await.unwrap();
        assert!(
            entered,
            "MCP stop must run even without conversations or after conversation failure"
        );
        assert!(
            released,
            "MCP stage must remain held until explicitly released"
        );
        assert!(
            pending,
            "MCP stage publishes and retains the known conversation outcome"
        );
        assert!(unfinished, "MCP drain remains joined");
        if conversation_failure {
            assert!(matches!(
                only_conversations_failed(shutdown_result(&report)),
                ConversationError::Audit
            ));
        } else {
            assert!(shutdown_result(&report).is_ok());
        }
    }

    #[tokio::test]
    async fn mcp_drain_is_joined_without_conversations() {
        mcp_cleanup_stage(false).await;
    }

    #[tokio::test]
    async fn conversation_failure_waits_for_mcp_drain_before_publication() {
        mcp_cleanup_stage(true).await;
    }

    fn assert_unreported_servers(
        report: &ReportSlot,
        reader_failure: bool,
        conversation_failure: bool,
    ) {
        let failure = failure(shutdown_result(report));
        let report = failure.report();
        assert_eq!(report.stage(), ShutdownStage::Servers);
        assert!(!report.servers().is_known());
        assert!(!report.native().is_known());
        assert_eq!(
            report.readers().record(),
            &if reader_failure {
                Outcome::Failed(RecordReadError::WorkerPanicked)
            } else {
                Outcome::Ok
            }
        );
        assert_eq!(report.readers().catalogue(), &Outcome::Ok);
        assert!(!report.readers().deadline_exceeded());
        if conversation_failure {
            assert!(matches!(
                report.conversations(),
                Outcome::Failed(ConversationError::Audit)
            ));
        } else {
            assert!(report.conversations().is_ok());
        }
    }

    #[tokio::test]
    async fn mcp_drain_panic_retains_known_cleanup_outcomes() {
        for reader_failure in [false, true] {
            for conversation_failure in [true, false] {
                let report = Arc::new(Mutex::new(None));
                let task_report = report.clone();
                let task = tokio::spawn(async move {
                    passive_cleanup(
                        None,
                        &task_report,
                        None,
                        async {
                            if reader_failure {
                                Err(RecordReadError::WorkerPanicked)
                            } else {
                                Ok(())
                            }
                        },
                        async { Ok(()) },
                        Some(async {
                            if conversation_failure {
                                Err(ConversationError::Audit)
                            } else {
                                Ok(())
                            }
                        }),
                        async { panic!("MCP drain fault") },
                        std::future::ready(Ok(())),
                        Duration::from_secs(30),
                    )
                    .await;
                });
                assert!(task.await.unwrap_err().is_panic());
                assert_unreported_servers(&report, reader_failure, conversation_failure);
            }
        }
    }

    #[tokio::test]
    async fn cancelled_mcp_drain_retains_known_cleanup_outcomes() {
        for reader_failure in [false, true] {
            for conversation_failure in [true, false] {
                let report = Mutex::new(None);
                {
                    let stop = passive_cleanup(
                        None,
                        &report,
                        None,
                        async {
                            if reader_failure {
                                Err(RecordReadError::WorkerPanicked)
                            } else {
                                Ok(())
                            }
                        },
                        async { Ok(()) },
                        Some(async {
                            if conversation_failure {
                                Err(ConversationError::Audit)
                            } else {
                                Ok(())
                            }
                        }),
                        std::future::pending(),
                        std::future::ready(Ok(())),
                        Duration::from_secs(30),
                    );
                    tokio::pin!(stop);
                    assert!(
                        std::future::poll_fn(|cx| Poll::Ready(stop.as_mut().poll(cx).is_pending()))
                            .await
                    );
                }
                assert_unreported_servers(&report, reader_failure, conversation_failure);
            }
        }
    }

    #[tokio::test]
    async fn shutdown_stops_connection_admission_before_a_blocked_reader_drains() {
        struct ObservedListener {
            inner: Option<TcpListener>,
            closed: Option<Sender<()>>,
        }
        impl Listener for ObservedListener {
            type Io = TcpStream;
            type Addr = SocketAddr;
            async fn accept(&mut self) -> (Self::Io, Self::Addr) {
                Listener::accept(self.inner.as_mut().unwrap()).await
            }
            fn local_addr(&self) -> IoResult<Self::Addr> {
                self.inner.as_ref().unwrap().local_addr()
            }
        }
        impl Drop for ObservedListener {
            fn drop(&mut self) {
                drop(self.inner.take());
                let _ = self.closed.take().unwrap().send(());
            }
        }
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (closed, stop) = oneshot::channel();
        let listener = ObservedListener {
            inner: Some(listener),
            closed: Some(closed),
        };
        let router = Router::new().route("/health", axum::routing::get(|| async { "ready" }));
        let report = Arc::new(confirmed_slot());
        let slot = report.clone();
        let (signal, shutdown) = oneshot::channel();
        let (release, reader) = oneshot::channel();
        let entered = Arc::new(Notify::new());
        let started = entered.clone();
        let conversations = Arc::new(AtomicBool::new(false));
        let cleaned = conversations.clone();
        let task = tokio::spawn(serve_with_cleanup(
            listener,
            None,
            router,
            async move {
                shutdown.await.unwrap();
            },
            async move {
                passive_cleanup(
                    None,
                    &slot,
                    None,
                    async {
                        started.notify_one();
                        reader.await.unwrap();
                        Ok(())
                    },
                    async { Ok(()) },
                    Some(async {
                        cleaned.store(true, Ordering::SeqCst);
                        Ok(())
                    }),
                    async { Ok(()) },
                    std::future::ready(Ok(())),
                    Duration::from_secs(30),
                )
                .await;
            },
        ));
        // Prove the same listener admits before the shutdown signal.
        drop(TcpStream::connect(address).await.unwrap());
        signal.send(()).unwrap();
        tokio::time::timeout(Duration::from_secs(2), entered.notified())
            .await
            .unwrap();
        let admission_stopped = tokio::time::timeout(Duration::from_secs(2), stop)
            .await
            .is_ok();
        let prematurely_finished = task.is_finished();
        let conversations_started = conversations.load(Ordering::SeqCst);
        release.send(()).unwrap();
        let (served, cleanup) = tokio::time::timeout(Duration::from_secs(2), task)
            .await
            .unwrap()
            .unwrap();
        served.unwrap();
        cleanup.unwrap();
        assert!(
            admission_stopped,
            "listener remained open while reader cleanup was blocked"
        );
        assert!(!prematurely_finished);
        assert!(!conversations_started);
        assert!(conversations.load(Ordering::SeqCst));
        assert!(shutdown_result(&report).is_ok());
    }

    #[tokio::test]
    async fn cleanup_owner_panic_is_returned_to_process_composition() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let report = Arc::new(Mutex::new(None));
        let slot = report.clone();
        let (served, cleanup) = tokio::time::timeout(
            Duration::from_secs(2),
            serve_with_cleanup(listener, None, Router::new(), async {}, async move {
                passive_cleanup(
                    None,
                    &slot,
                    None,
                    async { Ok(()) },
                    async { Ok(()) },
                    Some(async { Ok(()) }),
                    async { Ok(()) },
                    std::future::ready(Ok(())),
                    Duration::from_secs(30),
                )
                .await;
                panic!("unexpected cleanup fault after publication");
            }),
        )
        .await
        .unwrap();
        served.unwrap();
        assert!(shutdown_result(&report).is_ok());
        let cleanup = cleanup.expect_err("the cleanup task panicked");
        assert!(cleanup.is_panic());
        // The report had confirmed, so the join is the process result, and
        // the confirmed report stays in the slot.
        let error = compose_run_result(Ok(()), None, &report, Err(cleanup)).unwrap_err();
        assert!(matches!(error, RunError::Shutdown(None)));
        assert!(shutdown_result(&report).is_ok());

        // An unconfirmed report is the process result. The join does not
        // replace it with "never reported".
        let unconfirmed = Mutex::new(Some(report_with(Err(ConversationError::Audit))));
        let join = tokio::spawn(async { panic!("cleanup fault") })
            .await
            .expect_err("panic");
        assert!(matches!(
            only_conversations_failed(compose_run_result(Ok(()), None, &unconfirmed, Err(join))),
            ConversationError::Audit
        ));

        // A browser serve error keeps the published failure. The join does not
        // replace either fact.
        let both = Mutex::new(Some(report_with(Err(ConversationError::Audit))));
        let join = tokio::spawn(async { panic!("cleanup fault") })
            .await
            .expect_err("panic");
        let error = compose_run_result(
            Err(std::io::Error::other("listener died")),
            None,
            &both,
            Err(join),
        )
        .unwrap_err();
        let RunError::ServeAndShutdown(failure) = &error else {
            panic!("expected the browser error beside the published failure: {error:?}");
        };
        assert_eq!(failure.serve().to_string(), "listener died");
        let Some(shutdown) = failure.shutdown() else {
            panic!("the published failure must stay beside the browser error");
        };
        assert!(matches!(
            shutdown.report().conversations().failed(),
            Some(ConversationError::Audit)
        ));

        // A native listener failure is the result when browser serving
        // succeeded, for a confirmed report and for one that is not. The join
        // is discarded either way.
        for (report, confirmed) in [
            (confirmed_slot(), true),
            (
                Mutex::new(Some(report_with(Err(ConversationError::Audit)))),
                false,
            ),
        ] {
            let join = tokio::spawn(async { panic!("cleanup fault") })
                .await
                .expect_err("panic");
            let error = compose_run_result(
                Ok(()),
                Some(std::io::ErrorKind::InvalidInput),
                &report,
                Err(join),
            )
            .unwrap_err();
            assert!(matches!(
                error,
                RunError::Native(NativeFailure::Listener(std::io::ErrorKind::InvalidInput))
            ));
            if confirmed {
                assert!(shutdown_result(&report).is_ok());
            } else {
                assert!(matches!(
                    shutdown_result(&report),
                    Err(RunError::Shutdown(None))
                ));
            }
        }
    }

    #[tokio::test]
    async fn shutdown_owner_outcomes_preserve_each_independent_failure() {
        for record_fails in [false, true] {
            for catalogue_fails in [false, true] {
                for conversation_fails in [false, true] {
                    let report = confirmed_slot();
                    let record = if record_fails {
                        Err(RecordReadError::WorkerPanicked)
                    } else {
                        Ok(())
                    };
                    let catalogue = if catalogue_fails {
                        Err(CatalogueReadError::WorkerPanicked)
                    } else {
                        Ok(())
                    };
                    let cleaned = AtomicBool::new(false);
                    passive_cleanup(
                        None,
                        &report,
                        None,
                        std::future::ready(record),
                        std::future::ready(catalogue.clone()),
                        Some(async {
                            cleaned.store(true, Ordering::SeqCst);
                            if conversation_fails {
                                Err(ConversationError::Audit)
                            } else {
                                Ok(())
                            }
                        }),
                        async { Ok(()) },
                        std::future::ready(Ok(())),
                        Duration::from_secs(30),
                    )
                    .await;
                    assert!(cleaned.load(Ordering::SeqCst));
                    let outcome = shutdown_result(&report);
                    if !record_fails && !catalogue_fails && !conversation_fails {
                        assert!(outcome.is_ok());
                        continue;
                    }
                    let failure = failure(outcome);
                    let report = failure.report();
                    assert_eq!(report.stage(), ShutdownStage::Complete);
                    assert_eq!(
                        report.readers().record(),
                        &record.map_or_else(Outcome::Failed, |()| Outcome::Ok)
                    );
                    assert_eq!(
                        report.readers().catalogue(),
                        &catalogue.map_or_else(Outcome::Failed, |()| Outcome::Ok)
                    );
                    assert!(!report.readers().deadline_exceeded());
                    assert_eq!(
                        matches!(
                            report.conversations(),
                            Outcome::Failed(ConversationError::Audit)
                        ),
                        conversation_fails
                    );
                    assert_eq!(report.conversations().is_ok(), !conversation_fails);
                    assert!(report.servers().is_ok() && report.native().is_ok());
                }
            }
        }
    }

    #[tokio::test(start_paused = true)]
    async fn gated_second_reader_retains_first_fault_deadline_and_eventual_both_causes() {
        let (release, waiting) = oneshot::channel();
        let report = Arc::new(confirmed_slot());
        let output = report.clone();
        let cleaned = Arc::new(AtomicBool::new(false));
        let cleanup = cleaned.clone();
        let task = tokio::spawn(async move {
            passive_cleanup(
                None,
                &output,
                None,
                std::future::ready(Err(RecordReadError::WorkerPanicked)),
                async {
                    waiting.await.unwrap();
                    Err(CatalogueReadError::WorkerPanicked)
                },
                Some(async {
                    cleanup.store(true, Ordering::SeqCst);
                    Err(ConversationError::Audit)
                }),
                async { Ok(()) },
                std::future::ready(Ok(())),
                Duration::from_secs(30),
            )
            .await
        });
        tokio::task::yield_now().await;
        tokio::time::advance(Duration::from_secs(31)).await;
        tokio::task::yield_now().await;
        assert!(!cleaned.load(Ordering::SeqCst));
        assert!(!task.is_finished());
        release.send(()).unwrap();
        task.await.unwrap();
        let failure = failure(shutdown_result(&report));
        let report = failure.report();
        assert_eq!(report.stage(), ShutdownStage::Complete);
        assert!(matches!(
            report.conversations(),
            Outcome::Failed(ConversationError::Audit)
        ));
        assert_eq!(
            report.readers().record(),
            &Outcome::Failed(RecordReadError::WorkerPanicked)
        );
        assert_eq!(
            report.readers().catalogue(),
            &Outcome::Failed(CatalogueReadError::WorkerPanicked)
        );
        assert!(report.readers().deadline_exceeded());
    }

    #[tokio::test(start_paused = true)]
    async fn cancelled_second_reader_preserves_known_fault_or_success_before_and_after_deadline() {
        for result in [Ok(()), Err(RecordReadError::WorkerPanicked)] {
            for after_deadline in [false, true] {
                let report = confirmed_slot();
                let cleaned = AtomicBool::new(false);
                {
                    let stop = passive_cleanup(
                        None,
                        &report,
                        None,
                        std::future::ready(result),
                        std::future::pending(),
                        Some(async {
                            cleaned.store(true, Ordering::SeqCst);
                            Ok(())
                        }),
                        async { Ok(()) },
                        std::future::ready(Ok(())),
                        Duration::from_secs(30),
                    );
                    tokio::pin!(stop);
                    assert!(
                        std::future::poll_fn(|cx| Poll::Ready(stop.as_mut().poll(cx).is_pending()))
                            .await
                    );
                    if after_deadline {
                        tokio::time::advance(Duration::from_secs(31)).await;
                        assert!(
                            std::future::poll_fn(|cx| Poll::Ready(
                                stop.as_mut().poll(cx).is_pending()
                            ))
                            .await
                        );
                    }
                }
                let failure = failure(shutdown_result(&report));
                let report = failure.report();
                assert_eq!(report.stage(), ShutdownStage::Drains);
                assert_eq!(
                    report.readers().record(),
                    &result.map_or_else(Outcome::Failed, |()| Outcome::Ok)
                );
                assert_eq!(report.readers().catalogue(), &Outcome::Unknown);
                assert_eq!(report.readers().deadline_exceeded(), after_deadline);
                assert!(!report.conversations().is_known());
                assert!(!cleaned.load(Ordering::SeqCst));
            }
        }
    }

    #[tokio::test(start_paused = true)]
    async fn cancelled_before_either_reader_outcome_retains_unknown_drain_and_deadline() {
        for after_deadline in [false, true] {
            let report = confirmed_slot();
            {
                let stop = passive_cleanup(
                    None,
                    &report,
                    None,
                    std::future::pending(),
                    std::future::pending(),
                    Some(std::future::ready(Ok(()))),
                    async { Ok(()) },
                    std::future::ready(Ok(())),
                    Duration::from_secs(30),
                );
                tokio::pin!(stop);
                assert!(
                    std::future::poll_fn(|cx| Poll::Ready(stop.as_mut().poll(cx).is_pending()))
                        .await
                );
                if after_deadline {
                    tokio::time::advance(Duration::from_secs(31)).await;
                    assert!(
                        std::future::poll_fn(|cx| Poll::Ready(stop.as_mut().poll(cx).is_pending()))
                            .await
                    );
                }
            }
            let failure = failure(shutdown_result(&report));
            let report = failure.report();
            assert_eq!(report.stage(), ShutdownStage::Drains);
            assert_eq!(report.readers().record(), &Outcome::Unknown);
            assert_eq!(report.readers().catalogue(), &Outcome::Unknown);
            assert_eq!(report.readers().deadline_exceeded(), after_deadline);
            assert!(!report.conversations().is_known());
            assert!(!report.servers().is_known());
            assert!(!report.native().is_known());
        }
    }

    #[tokio::test]
    async fn cancelled_conversation_cleanup_retains_complete_reader_evidence() {
        for result in [Ok(()), Err(RecordReadError::WorkerPanicked)] {
            let report = confirmed_slot();
            {
                let stop = passive_cleanup(
                    None,
                    &report,
                    None,
                    std::future::ready(result),
                    std::future::ready(Ok(())),
                    Some(std::future::pending()),
                    async { Ok(()) },
                    std::future::ready(Ok(())),
                    Duration::from_secs(30),
                );
                tokio::pin!(stop);
                assert!(
                    std::future::poll_fn(|cx| Poll::Ready(stop.as_mut().poll(cx).is_pending()))
                        .await
                );
            }
            let failure = failure(shutdown_result(&report));
            let report = failure.report();
            assert_eq!(report.stage(), ShutdownStage::Conversations);
            assert_eq!(
                report.readers().record(),
                &result.map_or_else(Outcome::Failed, |()| Outcome::Ok)
            );
            assert_eq!(report.readers().catalogue(), &Outcome::Ok);
            assert!(!report.readers().deadline_exceeded());
            assert!(!report.conversations().is_known());
        }
    }

    #[tokio::test(start_paused = true)]
    async fn reader_deadline_retains_eventual_successful_drain() {
        let report = confirmed_slot();
        passive_cleanup(
            None,
            &report,
            None,
            async {
                tokio::time::sleep(Duration::from_secs(31)).await;
                Ok(())
            },
            std::future::ready(Ok(())),
            Some(std::future::ready(Ok(()))),
            async { Ok(()) },
            std::future::ready(Ok(())),
            Duration::from_secs(30),
        )
        .await;
        let failure = failure(shutdown_result(&report));
        let report = failure.report();
        assert_eq!(report.stage(), ShutdownStage::Complete);
        assert!(report.readers().deadline_exceeded());
        assert_eq!(report.readers().record(), &Outcome::Ok);
        assert_eq!(report.readers().catalogue(), &Outcome::Ok);
        assert!(report.conversations().is_ok());
    }

    #[tokio::test(start_paused = true)]
    async fn cancelled_conversation_after_deadline_retains_both_reader_results() {
        let report = confirmed_slot();
        let (release, waiting) = oneshot::channel();
        {
            let stop = passive_cleanup(
                None,
                &report,
                None,
                std::future::ready(Ok(())),
                async {
                    waiting.await.unwrap();
                    Err(CatalogueReadError::OperationAndWorkerPanicked(Box::new(
                        CatalogueReadError::IdentityChanged,
                    )))
                },
                Some(std::future::pending()),
                async { Ok(()) },
                std::future::ready(Ok(())),
                Duration::from_secs(30),
            );
            tokio::pin!(stop);
            assert!(
                std::future::poll_fn(|cx| Poll::Ready(stop.as_mut().poll(cx).is_pending())).await
            );
            tokio::time::advance(Duration::from_secs(31)).await;
            assert!(
                std::future::poll_fn(|cx| Poll::Ready(stop.as_mut().poll(cx).is_pending())).await
            );
            release.send(()).unwrap();
            assert!(
                std::future::poll_fn(|cx| Poll::Ready(stop.as_mut().poll(cx).is_pending())).await
            );
        }
        let failure = failure(shutdown_result(&report));
        let report = failure.report();
        assert_eq!(report.stage(), ShutdownStage::Conversations);
        assert!(report.readers().deadline_exceeded());
        assert_eq!(report.readers().record(), &Outcome::Ok);
        assert_eq!(
            report.readers().catalogue(),
            &Outcome::Failed(CatalogueReadError::OperationAndWorkerPanicked(Box::new(
                CatalogueReadError::IdentityChanged
            )))
        );
        assert!(!report.conversations().is_known());
    }

    #[tokio::test(start_paused = true)]
    async fn ready_readers_at_zero_deadline_are_not_labeled_timeout() {
        let report = confirmed_slot();
        passive_cleanup(
            None,
            &report,
            None,
            std::future::ready(Ok(())),
            std::future::ready(Ok(())),
            Some(std::future::ready(Ok(()))),
            async { Ok(()) },
            std::future::ready(Ok(())),
            Duration::ZERO,
        )
        .await;
        assert!(shutdown_result(&report).is_ok());
    }

    #[test]
    fn fixed_clock_flows_from_config_to_runtime() {
        for stage in ["dev", "ci"] {
            let config = Environment::load(
                &MockEnv::new()
                    .set("NESSA_STAGE", stage)
                    .set("NESSA_UPTIME_BACKEND", "fixed")
                    .set("NESSA_UPTIME_FIXED_MS", "123"),
            )
            .unwrap();
            assert_eq!(runtime_dependencies(&config).clock.elapsed_ms(), 123);
        }
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[tokio::test]
    async fn desktop_runtime_signals_are_caught_by_the_server_process() {
        let mut stop_agents = signal(SignalKind::user_defined1()).unwrap();
        let mut retire = signal(SignalKind::user_defined2()).unwrap();

        assert_eq!(unsafe { libc::kill(libc::getpid(), libc::SIGUSR1) }, 0);
        tokio::time::timeout(std::time::Duration::from_secs(1), stop_agents.recv())
            .await
            .expect("USR1 handler did not receive the process signal")
            .expect("USR1 signal stream closed");

        assert_eq!(unsafe { libc::kill(libc::getpid(), libc::SIGUSR2) }, 0);
        tokio::time::timeout(std::time::Duration::from_secs(1), retire.recv())
            .await
            .expect("USR2 handler did not receive the process signal")
            .expect("USR2 signal stream closed");
    }
    #[test]
    fn a_completed_serve_still_fails_when_shutdown_did_not_confirm_cleanup() {
        let confirmed = confirmed_slot();
        assert!(shutdown_result(&confirmed).is_ok());

        let undrained = Mutex::new(Some(report_with(Err(
            ConversationError::RetirementAdmission {
                cleanup_error: Some(Box::new(ConversationError::Audit)),
            },
        ))));
        // The typed failure survives the boundary rather than becoming a log line.
        let ConversationError::RetirementAdmission { cleanup_error } =
            only_conversations_failed(shutdown_result(&undrained))
        else {
            panic!("undrained admission must fail the process result")
        };
        assert!(matches!(
            cleanup_error.as_deref(),
            Some(ConversationError::Audit)
        ));
        // Taken once, and what is left behind is not confirmation.
        assert!(matches!(
            shutdown_result(&undrained),
            Err(RunError::Shutdown(None))
        ));
        // A run that was confirmed stays confirmed, however often it is read.
        let confirmed_twice = confirmed_slot();
        assert!(shutdown_result(&confirmed_twice).is_ok());
        assert!(shutdown_result(&confirmed_twice).is_ok());

        let audit = Mutex::new(Some(report_with(Err(ConversationError::Audit))));
        assert!(matches!(
            only_conversations_failed(shutdown_result(&audit)),
            ConversationError::Audit
        ));
    }

    #[test]
    fn the_process_result_carries_both_serving_and_what_shutdown_reported() {
        // Serving finishing is not confirmation that conversations stopped.
        let unconfirmed = Mutex::new(Some(report_with(Err(ConversationError::Audit))));
        assert!(matches!(
            only_conversations_failed(serve_outcome(Ok(()), None, &unconfirmed)),
            ConversationError::Audit
        ));

        let confirmed = confirmed_slot();
        assert!(serve_outcome(Ok(()), None, &confirmed).is_ok());

        // A confirmed shutdown has no failure to keep beside the browser error.
        let confirmed_serve = confirmed_slot();
        let served = Err(std::io::Error::other("listener died"));
        assert!(matches!(
            serve_outcome(served, None, &confirmed_serve),
            Err(RunError::Serve(error)) if error.to_string() == "listener died"
        ));
        assert!(confirmed_serve.lock().unwrap().is_some());

        // A reported conversation failure stays that failure, beside the
        // original browser error. The slot is taken, so a second read cannot
        // call the run confirmed.
        let both = Mutex::new(Some(report_with(Err(ConversationError::Audit))));
        let served = Err(std::io::Error::other("listener died"));
        let error = serve_outcome(served, None, &both).unwrap_err();
        let RunError::ServeAndShutdown(failure) = &error else {
            panic!("expected the browser error beside the conversation failure: {error:?}");
        };
        assert_eq!(failure.serve().to_string(), "listener died");
        let Some(shutdown) = failure.shutdown() else {
            panic!("the conversation failure must be the shutdown evidence");
        };
        assert!(matches!(
            shutdown.report().conversations().failed(),
            Some(ConversationError::Audit)
        ));
        assert!(both.lock().unwrap().is_none());
        assert!(matches!(
            shutdown_result(&both),
            Err(RunError::Shutdown(None))
        ));

        // Native stop's typed failure is kept the same way.
        let native = NativeShutdownFailure::ListenerFault(PairingWorkerFault::Panic);
        let mut native_report = ShutdownReport::default();
        native_report.observe_record(Ok(()));
        native_report.observe_catalogue(Ok(()));
        native_report.observe_webhooks(Ok(()));
        native_report.observe_review_audit(Ok(()));
        native_report.observe_conversations(Ok(()));
        native_report.observe_servers(Ok(()));
        native_report.observe_native(Err(native));
        let native_slot = Mutex::new(Some(native_report));
        let served = Err(std::io::Error::other("listener died"));
        let error = serve_outcome(served, None, &native_slot).unwrap_err();
        let RunError::ServeAndShutdown(failure) = &error else {
            panic!("expected the browser error beside the native stop failure: {error:?}");
        };
        assert_eq!(failure.serve().to_string(), "listener died");
        let Some(shutdown) = failure.shutdown() else {
            panic!("the native stop failure must be the shutdown evidence");
        };
        assert_eq!(shutdown.report().native(), &Outcome::Failed(native));
        assert!(shutdown.report().conversations().is_ok());
    }

    /// Browser serving failed and the cleanup owner never published. The
    /// browser error and the unreported shutdown are both returned; the
    /// missing report is not turned into a successful stop.
    #[test]
    fn serving_failure_preserves_unreported_shutdown() {
        let unreported = Mutex::new(None);
        let served = Err(std::io::Error::new(
            std::io::ErrorKind::ConnectionReset,
            "listener died",
        ));
        let error = serve_outcome(served, None, &unreported).unwrap_err();
        let RunError::ServeAndShutdown(failure) = &error else {
            panic!("expected the browser error and an unreported shutdown: {error:?}");
        };
        assert_eq!(failure.serve().kind(), std::io::ErrorKind::ConnectionReset);
        assert_eq!(failure.serve().to_string(), "listener died");
        assert!(failure.shutdown().is_none());
        let text = error.to_string();
        assert!(text.contains("server stopped: listener died"));
        assert!(text.contains("shutdown never reported whether cleanup completed"));
        assert!(matches!(
            shutdown_result(&unreported),
            Err(RunError::Shutdown(None))
        ));
    }

    #[tokio::test]
    async fn a_shutdown_that_finishes_records_which_way_it_went() {
        let confirmed = Mutex::new(None);
        passive_cleanup(
            None,
            &confirmed,
            None,
            std::future::ready(Ok(())),
            std::future::ready(Ok(())),
            Some(std::future::ready(Ok(()))),
            async { Ok(()) },
            std::future::ready(Ok(())),
            Duration::from_secs(30),
        )
        .await;
        assert!(shutdown_result(&confirmed).is_ok());

        let failed = confirmed_slot();
        passive_cleanup(
            None,
            &failed,
            None,
            std::future::ready(Ok(())),
            std::future::ready(Ok(())),
            Some(std::future::ready(Err(ConversationError::Audit))),
            async { Ok(()) },
            std::future::ready(Ok(())),
            Duration::from_secs(30),
        )
        .await;
        assert!(matches!(
            only_conversations_failed(shutdown_result(&failed)),
            ConversationError::Audit
        ));
    }

    #[test]
    fn a_shutdown_that_never_reported_is_not_treated_as_confirmed() {
        // Armed before the await and never cleared: the cleanup owner did not finish.
        let unreported = Mutex::new(None);
        let error = shutdown_result(&unreported).unwrap_err();
        assert!(matches!(error, RunError::Shutdown(None)));
        // Said plainly, rather than borrowing another failure's meaning.
        assert!(error.to_string().contains("never reported"));

        // A poisoned slot is read through, so a failure already recorded is
        // still the answer rather than being downgraded to "never reported".
        let poisoned = Mutex::new(Some(report_with(Err(ConversationError::Audit))));
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = poisoned.lock().unwrap();
            panic!("panicked while the report was held")
        }));
        assert!(matches!(
            only_conversations_failed(shutdown_result(&poisoned)),
            ConversationError::Audit
        ));
    }

    /// Row S12: native pairing's drain is joined into the same report, and its
    /// failure is kept beside whatever the earlier stages said.
    #[tokio::test]
    async fn native_shutdown_failure_is_retained_beside_other_cleanup() {
        let fault = NativeShutdownFailure::ListenerFault(PairingWorkerFault::Panic);
        for conversation_fails in [false, true] {
            let report = Mutex::new(None);
            let servers_stopped = AtomicBool::new(false);
            passive_cleanup(
                None,
                &report,
                None,
                std::future::ready(Ok(())),
                std::future::ready(Ok(())),
                Some(std::future::ready(if conversation_fails {
                    Err(ConversationError::Audit)
                } else {
                    Ok(())
                })),
                async {
                    servers_stopped.store(true, Ordering::SeqCst);
                    Ok(())
                },
                async {
                    // MCP stop has returned before native's join is observed.
                    assert!(servers_stopped.load(Ordering::SeqCst));
                    Err(fault)
                },
                Duration::from_secs(30),
            )
            .await;
            let failure = failure(shutdown_result(&report));
            let report = failure.report();
            assert_eq!(report.stage(), ShutdownStage::Complete);
            assert_eq!(report.native(), &Outcome::Failed(fault));
            assert!(report.readers().confirmed());
            assert!(report.servers().is_ok());
            assert_eq!(
                report.conversations().failed().is_some(),
                conversation_fails
            );
        }
        // A confirmed native join leaves an otherwise clean report confirmed.
        let report = Mutex::new(None);
        passive_cleanup(
            None,
            &report,
            None,
            std::future::ready(Ok(())),
            std::future::ready(Ok(())),
            None::<Ready<Result<(), ConversationError>>>,
            async { Ok(()) },
            std::future::ready(Ok(())),
            Duration::from_secs(30),
        )
        .await;
        assert!(shutdown_result(&report).is_ok());
    }

    /// Row S12: a report taken while native's drain is still pending says so;
    /// it is never Confirmed.
    #[tokio::test]
    async fn unreported_native_drain_is_not_confirmed() {
        let report = Mutex::new(None);
        {
            let stop = passive_cleanup(
                None,
                &report,
                None,
                std::future::ready(Ok(())),
                std::future::ready(Ok(())),
                Some(std::future::ready(Err(ConversationError::Audit))),
                async { Ok(()) },
                std::future::pending(),
                Duration::from_secs(30),
            );
            tokio::pin!(stop);
            assert!(
                std::future::poll_fn(|cx| Poll::Ready(stop.as_mut().poll(cx).is_pending())).await
            );
        }
        let failure = failure(shutdown_result(&report));
        let report = failure.report();
        assert_eq!(report.stage(), ShutdownStage::Native);
        assert!(!report.native().is_known());
        assert!(report.readers().confirmed());
        assert!(report.servers().is_ok());
        assert!(matches!(
            report.conversations(),
            Outcome::Failed(ConversationError::Audit)
        ));
    }

    /// Row S12: a drain failure and a native drain failure in the same
    /// shutdown are both kept in the one report.
    #[tokio::test]
    async fn reader_and_native_shutdown_failures_are_both_retained() {
        let fault = NativeShutdownFailure::ListenerFault(PairingWorkerFault::Panic);
        let report = Mutex::new(None);
        passive_cleanup(
            None,
            &report,
            None,
            std::future::ready(Err(RecordReadError::WorkerPanicked)),
            std::future::ready(Ok(())),
            None::<Ready<Result<(), ConversationError>>>,
            async { Ok(()) },
            std::future::ready(Err(fault)),
            Duration::from_secs(30),
        )
        .await;
        let failure = failure(shutdown_result(&report));
        let report = failure.report();
        assert_eq!(report.stage(), ShutdownStage::Complete);
        assert_eq!(report.native(), &Outcome::Failed(fault));
        assert_eq!(
            report.readers().record(),
            &Outcome::Failed(RecordReadError::WorkerPanicked)
        );
        assert!(!report.readers().deadline_exceeded());
        assert!(report.conversations().is_ok() && report.servers().is_ok());
    }

    /// Row S14: a native listener failure stops the gateway like a process
    /// signal and is the process result, read after the shutdown report.
    #[tokio::test]
    async fn native_listener_failure_stops_the_gateway_and_is_the_process_result() {
        let (failure, failed) = tokio::sync::watch::channel(None);
        let stop = tokio::spawn(stop_signal(std::future::pending(), Some(failed.clone())));
        tokio::task::yield_now().await;
        assert!(!stop.is_finished(), "nothing has failed yet");
        failure.send_replace(Some(std::io::ErrorKind::InvalidInput));
        tokio::time::timeout(Duration::from_secs(2), stop)
            .await
            .expect("the failure resolves the stop signal")
            .unwrap();
        let report = Mutex::new(Some(report_with(Err(ConversationError::Audit))));
        assert!(matches!(
            serve_outcome(Ok(()), *failed.borrow(), &report),
            Err(RunError::Native(NativeFailure::Listener(
                std::io::ErrorKind::InvalidInput
            )))
        ));
        assert!(
            report.lock().unwrap().is_none(),
            "the report was read before the listener failure was returned"
        );
        // With native pairing off there is no channel; only the process
        // signal stops the gateway.
        let (signal, signalled) = oneshot::channel::<()>();
        let stop = tokio::spawn(stop_signal(
            async {
                let _ = signalled.await;
            },
            None,
        ));
        tokio::task::yield_now().await;
        assert!(!stop.is_finished(), "nothing native can stop it");
        signal.send(()).unwrap();
        tokio::time::timeout(Duration::from_secs(2), stop)
            .await
            .unwrap()
            .unwrap();
    }

    /// Row S15: a native listener task that ends without publishing a failure,
    /// as on a panic, drops its sender; that also stops the gateway.
    #[tokio::test]
    async fn a_vanished_native_listener_stops_the_gateway() {
        let (failure, failed) = tokio::sync::watch::channel(None);
        let listener = tokio::spawn(async move {
            let _failure = failure;
            panic!("native listener fault");
        });
        assert!(listener.await.unwrap_err().is_panic());
        tokio::time::timeout(
            Duration::from_secs(2),
            stop_signal(std::future::pending(), Some(failed.clone())),
        )
        .await
        .expect("a vanished listener resolves the stop signal");
        // It is no listener failure: the shutdown report carries the fault.
        let report = confirmed_slot();
        assert!(serve_outcome(Ok(()), *failed.borrow(), &report).is_ok());
    }

    #[test]
    fn environment_loads_for_ci_stage() {
        let config = Environment::load(&MockEnv::new().set(STAGE, "ci")).expect("ci config");
        assert_eq!(config.stage, Stage::Ci);
    }

    #[test]
    fn provision_local_is_refused_with_a_hosted_identity_provider() {
        let hosted = Environment::load(
            &MockEnv::new()
                .set("NESSA_IDENTITY_PROVIDER", "oidc")
                .set("NESSA_IDENTITY_ISSUER", "https://id.example")
                .set("NESSA_IDENTITY_CLIENT_ID", "client")
                .set("NESSA_IDENTITY_MEMBERS", "roster")
                .set("NESSA_IDENTITY_FIRST_ADMIN", "ada@example.com"),
        )
        .expect("hosted config");
        let local = Environment::load(&MockEnv::new()).expect("local config");

        let refused =
            check_server_options(&ServerOptions::new(LocalProvisioning::Automatic), &hosted);
        assert!(matches!(refused, Err(RunError::Authentication(_))));
        assert!(
            check_server_options(&ServerOptions::new(LocalProvisioning::Manual), &hosted).is_ok()
        );
        assert!(
            check_server_options(&ServerOptions::new(LocalProvisioning::Automatic), &local).is_ok()
        );
    }

    #[test]
    fn hosted_loopback_window_does_not_announce_local_web_sign_in() {
        let hosted = Environment::load(
            &MockEnv::new()
                .set("NESSA_IDENTITY_PROVIDER", "oidc")
                .set("NESSA_IDENTITY_ISSUER", "https://id.example")
                .set("NESSA_IDENTITY_CLIENT_ID", "client")
                .set("NESSA_IDENTITY_MEMBERS", "roster")
                .set("NESSA_IDENTITY_FIRST_ADMIN", "ada@example.com"),
        )
        .expect("hosted config");
        let local = Environment::load(&MockEnv::new()).expect("local config");

        assert!(!should_announce_web_sign_in(true, true, &hosted));
        assert!(should_announce_web_sign_in(true, true, &local));
        assert!(!should_announce_web_sign_in(false, true, &local));
        assert!(!should_announce_web_sign_in(true, false, &local));
    }
}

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
