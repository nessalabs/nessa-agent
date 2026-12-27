use crate::cli::application::{LentToolCommand, LENT_TOOL_HELP};
use std::path::PathBuf;

pub const DEPLOYMENT_HELP: &str = "nessa deployment check\nnessa deployment recreate --confirm DEPLOYMENT\nnessa deployment adopt-restore --source-url URL --confirm DEPLOYMENT\nnessa deployment import-sandbox-ca --cert FILE --key FILE [--if-absent]\nnessa deployment set-boat-key --key-file FILE [--if-absent]\n\nAdministers the shared deployment this machine's gateway settings name.\ncheck and recreate need only NESSA_DEPLOYMENT_DATABASE_URL and NESSA_DEPLOYMENT_ID.\nadopt-restore, import-sandbox-ca and set-boat-key run on a gateway machine with the gateway's whole settings.\n\n  check          lists each part of the deployment's database with the version found\n                 and the version this build needs. It writes nothing. It fails when a\n                 part is from another version.\n  recreate       deletes every record of the deployment except the model usage ledger\n                 and the audit records, and makes its database parts again, empty, for\n                 this build. It is refused while a gateway of the deployment is\n                 running. DEPLOYMENT must be this deployment's id.\n  adopt-restore  replaces the deployment's records with those of a scratch database\n                 restored to an earlier time (URL). Stop the deployment's gateways\n                 and its model egress first. It destroys the deployment's sandboxes,\n                 copies the records, ends every browser session and records who ran\n                 it. The model usage ledger and the audit records are kept.\n  import-sandbox-ca  stores the root certificate authority that signs the deployment's\n                 sandbox certificates: FILE is a PEM file, one for the self-signed root\n                 certificate and one for its PKCS#8 private key. Stop the deployment's\n                 gateways first. The key is sealed with the cell's key, and who ran\n                 it is recorded. Running it again replaces the root; with --if-absent a root\n                 that is already stored is kept and nothing is changed.\n  set-boat-key   stores the organization's Boat API key, which a gateway with\n                 NESSA_SANDBOX_PROVIDER=boat makes its sandboxes with: FILE holds the\n                 key and nothing else. Stop the deployment's gateways first. The key is\n                 sealed with the organization's key and never printed; who ran it and\n                 the key's fingerprint are recorded. Running it again replaces the key;\n                 with --if-absent a key that is already stored is kept.\n";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeploymentCommand {
    Help,
    Check,
    Recreate {
        confirm: String,
    },
    AdoptRestore {
        source_url: String,
        confirm: String,
    },
    ImportSandboxCa {
        cert: String,
        key: String,
        if_absent: bool,
    },
    SetBoatKey {
        key_file: String,
        if_absent: bool,
    },
}

pub const CELL_HELP: &str = "nessa cell serve\nnessa cell tenancy list\nnessa cell tenancy put DEPLOYMENT --organization ORG --state serving|suspended|gone --placement-epoch N [--expected-revision R]\n\nRuns a cell: one process that serves several organizations, each from a gateway\nprocess of its own that the cell starts, routes to and stops.\n\n  serve         listens on NESSA_CELL_LISTEN and sends each connection to the gateway\n                of the deployment its Host names. A deployment is served while its\n                tenancy row says serving. Its gateway is started at the first request\n                with the settings in NESSA_CELL_DEPLOYMENTS/<deployment>.env (NAME=value\n                lines, the gateway's own settings; NESSA_PUBLIC_ORIGIN there is the host\n                the cell routes by) and is stopped when the row leaves serving. Each\n                gateway is reached through a unix socket of its own under\n                NESSA_CELL_SOCKETS. Any\n                other host is answered 421 with the row's placement epoch.\n  tenancy list  prints every tenancy row of the cell.\n  tenancy put   writes one row. --expected-revision is the revision last read; leave\n                it out for a deployment that has no row. gone is final.\n\n  NESSA_CELL_ID             the cell's id\n  NESSA_CELL_DATABASE_URL   the cell's Postgres database, or\n  NESSA_CELL_TENANCY_FILE   a SQLite file for a cell of one machine\n  NESSA_CELL_LISTEN         ADDRESS:PORT to listen on (serve)\n  NESSA_CELL_DEPLOYMENTS    the directory of settings files (serve)\n  NESSA_CELL_GATEWAY        the gateway program (serve; default: this program)\n  NESSA_CELL_GATEWAY_ARGUMENTS  its arguments, separated by spaces (serve; default: server)\n";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CellCommand {
    Help,
    Serve,
    TenancyList,
    TenancyPut {
        deployment: String,
        organization: String,
        state: String,
        placement_epoch: u64,
        expected_revision: Option<u64>,
    },
}

fn cell(arguments: &[String]) -> Result<CellCommand, String> {
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let number = |text: &str| text.parse::<u64>().map_err(|_| CELL_HELP.to_owned());
    match words.as_slice() {
        [] | ["--help" | "-h"] => Ok(CellCommand::Help),
        ["serve"] => Ok(CellCommand::Serve),
        ["tenancy", "list"] => Ok(CellCommand::TenancyList),
        ["tenancy", "put", deployment, "--organization", organization, "--state", state, "--placement-epoch", epoch, rest @ ..]
            if [deployment, organization, state]
                .iter()
                .all(|value| !value.is_empty() && !value.starts_with('-')) =>
        {
            let expected_revision = match rest {
                [] => None,
                ["--expected-revision", revision] => Some(number(revision)?),
                _ => return Err(CELL_HELP.into()),
            };
            Ok(CellCommand::TenancyPut {
                deployment: (*deployment).to_owned(),
                organization: (*organization).to_owned(),
                state: (*state).to_owned(),
                placement_epoch: number(epoch)?,
                expected_revision,
            })
        }
        _ => Err(CELL_HELP.into()),
    }
}

