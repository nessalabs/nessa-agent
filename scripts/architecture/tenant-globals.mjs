import { withoutTestItems } from "./policy-engine.mjs"
import { maskRustNonCode } from "./rust-boundaries.mjs"

export const CELL_PACKAGE = "nessa-server"

export const SHARES = ["nothing", "numbers", "capacity", "cache"]

const entry = (shares) => (type, why) => ({ shares, type, why })
const fixed = entry("nothing")
const numbers = entry("numbers")
const capacity = entry("capacity")
const cache = entry("cache")

export const TENANT_GLOBALS = {
  "crates/nessa-agent-domain/src/agent_execution/executions/value_objects/message.rs": {
    MESSAGE_CLONES: numbers(
      "Cell<(usize, usize)>",
      "counts work for tests; only `test-support` builds compile it",
    ),
  },
  "crates/nessa-agent-ports/src/agent_execution/sessions/queue_validation.rs": {
    QUEUE_REPLAY_CALLS: numbers(
      "Cell<usize>",
      "counts work for tests; only `test-support` builds compile it",
    ),
  },
  "crates/nessa-agent-ports/src/agent_execution/sessions/retained.rs": {
    SNAPSHOT_ACCOUNTING_CALLS: numbers(
      "Cell<usize>",
      "counts work for tests; only `test-support` builds compile it",
    ),
  },
  "crates/nessa-agent-ports/src/agent_execution/sessions/validation.rs": {
    VALIDATION_CALLS: numbers(
      "Cell<(usize, usize)>",
      "counts work for tests; only `test-support` builds compile it",
    ),
  },
  "crates/nessa-agent-launch/src/vendors/claude.rs": {
    ADAPTER: fixed(
      "std::sync::LazyLock<super::ShippedAdapter>",
      "the shipped adapter's name and version, compiled in from its harness package",
    ),
  },
  "crates/nessa-agent-launch/src/vendors/codex.rs": {
    ADAPTER: fixed(
      "std::sync::LazyLock<super::ShippedAdapter>",
      "the shipped adapter's name and version, compiled in from its harness package",
    ),
  },
  "crates/nessa-auth/src/adapters/oidc/mod.rs": {
    COMPANY_SIGN_INS: fixed(
      "LazyLock<CompanySignIns>",
      "the issuer addresses Microsoft signs people in at, compiled in from protocol/defaults/company-sign-in.json",
    ),
  },
  "crates/nessa-backup/src/infrastructure/bundle.rs": {
    ATTEMPT: numbers("AtomicU64", "names this process's staging directories apart"),
  },
  "crates/nessa-backup/src/infrastructure/quarantine.rs": {
    ATTEMPT: numbers("AtomicU64", "names this process's partial directories apart"),
    PARTIAL_GATE: capacity(
      "Mutex<()>",
      "one partial directory is made at a time; a restore of one deployment can wait behind another's",
    ),
  },
  "crates/nessa-data/src/local/mod.rs": {
    STARTED: fixed("Once", "whether SQLite, one library for the process, has started"),
  },
  "crates/nessa-backup/src/infrastructure/snapshot_file.rs": {
    METHODS: fixed("ffi::sqlite3_io_methods", "the SQLite file method table"),
    NEXT_VFS: numbers("AtomicU64", "names this process's SQLite file systems apart"),
  },
  "crates/nessa-keychain/src/quiet/macos.rs": {
    DIALOGS: fixed(
      "RwLock<()>",
      "holds no data; macOS has one switch per process for keychain dialogs, so a call without them waits for calls that may show one",
    ),
  },
  "crates/nessa-sync-client/src/hosted/kept.rs": {
    HELD: capacity(
      "Mutex<Option<HashSet<String>>>",
      "which sign-in origins have a writer in this process, keyed by origin; holds no token",
    ),
    RELEASED: capacity("Condvar", "wakes the waiters of HELD"),
  },
  "crates/nessa-conversation/src/application/service/moving/handoffs.rs": {
    NEXT_SEED: numbers(
      "AtomicU64",
      "tells one fork seeding from another of the same request",
    ),
  },
  "crates/nessa-conversation/src/domain/background_task/values.rs": {
    PATTERN: fixed("OnceLock<Regex>", "the background task id pattern, compiled in"),
  },
  "crates/nessa-conversation-stores/src/infrastructure/directory_policy/cedar/mod.rs": {
    BASE: cache(
      "LazyLock<Result<DirectoryBundle, ()>>",
      "the directory policy and schema, compiled in, with the last validated rule set, handed back only for rules equal to the ones it was built from; deployments with different rules rebuild it in turn",
    ),
  },
  "crates/nessa-conversation-stores/src/infrastructure/browser_policy/cedar/evaluator.rs":
    {
      SHIPPED: cache(
        "LazyLock<Result<Arc<CedarBundle>, BrowserPolicyUnavailable>>",
        "the browser policy bundle, compiled in, shared across deployments",
      ),
    },
  "crates/nessa-conversation-stores/src/infrastructure/permission_rules/cedar/evaluator.rs":
    {
      SHIPPED: cache(
        "LazyLock<Result<Arc<Loaded>, PermissionRuleUnavailable>>",
        "the permission policy bundle, compiled in, with the last validated rule set, handed back only for rules equal to the ones it was built from; deployments with different rules rebuild it in turn",
      ),
    },
  "crates/nessa-conversation-stores/src/infrastructure/store/grant_database.rs": {
    UPGRADES: fixed("[Upgrade; 3]", "the grant file's upgrade steps, compiled in"),
  },
  "crates/nessa-conversation-stores/src/infrastructure/store/share_grants.rs": {
    RELEASE_PAUSE: fixed(
      "std::cell::Cell<Option<Arc<std::sync::Barrier>>>",
      "built only with the test-support feature: per thread, where a test pauses a release",
    ),
  },
  "crates/nessa-conversation/src/changes_wire/guide_shape.rs": {
    SCHEMA: fixed(
      "std::sync::OnceLock<Value>",
      "the sessions area product schema, assembled once from the protocol files compiled into the binary",
    ),
  },
  "crates/nessa-conversation/src/limit_log.rs": {
    CALLSITE: fixed(
      "tracing::callsite::DefaultCallsite",
      "a tracing callsite: the log line's fixed name and level",
    ),
    META: fixed(
      "tracing::Metadata<'static>",
      "a tracing callsite: the log line's fixed name and level",
    ),
  },
  "crates/nessa-agent-tools/src/conversation_tools.rs": {
    SKILLS: fixed(
      "OnceLock<nessa_agent_domain::mcp_skills::SkillCatalog>",
      "the tool server's skill text, compiled in",
    ),
  },
  "crates/nessa-enterprise/src/infrastructure/wire.rs": {
    SHAPES: fixed(
      "LazyLock<Shapes>",
      "the enterprise wire schema validators, compiled in from protocol/enterprise/v1.json",
    ),
  },
  "crates/nessa-eval-control/src/control.rs": {
    LIVE: fixed(
      "Mutex<Option<Arc<Live>>>",
      "the faults the eval world set for this process, written only by its one control reader; empty in every build without active",
    ),
    STATEMENTS: numbers("AtomicU64", "draws each slowed store statement's delay apart"),
  },
  "crates/nessa-gateway-machines/src/agents/infrastructure/agent_credentials.rs": {
    ITEMS: fixed(
      "LazyLock<CredentialItems>",
      "the agents' keychain item names, compiled in",
    ),
  },
  "crates/nessa-gateway-host/src/cli/application/skills.rs": {
    CATALOG: fixed("OnceLock<SkillCatalog>", "the CLI's skill text, compiled in"),
  },
  "crates/nessa-gateway-host/src/cli/application/surface.rs": {
    CATALOG: fixed("OnceLock<Catalog>", "the product surface catalog, compiled in"),
    VALIDATORS: fixed(
      "OnceLock<Mutex<HashMap<String, jsonschema::Validator>>>",
      "validators compiled from the surface catalog, keyed by method name; no request is kept",
    ),
  },
  "crates/nessa-gateway-host/src/core/exit_code.rs": {
    CODES: fixed("LazyLock<GatewayExitCodes>", "the exit code table, compiled in"),
  },
  "crates/nessa-gateway/src/core/local_timings.rs": {
    TEMPORARIES: numbers(
      "AtomicU64",
      "names this process's temporary timing files apart",
    ),
  },
  "crates/nessa-gateway-host/src/env/stage_port.rs": {
    PORTS: fixed("LazyLock<GatewayPorts>", "the stage port table, compiled in"),
  },
  "crates/nessa-gateway/src/providers/mcp.rs": {
    VALIDATORS: fixed(
      "std::sync::LazyLock<Option<Vec<(String, Validator)>>>",
      "the MCP provider contract's result schemas, compiled once from the protocol files built into the binary",
    ),
  },
  "crates/nessa-gateway/src/providers/mod.rs": {
    VALIDATORS: fixed(
      "std::sync::LazyLock<Option<Vec<(&str, Validator)>>>",
      "the provider wire schemas, compiled once from the protocol files built into the binary",
    ),
  },
  "crates/nessa-gateway/src/providers/slots.rs": {
    VALIDATOR: fixed(
      "std::sync::LazyLock<Option<Validator>>",
      "the provider contract's slotInput schema, compiled once from the protocol files built into the binary",
    ),
    PAGE: fixed(
      "std::sync::LazyLock<Option<Validator>>",
      "the product IssueSlotPage schema, compiled once from the protocol file built into the binary",
    ),
    CALL: fixed(
      "std::sync::LazyLock<Option<Validator>>",
      "the product IssuesCallSlotParams schema, compiled once from the protocol file built into the binary",
    ),
  },
  "crates/nessa-gateway/src/product/lent_tools/nessas.rs": {
    SIMULATOR: fixed(
      "LazyLock<Vec<LentTool>>",
      "the tools of Nessa's own simulator view, compiled in and never changed",
    ),
  },
  "crates/nessa-gateway/src/product/passive_read/grants.rs": {
    PUBLISHED_PASSIVE_READ_GRANTS: fixed(
      "PublishedPassiveReadGrants",
      "a unit value: the mapping is in the code",
    ),
  },
  "crates/nessa-gateway/src/product/schema.rs": {
    V1: fixed(
      "OnceLock<Value>",
      "the assembled product protocol schema, built once from the per-area protocol files compiled into the binary",
    ),
    MANIFEST: fixed(
      "OnceLock<Value>",
      "the assembled product protocol manifest, built once from the per-area protocol files compiled into the binary",
    ),
    SURFACE_CATALOG: fixed(
      "OnceLock<Value>",
      "the assembled product surface catalog, built once from the per-area protocol files compiled into the binary",
    ),
  },
  "crates/nessa-gateway/src/product/socket/sign_in.rs": {
    CALLSITE: fixed(
      "tracing::callsite::DefaultCallsite",
      "a tracing callsite: the log line's fixed name and level",
    ),
    META: fixed(
      "tracing::Metadata<'static>",
      "a tracing callsite: the log line's fixed name and level",
    ),
  },
  "crates/nessa-gateway/src/product/following/outlet.rs": {
    BYTES: fixed(
      "OnceLock<usize>",
      "the largest event envelope's size, computed from the event names",
    ),
  },
  "crates/nessa-keychain/src/macos.rs": {
    kSecUseAuthenticationUIFail: fixed(
      "CFStringRef",
      "a constant of the macOS Security framework",
    ),
  },
  "crates/nessa-gateway-desk/src/bin/terminal-helper-stub.rs": {
    ONCE: fixed(
      "std::sync::atomic::AtomicBool",
      "the helper stub drops one socket once per process; the stub is a test double and holds no deployment",
    ),
  },
  "crates/nessa-gateway-desk/src/terminal/lane.rs": {
    ON_LANE: fixed(
      "Cell<bool>",
      "per thread, whether this thread is the one terminal lane",
    ),
    READER: fixed("Cell<bool>", "per thread, whether this thread is the helper reader"),
    DEFER: fixed(
      "RefCell<VecDeque<Job>>",
      "per thread, jobs the lane deferred while it was already running an input; emptied before that input ends",
    ),
  },
  "crates/nessa-placement/src/infrastructure/schema.rs": {
    SCHEMA: fixed("OnceLock<Schema>", "the router wire schema, compiled in"),
  },
  "crates/nessa-agent-engine/src/agent_execution/hooks/invocation.rs": {
    PERMISSION_HOOK_THREADS: capacity(
      "AtomicUsize",
      "the process's cap on permission hook threads; one deployment's stuck hooks take from every deployment's",
    ),
  },
  "crates/nessa-agent-ports/src/agent_execution/traces/store.rs": {
    EXPORTING: fixed(
      "RefCell<Vec<usize>>",
      "per thread, the trace stores exporting right now, by address; empty between exports",
    ),
  },
  "crates/nessa-agent-domain/src/agent_execution/permissions/value_objects/review_content.rs":
    {
      OPENED: numbers(
        "AtomicU64",
        "orders reviews and questions by when they were opened",
      ),
    },
  "crates/nessa-acp/src/permissions/workspace.rs": {
    RESOLVER_THREADS: capacity(
      "Semaphore",
      "the process's cap on threads held by stuck file reads; one deployment's hung mount takes from every deployment's",
    ),
  },
  "crates/nessa-acp/src/vendors/antigravity/usage.rs": {
    IN_FLIGHT: cache(
      "LazyLock<Mutex<HashMap<Command, Read>>>",
      "agy usage reads in flight, keyed by the whole command (program, arguments, environment); deployments share a read only when they would run the same command, so each gets the answer its own read would have; nothing is kept once it settles",
    ),
  },
  "crates/nessa-acp/src/sessions/binding.rs": {
    NEXT_LAUNCH_ID: numbers("AtomicU64", "numbers launches in diagnostics only"),
  },
  "crates/nessa-agent-ports/src/clock.rs": {
    ANCHOR: fixed(
      "OnceLock<(std::time::Instant, u64)>",
      "the process's start on both clocks",
    ),
  },
  "crates/nessa-processes/src/jobs.rs": {
    JOBS: capacity(
      "Mutex<BTreeMap<(u32, u64), OwnedHandle>>",
      "the Windows job of each agent process this gateway started, looked up only by the process id and start its own lease recorded",
    ),
  },
  "crates/nessa-processes/src/hold.rs": {
    HELD_SPAWNS: capacity(
      "std::sync::Mutex<()>",
      "one held agent start at a time, so no held child inherits another's release pipe; a start of one deployment can wait behind another's for at most a fork and exec",
    ),
  },
  "crates/nessa-mcp-client/src/http.rs": {
    NEXT_LOCAL: numbers("AtomicU64", "names this process's MCP sessions apart locally"),
  },
  "crates/nessa-server/src/composition/agent_budgets.rs": {
    BUDGETS: fixed("LazyLock<Budgets>", "the agent startup budgets, compiled in"),
  },
  "crates/nessa-server/src/composition/background_tools.rs": {
    SKILLS: fixed(
      "std::sync::OnceLock<nessa_sdk::mcp_skills::SkillCatalog>",
      "the tool server's skill text, compiled in",
    ),
  },
  "crates/nessa-server/src/composition/github_tools.rs": {
    SKILLS: fixed(
      "std::sync::OnceLock<nessa_sdk::mcp_skills::SkillCatalog>",
      "the tool server's skill text, compiled in",
    ),
  },
  "crates/nessa-server/src/composition/issue_tools.rs": {
    SKILLS: fixed(
      "OnceLock<nessa_sdk::mcp_skills::SkillCatalog>",
      "the tool server's skill text, compiled in",
    ),
  },
  "crates/nessa-server-backup/src/serving_restore.rs": {
    GATE: capacity(
      "Mutex<()>",
      "one first fetch of a serving file at a time; one deployment's can wait behind another's",
    ),
  },
  "crates/nessa-server/src/composition/telemetry.rs": {
    STARTED: fixed(
      "OnceLock<Telemetry>",
      "the process's telemetry dispatcher; every span carries its own deployment",
    ),
  },
  "crates/nessa-ssh-forward/src/infrastructure/forward.rs": {
    NEXT_FORWARD: numbers("AtomicU64", "names this process's SSH forwards apart"),
  },
  "crates/nessa-telemetry/src/application/run.rs": {
    RUN: fixed(
      "Run",
      "per task, the run of the work under way; set by whoever carries it and gone with it",
    ),
    BACKGROUND: fixed(
      "&'static str",
      "per task, the name of the background work under way; a word of the program",
    ),
    PROCESS: fixed(
      "OnceLock<Runs>",
      "who hears error lines, panics and work without a run; the same dispatcher as STARTED, set once and never read for what a deployment did",
    ),
  },
  "crates/nessa-telemetry/src/testing.rs": {
    PROCESS: fixed(
      "OnceLock<Told>",
      "built only with the test-support feature: what a test's own work told",
    ),
  },
  "crates/nessa-telemetry/src/infrastructure/otel.rs": {
    NAMED: fixed(
      "Cell<Option<(TraceId, SpanId)>>",
      "per thread, the ids of the span being started; set and taken inside one call",
    ),
  },
  "crates/nessa-timer/src/clock/sim.rs": {
    OFFSETS: fixed(
      "LazyLock<watch::Sender<Offsets>>",
      "the sim clock's warp offsets, one clock per process as the real clock is; only the eval control reader moves them, and only an eval build has them",
    ),
    JITTER: fixed(
      "Mutex<Option<Jitter>>",
      "the eval world's seeded sleep stretch for the whole process; eval builds only",
    ),
    DRAWS: numbers("AtomicU64", "draws each sim sleep's stretch apart"),
  },
  "crates/nessa-types/src/agents/standard.rs": {
    INTERNED: cache(
      "Mutex<Vec<Interned>>",
      "one immutable descriptor per distinct catalog agent entry, keyed by the whole entry; a deployment reads back only the descriptor of an entry its own catalog holds, at most MAX_DESCRIPTORS",
    ),
  },
}

