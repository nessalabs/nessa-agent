//! Env var names, default values, and build-time version for [`super::environment`].

/// Process environment variable names (`NESSA_*`).
pub mod key {
    pub const DATA_DIR: &str = "NESSA_DATA_DIR";
    pub const INSTANCE: &str = "NESSA_INSTANCE";
    pub const HOME: &str = "HOME";
    pub const UPTIME_BACKEND: &str = "NESSA_UPTIME_BACKEND";
    pub const UPTIME_FIXED_MS: &str = "NESSA_UPTIME_FIXED_MS";
    pub const STAGE: &str = "NESSA_STAGE";
    pub const HOST: &str = "NESSA_HOST";
    pub const PUBLIC_ORIGIN: &str = "NESSA_PUBLIC_ORIGIN";
    pub const PORT: &str = "NESSA_PORT";
    pub const SOCKET_DIR: &str = "NESSA_SOCKET_DIR";
    /// The launchd service generation the desktop host registered a managed
    /// gateway under. Set only in that plist, so its presence is what tells a
    /// process it is the desktop's background service rather than a hand-run one.
    pub const SERVICE_GENERATION: &str = "NESSA_SERVICE_GENERATION";
    /// A shared deployment's database (ADR 1705). Set, the gateway is one
    /// replica of that deployment: it waits for the deployment lease instead
    /// of the namespace lock, and keeps its records there.
    pub const DEPLOYMENT_DATABASE_URL: &str = "NESSA_DEPLOYMENT_DATABASE_URL";
    /// Which organization deployment the database holds; required with it.
    pub const DEPLOYMENT_ID: &str = "NESSA_DEPLOYMENT_ID";
    /// This replica's slot in the deployment; required with the database.
    pub const REPLICA_SLOT: &str = "NESSA_REPLICA_SLOT";
    /// How long a lease grant lasts, in milliseconds (default 10 000).
    pub const LEASE_TTL_MS: &str = "NESSA_LEASE_TTL_MS";
    /// A hosted organization gateway's identity provider (ADR 1705). Set,
    /// people sign in with identity tokens from this exact issuer.
    pub const IDENTITY_ISSUER: &str = "NESSA_IDENTITY_ISSUER";
    /// `oidc` (default) or `workos`.
    pub const IDENTITY_PROVIDER: &str = "NESSA_IDENTITY_PROVIDER";
    /// The OAuth client id clients sign in with.
    pub const IDENTITY_CLIENT_ID: &str = "NESSA_IDENTITY_CLIENT_ID";
    /// The provider's id of this deployment's organization.
    pub const IDENTITY_ORGANIZATION: &str = "NESSA_IDENTITY_ORGANIZATION";
    /// The role value that means admin (default `admin`).
    pub const IDENTITY_ADMIN_ROLE: &str = "NESSA_IDENTITY_ADMIN_ROLE";
    /// Plain OIDC: the claim naming the organization (default `org_id`).
    pub const IDENTITY_ORGANIZATION_CLAIM: &str = "NESSA_IDENTITY_ORGANIZATION_CLAIM";
    /// Plain OIDC: the claim naming the role (default `role`).
    pub const IDENTITY_ROLE_CLAIM: &str = "NESSA_IDENTITY_ROLE_CLAIM";
    /// WorkOS: the API base URL (default `https://api.workos.com`).
    pub const IDENTITY_API_URL: &str = "NESSA_IDENTITY_API_URL";
    /// WorkOS: the API key the directory feed reads with.
    pub const IDENTITY_API_KEY: &str = "NESSA_IDENTITY_API_KEY";
    /// WorkOS: the `aud` its access tokens carry: the environment's client id,
    /// or the resource the application asks for.
    pub const IDENTITY_TOKEN_AUDIENCE: &str = "NESSA_IDENTITY_TOKEN_AUDIENCE";
    /// Where this replica accepts sockets its peers relay to it while it leads
    /// (default `127.0.0.1:0`).
    pub const RELAY_LISTEN: &str = "NESSA_RELAY_LISTEN";
    /// The address peers dial to relay to this replica (default: the address
    /// the relay listener bound).
    pub const RELAY_ADDRESS: &str = "NESSA_RELAY_ADDRESS";
    /// The directory holding this replica's workload certificate (`cert.pem`),
    /// its key (`key.pem`) and the deployment's trust roots (`ca.pem`);
    /// required with the database. Read again for every relayed socket.
    pub const WORKLOAD_IDENTITY_DIR: &str = "NESSA_WORKLOAD_IDENTITY_DIR";
    /// Where every chat's turns run, each in its own org sandbox:
    /// `local-process`, only with `NESSA_STAGE=ci` (`fly` is refused by this
    /// build). Unset, chats run on this machine.
    pub const SANDBOX_PROVIDER: &str = "NESSA_SANDBOX_PROVIDER";
    /// The runner executable a `local-process` sandbox starts; required with it.
    pub const SANDBOX_RUNNER: &str = "NESSA_SANDBOX_RUNNER";
    /// Where a sandbox's runner reaches the model egress's workload listener:
    /// `https://host:port`. The egress answers there as
    /// `egress.<deployment>.nessa.internal`, whatever the host. Unset, a
    /// sandboxed turn reaches no model.
    pub const MODEL_EGRESS_URL: &str = "NESSA_MODEL_EGRESS_URL";
    /// How long a `local-process` sandbox stays awake with no turn, in
    /// milliseconds. Unset, the built-in window.
    pub const SANDBOX_IDLE_SLEEP_MS: &str = "NESSA_SANDBOX_IDLE_SLEEP_MS";
    /// How long a `local-process` wake may take before it is given up, in
    /// milliseconds. Unset, the built-in budget.
    pub const SANDBOX_WAKE_MS: &str = "NESSA_SANDBOX_WAKE_MS";
    /// How long a `local-process` runner may stay silent before its sandbox
    /// is counted lost, in milliseconds. Unset, the built-in budget.
    pub const SANDBOX_LOST_RUNNER_MS: &str = "NESSA_SANDBOX_LOST_RUNNER_MS";
    /// How often orphaned `local-process` instances are swept, in
    /// milliseconds. Unset, the built-in interval.
    pub const SANDBOX_SWEEP_MS: &str = "NESSA_SANDBOX_SWEEP_MS";
    /// The `ws://` address a `local-process` runner dials, when runners
    /// reach the leader through something in front of it. Unset, this
    /// server's own listening address.
    pub const SANDBOX_RUNNER_URL: &str = "NESSA_SANDBOX_RUNNER_URL";
}

/// Fallback values when a var is unset.
///
/// The port is not here: it depends on the stage, and its one table lives in
/// `protocol/defaults/gateway-ports.json` behind [`super::stage_port`].
pub mod default {
    pub const HOST: &str = "127.0.0.1";
}