pub const EGRESS_HELP: &str = "nessa egress serve\n\nRuns the model egress until stopped. Agents send their model requests here with a\nturn token; the egress checks the token, admits the request against the cost limits,\nforwards it with the payer's provider key and writes one ledger row for it. Each\nrequest is priced with the price table its turn started on, which the gateway writes\nto the namespace's catalog/prices/<digest>.json before the turn starts.\n\n  NESSA_EGRESS_LISTEN          a loopback HOST:PORT to listen on (required)\n  NESSA_EGRESS_WORKLOAD_LISTEN a HOST:PORT where sandboxes reach the egress over mTLS\n  NESSA_EGRESS_ANTHROPIC_URL   the Anthropic API base (default https://api.anthropic.com)\n  NESSA_EGRESS_OPENAI_URL      the OpenAI API base (default https://api.openai.com/v1)\n  NESSA_EGRESS_CERTIFICATE_TTL_SECS how long its workload certificate lasts (default 86400)\n\nThe namespace is the one NESSA_DATA_DIR, NESSA_STAGE and NESSA_INSTANCE select.\nProvider keys, and the public half of the deployment's signing key that turn tokens\nare checked with, are read from the deployment's secrets store. The ledger is the namespace's egress/ledger.sqlite, the file the gateway reads limits\nand usage from. On NESSA_EGRESS_WORKLOAD_LISTEN a caller is the sandbox its\nworkload certificate names (issued by the deployment's sandbox root), and the egress\nanswers as egress.<deployment>.nessa.internal with a certificate from that root.\nA shared deployment (and its Postgres ledger, NESSA_LEDGER_DATABASE_URL) is still refused.\n";

pub const ENTERPRISE_HELP: &str = "nessa enterprise serve|found|invite|register-org|rotate-key [--help]\n\n  nessa enterprise serve\n  nessa enterprise found --id ID --name NAME --issuer URL --client CLIENT --membership CLAIM|ROSTER|FEED|LISTING --founder-subject SUB [--first-organization-name ORG] [--invite-ttl-secs SECS] [--of-one ORG=KEY]\n  nessa enterprise invite --enterprise ID --organization-name ORG [--ttl-secs SECS]\n  nessa enterprise register-org --enterprise ID --organization ORG --key KEY [--of-one ID]\n  nessa enterprise rotate-key\n\n  NESSA_ENTERPRISE_LISTEN        HOST:PORT to listen on over mTLS (required for serve)\n  NESSA_ENTERPRISE_PUBLIC_ORIGIN https://... public origin and caller-proof audience\n  NESSA_ENTERPRISE_CLIENT_ROOTS  path to PEM bundle of member deployments' workload roots\n  NESSA_ENTERPRISE_NEXT_TLS_ROOT optional path to PEM root to advertise during TLS rotation\n";