export function linkedPackages(packages, from = CELL_PACKAGE) {
  const byName = new Map(packages.map((each) => [each.name, each]))
  const linked = new Set()
  const queue = [from]
  while (queue.length) {
    const name = queue.shift()
    if (linked.has(name) || !byName.has(name)) continue
    linked.add(name)
    for (const dependency of byName.get(name).dependencies)
      if (dependency.kind === null || dependency.kind === undefined)
        queue.push(dependency.name)
  }
  return linked
}

function declaredType(code, from) {
  let depth = 0
  let at = from
  for (; at < code.length; at += 1) {
    const char = code[at]
    if ("([{<".includes(char)) depth += 1
    else if (")]}".includes(char) || (char === ">" && code[at - 1] !== "-")) depth -= 1
    else if (depth === 0 && (char === "=" || char === ";")) break
  }
  return code.slice(from, at).replace(/\s+/g, " ").trim()
}

const KEYWORD = /(?<!['#\p{L}\p{N}_])static(?![\p{L}\p{N}_])/gu
const DECLARED = /\s+(?:(?:mut|ref)\s+)?(?:r#)?([\p{L}_][\p{L}\p{N}_]*)\s*:/uy

export function processStatics(source) {
  const code = withoutTestItems(maskRustNonCode(source))
  const found = []
  for (const keyword of code.matchAll(KEYWORD)) {
    const line = code.slice(0, keyword.index).split("\n").length
    DECLARED.lastIndex = keyword.index + keyword[0].length
    const declared = DECLARED.exec(code)
    if (declared)
      found.push({
        name: declared[1],
        type: declaredType(code, DECLARED.lastIndex),
        line,
      })
    else found.push({ unread: true, line })
  }
  return found
}

const HOW =
  "every deployment of a cell shares it: hold the state in the deployment's runtime, or list it in scripts/architecture/tenant-globals.mjs with what deployments share through it and why that is safe"

export function tenantGlobalFailures(
  rustSources,
  { roots, tests = new Set(), allowed = TENANT_GLOBALS } = {},
) {
  const failures = []
  const inCell = (path) => roots.some((root) => path.startsWith(`${root}/`))
  const seen = new Map()
  for (const [path, source] of rustSources) {
    if (!inCell(path) || tests.has(path)) continue
    const listed = allowed[path] ?? {}
    const here = new Set()
    seen.set(path, here)
    for (const { name, type, line, unread } of processStatics(source)) {
      if (unread) {
        failures.push(
          `${path}:${line}: the keyword static here is not a declaration this check can read: write it as static NAME: Type, so it can be listed`,
        )
        continue
      }
      const entry = Object.hasOwn(listed, name) ? listed[name] : undefined
      if (here.has(name))
        failures.push(
          `${path}:${line}: a second static ${name} in this file: one entry cannot speak for two statics, so give this one a name of its own`,
        )
      else if (entry === undefined)
        failures.push(`${path}:${line}: static ${name} lives for the process, and ${HOW}`)
      else if (entry?.type !== type)
        failures.push(
          `${path}:${line}: static ${name} is a ${type}, and scripts/architecture/tenant-globals.mjs lists it as a ${entry?.type}: look at what deployments share through it now, then bring the entry up to date`,
        )
      here.add(name)
    }
  }
  for (const [path, names] of Object.entries(allowed))
    for (const [name, entry] of Object.entries(names)) {
      if (!seen.get(path)?.has(name))
        failures.push(
          `scripts/architecture/tenant-globals.mjs lists static ${name} in ${path}, which is not there: remove the entry`,
        )
      if (!SHARES.includes(entry?.shares) || !entry?.why?.trim())
        failures.push(
          `scripts/architecture/tenant-globals.mjs: static ${name} in ${path} needs shares (${SHARES.join(", ")}) and a why`,
        )
    }
  return failures
}
