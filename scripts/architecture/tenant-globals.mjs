import { withoutTestItems } from "./policy-engine.mjs"
import { maskRustNonCode } from "./rust-boundaries.mjs"

export const CELL_PACKAGE = "nessa-server"

export const SHARES = ["nothing", "numbers", "capacity", "cache"]

const fixed = (why) => ({ shares: "nothing", why })
const numbers = (why) => ({ shares: "numbers", why })
const capacity = (why) => ({ shares: "capacity", why })
const cache = (why) => ({ shares: "cache", why })

const TRACE_CALLSITE = fixed("a tracing callsite: the log line's fixed name and level")
const SKILL_CATALOG = fixed("the tool server's skill text, compiled in")

export const TENANT_GLOBALS = {
  "crates/nessa-auth/src/adapters/offer_policy/cedar/mod.rs": {
    POLICY: fixed("the offer policy and schema, compiled in"),
  },
  "crates/nessa-backup/src/infrastructure/bundle.rs": {
    ATTEMPT: numbers("names this process's staging directories apart"),
  },
  "crates/nessa-backup/src/infrastructure/quarantine.rs": {
    ATTEMPT: numbers("names this process's partial directories apart"),
    PARTIAL_GATE: capacity(
      "one partial directory is made at a time; a restore of one deployment can wait behind another's",
    ),
  },
  "crates/nessa-backup/src/infrastructure/snapshot_file.rs": {
    METHODS: fixed("the SQLite file method table"),
    NEXT_VFS: numbers("names this process's SQLite file systems apart"),
  },
  "crates/nessa-client-core/src/hosted/kept.rs": {
    HELD: capacity(
      "which sign-in origins have a writer in this process, keyed by origin; holds no token",
    ),
    RELEASED: capacity("wakes the waiters of HELD"),
  },
  "crates/nessa-client-core/src/read_only_sync/infrastructure/gateway/session.rs": {
    PATTERN: fixed("the subscription id pattern, compiled in"),
  },
  "crates/nessa-client-core/src/retained.rs": {
    INSTALLED_TUNNEL_SECRET: cache(
      "an environment process's own tunnel secret; nothing in a gateway or a cell calls install_tunnel_secret",
    ),
  },
  "crates/nessa-conversation/src/application/service/handoffs.rs": {
    NEXT_SEED: numbers("tells one fork seeding from another of the same request"),
  },
  "crates/nessa-conversation/src/domain/background_task/values.rs": {
    PATTERN: fixed("the background task id pattern, compiled in"),
  },
  "crates/nessa-conversation/src/infrastructure/directory_policy/cedar/mod.rs": {
    BASE: fixed("the directory policy and schema, compiled in"),
    RULE_SETS: cache(
      "the last validated rule set, handed back only for rules equal to the ones it was built from; deployments with different rules rebuild it in turn",
    ),
  },
  "crates/nessa-conversation/src/infrastructure/permission_rules/cedar/evaluator.rs": {
    BUNDLE: fixed("the permission policy bundle, compiled in"),
    RULE_SETS: cache(
      "the last validated rule set, handed back only for rules equal to the ones it was built from; deployments with different rules rebuild it in turn",
    ),
  },
  "crates/nessa-conversation/src/infrastructure/store/grant_database.rs": {
    UPGRADES: fixed("the grant file's upgrade steps, compiled in"),
  },
  "crates/nessa-conversation/src/infrastructure/store/share_grants.rs": {
    RELEASE_PAUSE: fixed(
      "built only with the test-support feature: per thread, where a test pauses a release",
    ),
  },
  "crates/nessa-conversation/src/limit_log.rs": {
    CALLSITE: TRACE_CALLSITE,
    META: TRACE_CALLSITE,
  },
  "crates/nessa-conversation/src/mcp_servers/conversation_tools.rs": {
    SKILLS: SKILL_CATALOG,
  },
  "crates/nessa-gateway/src/agents/infrastructure/agent_credentials.rs": {
    ITEMS: fixed("the agents' keychain item names, compiled in"),
  },
  "crates/nessa-gateway/src/cli/application/skills.rs": {
    CATALOG: fixed("the CLI's skill text, compiled in"),
  },
  "crates/nessa-gateway/src/cli/application/surface.rs": {
    CATALOG: fixed("the product surface catalog, compiled in"),
    VALIDATORS: fixed(
      "validators compiled from the surface catalog, keyed by method name; no request is kept",
    ),
  },
  "crates/nessa-gateway/src/core/exit_code.rs": {
    CODES: fixed("the exit code table, compiled in"),
  },
  "crates/nessa-gateway/src/core/local_timings.rs": {
    TEMPORARIES: numbers("names this process's temporary timing files apart"),
  },
  "crates/nessa-gateway/src/env/stage_port.rs": {
    PORTS: fixed("the stage port table, compiled in"),
  },
  "crates/nessa-gateway/src/product/passive_read/grants.rs": {
    PUBLISHED_PASSIVE_READ_GRANTS: fixed("a unit value: the mapping is in the code"),
  },
  "crates/nessa-gateway/src/product/socket.rs": {
    CALLSITE: TRACE_CALLSITE,
    META: TRACE_CALLSITE,
  },
  "crates/nessa-gateway/src/product/subscription/target.rs": {
    BYTES: fixed("the largest event envelope's size, computed from the event names"),
  },
  "crates/nessa-gateway/src/secrets/macos.rs": {
    kSecUseAuthenticationUIFail: fixed("a constant of the macOS Security framework"),
  },
  "crates/nessa-gateway/src/terminal/runtime.rs": {
    PREPARED: capacity(
      "the process's one pty runtime, staged before any thread starts; terminals of every deployment would run on it",
    ),
    UNPREPARED: fixed("why this process has no pty runtime, said once at start"),
  },
  "crates/nessa-sdk/src/application/agent_execution/hooks/invocation.rs": {
    PERMISSION_HOOK_THREADS: capacity(
      "the process's cap on permission hook threads; one deployment's stuck hooks take from every deployment's",
    ),
  },
  "crates/nessa-sdk/src/application/agent_execution/traces/store.rs": {
    EXPORTING: fixed(
      "per thread, the trace stores exporting right now, by address; empty between exports",
    ),
  },
  "crates/nessa-sdk/src/domain/agent_execution/permissions/value_objects/review_content.rs":
    {
      OPENED: numbers("orders reviews and questions by when they were opened"),
    },
  "crates/nessa-sdk/src/infrastructure/acp/permissions/workspace.rs": {
    RESOLVER_THREADS: capacity(
      "the process's cap on threads held by stuck file reads; one deployment's hung mount takes from every deployment's",
    ),
  },
  "crates/nessa-sdk/src/infrastructure/acp/sessions/binding.rs": {
    NEXT_LAUNCH_ID: numbers("numbers launches in diagnostics only"),
  },
  "crates/nessa-sdk/src/infrastructure/clock.rs": {
    ANCHOR: fixed("the process's start on both clocks"),
  },
  "crates/nessa-sdk/src/infrastructure/mcp/http.rs": {
    NEXT_LOCAL: numbers("names this process's MCP sessions apart locally"),
  },
  "crates/nessa-server/src/composition/agent_budgets.rs": {
    BUDGETS: fixed("the agent startup budgets, compiled in"),
  },
  "crates/nessa-server/src/composition/background_tools.rs": { SKILLS: SKILL_CATALOG },
  "crates/nessa-server/src/composition/github_tools.rs": { SKILLS: SKILL_CATALOG },
  "crates/nessa-server/src/composition/issue_tools.rs": { SKILLS: SKILL_CATALOG },
  "crates/nessa-server/src/composition/serving_restore.rs": {
    GATE: capacity(
      "one first fetch of a serving file at a time; one deployment's can wait behind another's",
    ),
  },
  "crates/nessa-server/src/composition/telemetry.rs": {
    STARTED: fixed(
      "the process's telemetry dispatcher; every span carries its own deployment",
    ),
  },
  "crates/nessa-ssh-forward/src/infrastructure/forward.rs": {
    NEXT_FORWARD: numbers("names this process's SSH forwards apart"),
  },
  "crates/nessa-telemetry/src/infrastructure/otel.rs": {
    NAMED: fixed(
      "per thread, the ids of the span being started; set and taken inside one call",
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

export function processStatics(source) {
  const code = withoutTestItems(maskRustNonCode(source))
  const found = []
  for (const match of code.matchAll(/(?<!['\w])static\s+(?:mut\s+)?([A-Za-z_]\w*)\s*:/g))
    found.push({
      name: match[1],
      line: code.slice(0, match.index).split("\n").length,
    })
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
    for (const { name, line } of processStatics(source)) {
      if (!seen.has(path)) seen.set(path, new Set())
      seen.get(path).add(name)
      if (!Object.hasOwn(listed, name))
        failures.push(`${path}:${line}: static ${name} lives for the process, and ${HOW}`)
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