pub const HELP: &str = "Nessa\n\n  nessa server [--provision-local] [--vault-passphrase-file PATH] [--runtime DIR] [--web DIR]\n  nessa auth init --local [--owner-token-file PATH]\n  nessa auth token [--local] [--ttl 12h|7d|30m|60s | --no-expiry] [--credential-file PATH]\n  nessa doctor [--local] [--credential-file PATH]\n  nessa call METHOD --params JSON [--credential-file PATH | --gateway URL]\n  nessa tool [NAME [JSON]] [--help]\n  nessa login URL\n  nessa logout URL\n  nessa mcp [--credential-file PATH]\n  nessa issue-provider github [sign-in|sign-out]\n  nessa web link [--credential-file PATH]\n  nessa github connect OWNER/REPO --passphrase-stdin [--accept-gap]\n  nessa github events OWNER/REPO --passphrase-stdin\n  nessa github disconnect OWNER/REPO --passphrase-stdin\n  nessa limits [--json]\n  nessa relay serve --listen HOST:PORT [--org ORG --org-keys HEX[,HEX]]\n  nessa egress serve [--help]\n  nessa enterprise serve|found|invite|rotate-key [--help]\n  nessa deployment check|recreate|adopt-restore|import-sandbox-ca [--help]\n  nessa cell serve|tenancy [--help]\n  nessa host list|add|update|status|remove|open [ALIAS] [--bundle PATH | --version V] [--uninstall [--purge]] [--json]\n  nessa service status|stage|activate|repair|drain|reopen|credential|identity|login-code|revoke|prune|uninstall --nonce N\n  nessa auth provision-surface --local --surface-id NAME [--grants ACTIONS]\n  nessa auth recover-owner --local --owner-token-file PATH\n\n`relay serve` runs a relay at HOST:PORT that a gateway and its paired readers\nboth connect out to, so a reader that cannot reach the gateway directly is\njoined to it there. The relay copies their bytes and cannot read them: what\ncrosses is the same TLS a direct connection carries. It keeps nothing and runs\nuntil stopped. With `--org` it is an organization's relay: a gateway serves there\nonly with a registration the organization's keys signed, and a reader joins only\nwith a guest session statement they signed for its own key.\n\n`limits` and `limits --json` print the effective operational limits as JSON\non stdout. A missing config file prints the defaults. An unusable config\nfile prints nothing and fails.\n\n`host add ALIAS` installs Nessa on a Linux machine this computer reaches with `ssh ALIAS`,\nas a user service there, and registers it with this computer's gateway; `host update` moves\nit to this build's release (or `--version V`, or the bundle `--bundle PATH` names), rolling\nback when the new one does not answer. `host list` names the hosts in ~/.ssh/config,\n`host status` checks one, `host open` signs this computer's browser in to it until stopped,\nand `host remove` forgets one (`--uninstall` also removes Nessa there, `--purge` its data).\nssh must sign in without asking: run `ssh ALIAS` once yourself first.\n\nLocal is the current backend. Cloud auth is not implemented.\n`server --provision-local` creates the owner, panel, and nessa-mcp credentials of the selected\nnamespace when they are absent, then serves; it never replaces existing ones.\nWithout it, `nessa server` only serves what the offline auth commands provisioned.\n`server --vault-passphrase-file PATH` unlocks (or initializes on first boot) the\nnamespace's encrypted vault from an absolute, non-symlink file before listening,\nfor headless Linux servers and containers.\n`server --runtime DIR` runs the agents a prepared desktop runtime at DIR carries\n(its Node, agent adapters and model catalog), as the desktop app does, and serves\nthe desktop window in its `web/` to a browser at http://127.0.0.1:PORT/.\n`server --web DIR` serves the window bundle at DIR instead. When it serves the window it prints a\nsign-in link; `web link` prints a fresh one. Opening the link signs that browser in as the desktop\nwindow; each link works once, within two minutes.\n`call` sends one manifest method on the signed-in gateway session and prints the\nhandler's JSON on stdout; `--params -` reads the JSON from stdin; with `--gateway URL` it calls the hosted organization gateway there.\n`login URL` signs in to a hosted organization gateway with the identity provider it names:\nit prints the provider's address, waits for you to sign in in a browser on this computer, and\nkeeps the provider's tokens in a private file for that gateway only. `logout URL` forgets them. `mcp` serves those same methods as MCP tools, using the\nnessa-mcp credential and only the grants that credential holds. Cedar on the gateway\ndecides both. A method the surface catalog excludes is not a call and not a tool.\nNESSA_HOST, NESSA_PORT, NESSA_STAGE, NESSA_DATA_DIR and NESSA_INSTANCE select the local gateway.\n`issue-provider github` serves GitHub issues as an issue provider on stdio\n(MCP, protocol/providers/mcp); the gateway starts it with NESSA_PROVIDER_DATA set\nto the provider's own directory. `sign-in` signs that provider in to GitHub with a\ndevice code and `sign-out` forgets its token; both print JSON lines on stdout.\nToken defaults to no expiry (capped by issuer expiry) and prints only the secret to stdout; pipe it to pbcopy.\n";

/// Whether a serving process may create the local credentials it needs.
///
/// Creating them mints an owner credential and writes it to disk, which is a
/// decision an operator makes, not a side effect of starting a server. A
/// developer's local loop and the packaged desktop app ask for it explicitly;
/// a plain `nessa server` never does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalProvisioning {
    /// Serve only what the offline `auth` commands already provisioned.
    Manual,
    /// Create the owner and panel credentials when absent, then serve. Existing
    /// credentials are never rotated or replaced.
    Automatic,
}

/// Options parsed for `nessa server`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerOptions {
    pub provisioning: LocalProvisioning,
    /// Optional absolute path to a passphrase file used to initialize or unlock
    /// the encrypted vault on headless startup before binding listeners.
    pub vault_passphrase_file: Option<PathBuf>,
    /// Optional absolute path to a prepared desktop runtime (the bundled
    /// Node, agent adapters and model catalog `scripts/desktop/prepare-*.mjs`
    /// make): with it the server runs the agents the desktop app runs, as a
    /// Cloud Box does (#1427), without the desktop host's launch.
    pub runtime: Option<PathBuf>,
    /// Optional absolute path to a built desktop window bundle to serve to a
    /// browser at `/`, in place of the runtime's own `web/`.
    pub web: Option<PathBuf>,
}

impl ServerOptions {
    pub fn new(provisioning: LocalProvisioning) -> Self {
        Self {
            provisioning,
            vault_passphrase_file: None,
            runtime: None,
            web: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayOrg {
    pub organization: String,
    pub keys: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub enum Command {
    /// Retain one app-owned encrypted-vault session over anonymous pipes.
    VaultSession,
    Help,
    /// Connect using the current gh account in this binary's namespace.
    GithubConnect {
        repository: String,
        accept_gap: bool,
        passphrase_stdin: bool,
    },
    /// Read the private local event inbox without contacting GitHub.
    GithubEvents {
        repository: String,
        passphrase_stdin: bool,
    },
    /// Remove this owner's local binding and retained events.
    GithubDisconnect {
        repository: String,
        passphrase_stdin: bool,
    },
    Server(ServerOptions),
    Desktop(PathBuf),
    Offline(Vec<String>),
    Token {
        credential_file: Option<PathBuf>,
        ttl_seconds: Option<u64>,
    },
    Doctor {
        credential_file: Option<PathBuf>,
    },
    /// Print the effective operational limits as JSON on stdout.
    Limits,
    IssueProvider(IssueProviderCommand),
    /// Stand in for a configured MCP server in a harness's session (ADR 344):
    /// relay this process's stdin and stdout to the gateway's one connection
    /// to that server. Not for people: the gateway gives it to the harness.
    McpRelay {
        /// The gateway's relay socket, absolute.
        socket: PathBuf,
        /// The configured server's name.
        server: String,
        /// The digest of the server's configuration when the stand-in was made.
        configuration: String,
    },
    LentTool(LentToolCommand),
    /// Run a relay gateways and their readers connect out to, joining a
    /// reader to its gateway when it cannot reach it directly (#266).
    RelayServe {
        /// The address to listen on, `host:port`.
        listen: String,
        /// The organization whose statements admit, when an org relay.
        org: Option<RelayOrg>,
    },
    /// Run the model egress: check turn tokens, admit spending, forward to
    /// the provider with the payer's key, and settle one ledger row per request.
    EgressServe {
        /// Print what the command reads and exit.
        help: bool,
    },
    /// Print a turn token for the team chat turn the harness is running:
    /// the model credential helper the gateway gives a local team chat's
    /// agent. Not for people.
    TokenHelper {
        /// The model provider the token is for: `anthropic` or `openai`.
        provider: String,
    },
    /// Administer this gateway's shared deployment from one of its machines.
    Deployment(DeploymentCommand),
    /// Run a cell, or read and write its tenancy rows.
    Cell(CellCommand),
    Enterprise(EnterpriseCommand),
    /// Send one manifest method on the signed-in gateway session.
    Call {
        method: String,
        /// JSON text of the method's params.
        params: String,
        credential_file: Option<PathBuf>,
        /// A hosted organization gateway's address, signed in with `login`.
        gateway: Option<String>,
    },
    ServeFolder {
        root: PathBuf,
    },
    /// Sign in to the hosted organization gateway at `gateway`.
    Login {
        gateway: String,
    },
    /// Forget the sign-in to the hosted organization gateway at `gateway`.
    Logout {
        gateway: String,
    },
    /// Serve the manifest methods as an MCP server, on this process's stdio.
    Mcp {
        credential_file: Option<PathBuf>,
    },
    Service(crate::host_install::entrypoint::arguments::ServiceInvocation),
    Host(super::host::HostInvocation),
    WebLink {
        credential_file: Option<PathBuf>,
    },
}

pub fn parse(args: &[String]) -> Result<Command, String> {
    if args == ["vault", "session"] {
        return Ok(Command::VaultSession);
    }
    if args.is_empty() || args == ["--help"] || args == ["-h"] {
        return Ok(Command::Help);
    }
    if args.iter().any(|a| a == "--cloud") {
        return Err("Cloud authentication is not implemented yet; use --local".into());
    }
    if let [github, verb, repository, rest @ ..] = args {
        if github == "github" && matches!(verb.as_str(), "connect" | "events" | "disconnect") {
            let connect = verb == "connect";
            if repository.starts_with('-')
                || rest.iter().any(|flag| {
                    flag != "--passphrase-stdin" && !(connect && flag == "--accept-gap")
                })
                || rest.iter().collect::<std::collections::HashSet<_>>().len() != rest.len()
            {
                return Err(
                    "github connect OWNER/REPO [--accept-gap] or github events OWNER/REPO".into(),
                );
            }
            return Ok(match verb.as_str() {
                "connect" => Command::GithubConnect {
                    repository: repository.clone(),
                    accept_gap: rest.iter().any(|flag| flag == "--accept-gap"),
                    passphrase_stdin: rest.iter().any(|flag| flag == "--passphrase-stdin"),
                },
                "disconnect" => Command::GithubDisconnect {
                    passphrase_stdin: rest.iter().any(|flag| flag == "--passphrase-stdin"),
                    repository: repository.clone(),
                },
                _ => Command::GithubEvents {
                    passphrase_stdin: rest.iter().any(|flag| flag == "--passphrase-stdin"),
                    repository: repository.clone(),
                },
            });
        }
    }
    if let [service, rest @ ..] = args {
        if service == "service" {
            return crate::host_install::entrypoint::arguments::parse(rest).map(Command::Service);
        }
        if service == "host" {
            return super::host::parse(rest).map(Command::Host);
        }
    }
    if let [helper, provider] = args {
        if helper == nessa_protocol::sandbox_runner_cli::TOKEN_HELPER_SUBCOMMAND {
            return Ok(Command::TokenHelper {
                provider: provider.clone(),
            });
        }
    }
    if let [egress, serve, rest @ ..] = args {
        if egress == "egress" && serve == "serve" {
            return match rest {
                [] => Ok(Command::EgressServe { help: false }),
                [flag] if flag == "--help" || flag == "-h" => {
                    Ok(Command::EgressServe { help: true })
                }
                _ => Err(EGRESS_HELP.into()),
            };
        }
    }
    if let [named, rest @ ..] = args {
        if named == "cell" {
            return cell(rest).map(Command::Cell);
        }
        if named == "enterprise" {
            return enterprise_cmd(rest).map(Command::Enterprise);
        }
    }
    if let [deployment, rest @ ..] = args {
        if deployment == "deployment" {
            return match rest {
                [] => Ok(Command::Deployment(DeploymentCommand::Help)),
                [flag] if flag == "--help" || flag == "-h" => {
                    Ok(Command::Deployment(DeploymentCommand::Help))
                }
                [check] if check == "check" => Ok(Command::Deployment(DeploymentCommand::Check)),
                [recreate, flag, confirm]
                    if recreate == "recreate"
                        && flag == "--confirm"
                        && !confirm.is_empty()
                        && !confirm.starts_with('-') =>
                {
                    Ok(Command::Deployment(DeploymentCommand::Recreate {
                        confirm: confirm.clone(),
                    }))
                }
                [adopt, source, source_url, flag, confirm]
                    if adopt == "adopt-restore"
                        && source == "--source-url"
                        && flag == "--confirm"
                        && [source_url, confirm]
                            .iter()
                            .all(|value| !value.is_empty() && !value.starts_with('-')) =>
                {
                    Ok(Command::Deployment(DeploymentCommand::AdoptRestore {
                        source_url: source_url.clone(),
                        confirm: confirm.clone(),
                    }))
                }
                [import, cert_flag, cert, key_flag, key, rest @ ..]
                    if import == "import-sandbox-ca"
                        && cert_flag == "--cert"
                        && key_flag == "--key"
                        && [cert, key]
                            .iter()
                            .all(|value| !value.is_empty() && !value.starts_with('-'))
                        && matches!(rest, [] | [_])
                        && rest.iter().all(|flag| flag == "--if-absent") =>
                {
                    Ok(Command::Deployment(DeploymentCommand::ImportSandboxCa {
                        cert: cert.clone(),
                        key: key.clone(),
                        if_absent: !rest.is_empty(),
                    }))
                }
                [set, file_flag, key_file, rest @ ..]
                    if set == "set-boat-key"
                        && file_flag == "--key-file"
                        && !key_file.is_empty()
                        && !key_file.starts_with('-')
                        && matches!(rest, [] | [_])
                        && rest.iter().all(|flag| flag == "--if-absent") =>
                {
                    Ok(Command::Deployment(DeploymentCommand::SetBoatKey {
                        key_file: key_file.clone(),
                        if_absent: !rest.is_empty(),
                    }))
                }
                _ => Err(DEPLOYMENT_HELP.into()),
            };
        }
    }
    if let [relay, serve, rest @ ..] = args {
        if relay == "relay" && serve == "serve" {
            let value = |text: &String| !text.starts_with('-') && !text.is_empty();
            return match rest {
                [flag, listen] if flag == "--listen" && value(listen) => Ok(Command::RelayServe {
                    listen: listen.clone(),
                    org: None,
                }),
                [flag, listen, org_flag, organization, keys_flag, keys]
                    if flag == "--listen"
                        && org_flag == "--org"
                        && keys_flag == "--org-keys"
                        && value(listen)
                        && value(organization)
                        && value(keys) =>
                {
                    Ok(Command::RelayServe {
                        listen: listen.clone(),
                        org: Some(RelayOrg {
                            organization: organization.clone(),
                            keys: keys.split(',').map(str::to_owned).collect(),
                        }),
                    })
                }
                _ => Err(
                    "relay serve takes --listen HOST:PORT [--org ORG --org-keys HEX[,HEX]]".into(),
                ),
            };
        }
    }
    if let [first, rest @ ..] = args {
        if first == "server" {
            if let [flag, directory] = rest {
                if flag == "--desktop-runtime" && PathBuf::from(directory).is_absolute() {
                    return Ok(Command::Desktop(directory.into()));
                }
            }
            return parse_server(rest).map(Command::Server);
        }
    }
    if let [relay, socket, server, configuration] = args {
        if relay == nessa_gateway::mcp_servers::domain::RELAY_SUBCOMMAND {
            let socket = PathBuf::from(socket);
            if !socket.is_absolute() {
                return Err("mcp-relay takes an absolute socket path".into());
            }
            return Ok(Command::McpRelay {
                socket,
                server: server.clone(),
                configuration: configuration.clone(),
            });
        }
    }
    if let [limits, rest @ ..] = args {
        if limits == "limits" {
            if rest.is_empty() || rest == ["--json"] {
                return Ok(Command::Limits);
            }
            return Err("limits takes only --json".into());
        }
    }
    if let [command, rest @ ..] = args {
        if command == "serve-folder" {
            return match rest {
                [root] if PathBuf::from(root).is_absolute() => Ok(Command::ServeFolder {
                    root: PathBuf::from(root),
                }),
                _ => Err("serve-folder requires an absolute path".into()),
            };
        }
        if command == "call" {
            return parse_call(rest);
        }
        if command == "tool" {
            return lent_tool(rest).map(Command::LentTool);
        }
        if command == "mcp" {
            return parse_mcp(rest);
        }
        if command == "issue-provider" {
            return parse_issue_provider(rest);
        }
        if command == "login" || command == "logout" {
            let [gateway] = rest else {
                return Err(format!(
                    "{command} takes one gateway address, such as team.example.com"
                ));
            };
            if gateway.starts_with('-') || gateway.trim().is_empty() {
                return Err(format!(
                    "{command} takes one gateway address, such as team.example.com"
                ));
            }
            let gateway = gateway.clone();
            return Ok(if command == "login" {
                Command::Login { gateway }
            } else {
                Command::Logout { gateway }
            });
        }
        if command == "web" {
            return match rest {
                [link, flags @ ..] if link == "link" => only_credential_file(
                    flags,
                    "web link takes only an optional --credential-file PATH",
                )
                .map(|credential_file| Command::WebLink { credential_file }),
                _ => Err("web link takes only an optional --credential-file PATH".into()),
            };
        }
    }
    let (token, rest) = match args {
        [auth, token, rest @ ..] if auth == "auth" && token == "token" => (true, rest),
        [doctor, rest @ ..] if doctor == "doctor" => (false, rest),
        [auth, operation, rest @ ..]
            if auth == "auth"
                && matches!(
                    operation.as_str(),
                    "init" | "recover-owner" | "provision-surface"
                ) =>
        {
            if rest.iter().filter(|v| *v == "--local").count() != 1 {
                return Err(
                    "Offline authentication requires --local; cloud auth is not implemented".into(),
                );
            }
            let mut command = vec![auth.clone(), operation.clone()];
            command.extend(rest.iter().filter(|v| *v != "--local").cloned());
            return Ok(Command::Offline(command));
        }
        _ => return Err(HELP.into()),
    };
    let mut credential_file = None;
    let mut local = false;
    let mut lifetime_set = false;
    let mut ttl_seconds = None;
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "--local" if !local => local = true,
            "--no-expiry" if token && !lifetime_set => {
                lifetime_set = true;
            }
            "--ttl" if token && !lifetime_set => {
                lifetime_set = true;
                let value = words
                    .next()
                    .ok_or("--ttl requires a duration such as 12h or 7d")?;
                ttl_seconds = Some(duration_seconds(value).ok_or(
                    "--ttl requires a positive whole duration such as 60s, 30m, 12h or 7d",
                )?);
            }
            "--credential-file" if credential_file.is_none() => {
                let path = PathBuf::from(
                    words
                        .next()
                        .ok_or("--credential-file requires an absolute path")?,
                );
                if !path.is_absolute() {
                    return Err("--credential-file requires an absolute path".into());
                }
                credential_file = Some(path);
            }
            _ => return Err("unknown or duplicate option".into()),
        }
    }
    Ok(if token {
        Command::Token {
            credential_file,
            ttl_seconds,
        }
    } else {
        Command::Doctor { credential_file }
    })
}

fn parse_call(rest: &[String]) -> Result<Command, String> {
    const USAGE: &str = "call takes METHOD --params JSON [--credential-file PATH | --gateway URL]";
    let [method, flags @ ..] = rest else {
        return Err(USAGE.into());
    };
    if method.is_empty() || method.starts_with('-') || flags.len() % 2 != 0 {
        return Err(USAGE.into());
    }
    let mut params = None;
    let mut credential_file = None;
    let mut gateway = None;
    for pair in flags.chunks(2) {
        match (pair[0].as_str(), pair[1].as_str()) {
            ("--params", value)
                if params.is_none() && (value == "-" || !value.starts_with('-')) =>
            {
                params = Some(value.to_owned());
            }
            ("--credential-file", path) if credential_file.is_none() && !path.starts_with('-') => {
                let path = PathBuf::from(path);
                if !path.is_absolute() {
                    return Err("--credential-file requires an absolute path".into());
                }
                credential_file = Some(path);
            }
            ("--gateway", url) if gateway.is_none() && !url.starts_with('-') => {
                gateway = Some(url.to_owned());
            }
            _ => return Err(USAGE.into()),
        }
    }
    let Some(params) = params else {
        return Err(USAGE.into());
    };
    if gateway.is_some() && credential_file.is_some() {
        return Err("call takes --credential-file or --gateway, not both".into());
    }
    Ok(Command::Call {
        method: method.clone(),
        params,
        credential_file,
        gateway,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueProviderCommand {
    Serve,
    SignIn,
    SignOut,
}

fn lent_tool(rest: &[String]) -> Result<LentToolCommand, String> {
    match rest {
        [] => Ok(LentToolCommand::List),
        [flag] if flag == "--help" || flag == "-h" => Ok(LentToolCommand::Help),
        [name, ..] if name.starts_with('-') => Err(LENT_TOOL_HELP.into()),
        [name] => Ok(LentToolCommand::Named(name.clone())),
        [name, input] => {
            let input = serde_json::from_str(input)
                .map_err(|_| "tool takes what it is given as one JSON object, in quotes")?;
            Ok(LentToolCommand::Use {
                name: name.clone(),
                input,
            })
        }
        _ => Err(LENT_TOOL_HELP.into()),
    }
}

const ISSUE_PROVIDER_USAGE: &str = "issue-provider takes github [sign-in|sign-out]";

fn parse_issue_provider(rest: &[String]) -> Result<Command, String> {
    let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
    let command = match rest.as_slice() {
        ["github"] => IssueProviderCommand::Serve,
        ["github", "sign-in"] => IssueProviderCommand::SignIn,
        ["github", "sign-out"] => IssueProviderCommand::SignOut,
        _ => return Err(ISSUE_PROVIDER_USAGE.into()),
    };
    Ok(Command::IssueProvider(command))
}

fn parse_mcp(rest: &[String]) -> Result<Command, String> {
    only_credential_file(rest, "mcp takes only an optional --credential-file PATH")
        .map(|credential_file| Command::Mcp { credential_file })
}

fn only_credential_file(rest: &[String], usage: &str) -> Result<Option<PathBuf>, String> {
    match rest {
        [] => Ok(None),
        [flag, path] if flag == "--credential-file" && !path.starts_with('-') => {
            let path = PathBuf::from(path);
            if !path.is_absolute() {
                return Err("--credential-file requires an absolute path".into());
            }
            Ok(Some(path))
        }
        _ => Err(usage.into()),
    }
}

/// A positive whole number of seconds, minutes, hours or days (`90s`,
/// `10m`, `12h`, `7d`), in seconds; `None` for anything else, or too large.
fn duration_seconds(text: &str) -> Option<u64> {
    let (number, unit) = text.split_at_checked(text.len().checked_sub(1)?)?;
    let factor = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 3_600,
        "d" => 86_400,
        _ => return None,
    };
    if number.is_empty() || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    number
        .parse::<u64>()
        .ok()?
        .checked_mul(factor)
        .filter(|seconds| *seconds > 0)
}

const SERVER_USAGE: &str =
    "server takes [--provision-local] [--vault-passphrase-file PATH] [--runtime DIR] [--web DIR]";

fn parse_server(args: &[String]) -> Result<ServerOptions, String> {
    let mut provisioning = None;
    let mut vault_passphrase_file = None;
    let mut runtime = None;
    let mut web = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--provision-local" => {
                if provisioning.is_some() {
                    return Err("server takes --provision-local at most once".into());
                }
                provisioning = Some(LocalProvisioning::Automatic);
                index += 1;
            }
            "--vault-passphrase-file" => {
                if vault_passphrase_file.is_some() {
                    return Err("server takes --vault-passphrase-file at most once".into());
                }
                let value = args.get(index + 1).ok_or_else(|| {
                    "server --vault-passphrase-file takes an absolute path".to_owned()
                })?;
                let path = PathBuf::from(value);
                if value.is_empty() || value.contains('\0') || !path.is_absolute() {
                    return Err("server --vault-passphrase-file takes an absolute path".into());
                }
                vault_passphrase_file = Some(path);
                index += 2;
            }
            "--runtime" => {
                if runtime.is_some() {
                    return Err("server takes --runtime at most once".into());
                }
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "server --runtime takes an absolute path".to_owned())?;
                let path = PathBuf::from(value);
                if value.is_empty() || value.contains('\0') || !path.is_absolute() {
                    return Err("server --runtime takes an absolute path".into());
                }
                runtime = Some(path);
                index += 2;
            }
            "--web" => {
                if web.is_some() {
                    return Err("server takes --web at most once".into());
                }
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "server --web takes an absolute path".to_owned())?;
                let path = PathBuf::from(value);
                if value.is_empty() || value.contains('\0') || !path.is_absolute() {
                    return Err("server --web takes an absolute path".into());
                }
                web = Some(path);
                index += 2;
            }
            _ => {
                return Err(SERVER_USAGE.into());
            }
        }
    }
    Ok(ServerOptions {
        provisioning: provisioning.unwrap_or(LocalProvisioning::Manual),
        vault_passphrase_file,
        runtime,
        web,
    })
}

#[derive(Debug, PartialEq, Eq)]
pub enum EnterpriseCommand {
    Help,
    Serve,
    Found(EnterpriseFoundOptions),
    Invite(EnterpriseInviteOptions),
    RegisterOrg(EnterpriseRegisterOrgOptions),
    RotateKey,
}

#[derive(Debug, PartialEq, Eq)]
pub struct EnterpriseFoundOptions {
    pub id: String,
    pub name: String,
    pub issuer: String,
    pub client: String,
    pub membership: String,
    pub founder_subject: String,
    pub first_organization_name: Option<String>,
    pub invite_ttl_secs: Option<u64>,
    pub of_ones: Vec<(String, String)>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct EnterpriseInviteOptions {
    pub enterprise: String,
    pub organization_name: String,
    pub ttl_secs: Option<u64>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct EnterpriseRegisterOrgOptions {
    pub enterprise: String,
    pub organization: String,
    pub key: String,
    pub of_one: Option<String>,
}

fn take_flag_value(
    args: &[String],
    index: &mut usize,
    flag: &str,
    slot: &mut Option<String>,
) -> Result<(), String> {
    if slot.is_some() {
        return Err(format!("enterprise takes {flag} at most once"));
    }
    let value = args
        .get(*index + 1)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("enterprise {flag} requires a value"))?;
    *slot = Some(value.clone());
    *index += 2;
    Ok(())
}

fn enterprise_cmd(args: &[String]) -> Result<EnterpriseCommand, String> {
    match args {
        [] => Ok(EnterpriseCommand::Help),
        [flag] if flag == "--help" || flag == "-h" => Ok(EnterpriseCommand::Help),
        [sub, rest @ ..] if sub == "serve" => match rest {
            [] => Ok(EnterpriseCommand::Serve),
            [flag] if flag == "--help" || flag == "-h" => Ok(EnterpriseCommand::Help),
            _ => Err(ENTERPRISE_HELP.into()),
        },
        [sub, rest @ ..] if sub == "rotate-key" => match rest {
            [] => Ok(EnterpriseCommand::RotateKey),
            [flag] if flag == "--help" || flag == "-h" => Ok(EnterpriseCommand::Help),
            _ => Err(ENTERPRISE_HELP.into()),
        },
        [sub, rest @ ..] if sub == "found" => {
            if matches!(rest, [flag] if flag == "--help" || flag == "-h") {
                return Ok(EnterpriseCommand::Help);
            }
            let mut id = None;
            let mut name = None;
            let mut issuer = None;
            let mut client = None;
            let mut membership = None;
            let mut founder_subject = None;
            let mut first_organization_name = None;
            let mut invite_ttl_secs = None;
            let mut of_ones = Vec::new();
            let mut index = 0;
            while index < rest.len() {
                match rest[index].as_str() {
                    "--id" => take_flag_value(rest, &mut index, "--id", &mut id)?,
                    "--name" => take_flag_value(rest, &mut index, "--name", &mut name)?,
                    "--issuer" => take_flag_value(rest, &mut index, "--issuer", &mut issuer)?,
                    "--client" => take_flag_value(rest, &mut index, "--client", &mut client)?,
                    "--membership" => {
                        take_flag_value(rest, &mut index, "--membership", &mut membership)?
                    }
                    "--founder-subject" => take_flag_value(
                        rest,
                        &mut index,
                        "--founder-subject",
                        &mut founder_subject,
                    )?,
                    "--first-organization-name" => take_flag_value(
                        rest,
                        &mut index,
                        "--first-organization-name",
                        &mut first_organization_name,
                    )?,
                    "--invite-ttl-secs" => {
                        if invite_ttl_secs.is_some() {
                            return Err("enterprise takes --invite-ttl-secs at most once".into());
                        }
                        let mut raw = None;
                        take_flag_value(rest, &mut index, "--invite-ttl-secs", &mut raw)?;
                        let parsed = raw.unwrap().parse::<u64>().map_err(|_| {
                            "enterprise --invite-ttl-secs must be a positive integer".to_owned()
                        })?;
                        if parsed == 0 {
                            return Err(
                                "enterprise --invite-ttl-secs must be greater than zero".into()
                            );
                        }
                        invite_ttl_secs = Some(parsed);
                    }
                    "--of-one" => {
                        let mut raw = None;
                        take_flag_value(rest, &mut index, "--of-one", &mut raw)?;
                        let raw = raw.unwrap();
                        let Some((org, key)) = raw.split_once('=') else {
                            return Err("enterprise --of-one must be <org>=<key>".into());
                        };
                        if org.is_empty() || key.is_empty() {
                            return Err("enterprise --of-one must be <org>=<key>".into());
                        }
                        of_ones.push((org.to_owned(), key.to_owned()));
                    }
                    _ => return Err(ENTERPRISE_HELP.into()),
                }
            }
            Ok(EnterpriseCommand::Found(EnterpriseFoundOptions {
                id: id.ok_or_else(|| ENTERPRISE_HELP.to_owned())?,
                name: name.ok_or_else(|| ENTERPRISE_HELP.to_owned())?,
                issuer: issuer.ok_or_else(|| ENTERPRISE_HELP.to_owned())?,
                client: client.ok_or_else(|| ENTERPRISE_HELP.to_owned())?,
                membership: membership.ok_or_else(|| ENTERPRISE_HELP.to_owned())?,
                founder_subject: founder_subject.ok_or_else(|| ENTERPRISE_HELP.to_owned())?,
                first_organization_name,
                invite_ttl_secs,
                of_ones,
            }))
        }
        [sub, rest @ ..] if sub == "invite" => {
            if matches!(rest, [flag] if flag == "--help" || flag == "-h") {
                return Ok(EnterpriseCommand::Help);
            }
            let mut enterprise = None;
            let mut organization_name = None;
            let mut ttl_secs = None;
            let mut index = 0;
            while index < rest.len() {
                match rest[index].as_str() {
                    "--enterprise" => {
                        take_flag_value(rest, &mut index, "--enterprise", &mut enterprise)?
                    }
                    "--organization-name" => take_flag_value(
                        rest,
                        &mut index,
                        "--organization-name",
                        &mut organization_name,
                    )?,
                    "--ttl-secs" => {
                        if ttl_secs.is_some() {
                            return Err("enterprise takes --ttl-secs at most once".into());
                        }
                        let mut raw = None;
                        take_flag_value(rest, &mut index, "--ttl-secs", &mut raw)?;
                        let parsed = raw.unwrap().parse::<u64>().map_err(|_| {
                            "enterprise --ttl-secs must be a positive integer".to_owned()
                        })?;
                        if parsed == 0 {
                            return Err("enterprise --ttl-secs must be greater than zero".into());
                        }
                        ttl_secs = Some(parsed);
                    }
                    _ => return Err(ENTERPRISE_HELP.into()),
                }
            }
            Ok(EnterpriseCommand::Invite(EnterpriseInviteOptions {
                enterprise: enterprise.ok_or_else(|| ENTERPRISE_HELP.to_owned())?,
                organization_name: organization_name.ok_or_else(|| ENTERPRISE_HELP.to_owned())?,
                ttl_secs,
            }))
        }
        [sub, rest @ ..] if sub == "register-org" => {
            if matches!(rest, [flag] if flag == "--help" || flag == "-h") {
                return Ok(EnterpriseCommand::Help);
            }
            let mut enterprise = None;
            let mut organization = None;
            let mut key = None;
            let mut of_one = None;
            let mut index = 0;
            while index < rest.len() {
                match rest[index].as_str() {
                    "--enterprise" => {
                        take_flag_value(rest, &mut index, "--enterprise", &mut enterprise)?
                    }
                    "--organization" => {
                        take_flag_value(rest, &mut index, "--organization", &mut organization)?
                    }
                    "--key" => take_flag_value(rest, &mut index, "--key", &mut key)?,
                    "--of-one" => take_flag_value(rest, &mut index, "--of-one", &mut of_one)?,
                    _ => return Err(ENTERPRISE_HELP.into()),
                }
            }
            Ok(EnterpriseCommand::RegisterOrg(
                EnterpriseRegisterOrgOptions {
                    enterprise: enterprise.ok_or_else(|| ENTERPRISE_HELP.to_owned())?,
                    organization: organization.ok_or_else(|| ENTERPRISE_HELP.to_owned())?,
                    key: key.ok_or_else(|| ENTERPRISE_HELP.to_owned())?,
                    of_one,
                },
            ))
        }
        _ => Err(ENTERPRISE_HELP.into()),
    }
}
