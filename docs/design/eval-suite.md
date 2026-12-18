# Evaluation suite

Every e2e-like check of Nessa lives in one place, `verification/eval/`, behind
one API. This page is the contract every later piece of work builds on: the
folder layout, the API, the capability names, the receipt format, the control
interfaces for the clock, the mock agents and faults, the census of what the
suite must own, and the list of old test places that are deleted as each area
moves in.

The plan and its review log are in the project's eval-suite plan. The models
behind the world and the clock are the state pages
[Eval world](../state/services/tooling/eval-world.md) and
[Sim clock](../state/services/tooling/sim-clock.md).

## Two rules from Saurav

- **One central place, the old places are deleted** (2026-12-07). Every
  e2e-like test ends up under `verification/eval/`. Nothing new is added to an
  old place (an architecture check refuses it), and an area's old files are
  deleted in the same pull request that moves the area in.
- **No merge order** (2026-12-07). This contract carries every seam. After it,
  any piece of work can merge in any order: a check that needs something not
  built yet reports it as not reached, by name, and never fails.

"Not built yet" is the only not reached that is green. A capability a tier
must have and does not is a failure ([tier floors](#cijson)); a change the
PR tier cannot place reaches every area ([`reach.json`](#reachjson)); an old
place leaves only with a receipt naming what replaces it
([deletion receipts](#deletion-receipts)).

Until the repository ships both `agent.mock` and `world.window.chromium`, a
feature whose check cannot run yet may still add its step as a new
`verification/desktop/scripts/stress-steps/<kind>.mjs`, or an enterprise chaos
action as a new `verification/desktop/scripts/chaos-actions/<name>.mjs`, listed
in its area's `old-places.json` and `legacy.json`, so gate 19 is met by a check
that runs. How to write one is in
[Old steps and chaos actions](../../CODING_STANDARDS.md#old-steps-and-chaos-actions-during-the-transition).
`scripts/architecture/eval-old-places.mjs` decides "ships" from the
repository, not from an install: `world.window.chromium` when its registry
entry has a provider, and `agent.mock` when `verification/eval/package.json`
pins mock-agents at or after the seam commit (`SEAM_COMMIT`, mock-agents#5)
and `AGENT_HANDLES` is on. The pin bump and E4's flag can land in either
order; the transition ends with the second. Then the check refuses new steps
and actions there.

## Layout

```
verification/eval/
  src/              the core: api.ts, the world, the runner, receipts
  census/           scripts that print the census tables; old-places.json for the shared pieces
  fixtures/         receipt samples for spec-test
  legacy/           the bridge that runs old runners (deleted last)
  turns/            area A1
  enterprise/       area A2
  issues/           area A3
  desktop/          area A4
  clock-clean/      one empty file per crate whose time goes only through nessa_timer, named after the crate (a test holds it to the scanner)
```

`src/layout.ts` owns the area, phase, tier and legacy-field names, the legacy
kinds and suites, the old runner paths, `CLOCK_CLEAN`, `LEGACY_JUNIT` and
`bridgePresent`; everything else imports them.

Each area folder holds:

| Path | What |
|---|---|
| `stories/*.ts` | one file per check: its default export is a story or a model run, naming its rules and scenarios |
| `actions/*.ts` | model-run actions, one per file |
| `invariants/*.ts` | invariants and their oracle controls, one per file |
| `reach.json` | what a diff must touch for this area's PR checks to run |
| `ci.json` | which checks run in which tier, with a minutes budget |
| `legacy.json` | the old steps and checks the bridge still runs for this area |
| `old-places.json` | the old files this area deletes when it moves them in |

An area thread edits only its own folder. The core in `src/` changes only
behind the signatures in `src/api.ts`.

| Area | Folder | Covers |
|---|---|---|
| A1 | `turns/` | turn kinds, agents, agent accounts, models, steer and queue, stop and restart, fork and resume, threads and swarms, usage limits |
| A2 | `enterprise/` | organizations, hosted gateway, leader and replicas, egress, model accounts, budgets and usage, sandboxes, cells, teams, groups, shares, peers, profiles, connectors, guests |
| A3 | `issues/` | issues, projects, decisions tied to issues |
| A4 | `desktop/` | window core and places, apps, MCP servers, GitHub and webhooks, devices, phone pairing, cloud box, remote hosts, onboarding, upgrade, backup and restore, terminals, voice, browser tabs, performance |

### `reach.json`

```json
{
  "area": "turns",
  "crates": ["nessa-conversation", "nessa-sdk"],
  "paths": ["src/desktop/chat/**", "scripts/mcp-test-server/**"]
}
```

The PR tier (`run.ts --changed-from <base>`) runs an area's checks when a
changed file is in a crate that `crates` lists, or in a crate one of them
depends on (the dependency graph `scripts/ci-plan.mjs` reads); when it is under
a `paths` folder (`folder/**`) or is a listed file; or when it is in the area's
own folder. A workspace member counts as listed when an area names it in
`crates` or its folder is under one of the area's `paths`.

Selection fails closed, like `scripts/ci-plan.mjs`: what it cannot place
reaches every area.

- A change to the suite's core (`verification/eval/` outside the area folders),
  `Cargo.lock`, a `Cargo.toml` or `rust-toolchain.toml` reaches every area.
- A changed crate reaches every area when some crate that uses it, at the end
  of the chain (nothing uses that one in turn), is one no area lists. Every
  world starts `nessa-server`, which no area lists, so a change to nearly any
  crate the gateway links reaches every area; a crate only listed crates use
  reaches just their areas.
- A changed file in no crate, no area's `paths` and no area folder reaches
  every area (`src/conversation/`, `protocol/`, `pnpm-lock.yaml`,
  `.github/`, `scripts/`), unless it is a record nothing runs: Markdown that
  `scripts/documentation-only.mjs` calls inert, or a file under `design/` or
  `docs/reviews/` (`NOTHING` in `src/reach.ts`). The rest of `docs/` is not
  on that list, because product code embeds files from it.

An area not reached is reported as `not reached: area not changed`, never
left out. Each area owns its file, so no shared map is edited, and a test holds
every listed crate and path to the tree.

### `ci.json`

```json
{
  "area": "turns",
  "budgetMinutes": { "pr": 8, "merge": 15, "full": 40, "chaos": 60, "nightly": 60, "perf": 20 },
  "checkMinutes": { "pr": 2, "merge": 5, "full": 5, "chaos": 20, "nightly": 20, "perf": 5 },
  "tiers": {
    "pr": { "profile": "quiet", "only": ["stories"], "requires": ["world.local", "records.read"] },
    "merge": { "profile": "default" },
    "full": { "profile": "default", "engines": ["chromium", "webkit"], "shards": 2 },
    "chaos": { "profile": "brutal", "only": ["modelRuns"] }
  }
}
```

**Tier floors.** `requires` lists the capabilities a tier must have; it
defaults to none, and `src/tiers.ts` refuses a name the registry does not
have. A required capability that is absent fails the run by name, where any
other absent capability is a green not reached. So a build step renamed, a
provider that fails to resolve, or a profile built differently is red, not
quietly skipped.

**First run.** When a capability ships, its shipper's pull request adds it to
the floors of the tiers that should have it, and runs the checks it turns on.
A check that has never passed on `main` may then fail; the shipper fixes it,
or opens an issue for the owning area and leaves the capability off that
area's floor, before merging.

**Triggers.** `.github/workflows/eval.yml` owns which trigger runs which tier,
in one table in its `plan` job; `tiers.test.ts` holds it to every tier a
`ci.json` declares and every schedule the workflow lists.

| Tier | Runs on |
|---|---|
| `pr` | every `local-auth.yml` run (pull requests, the merge queue, pushes to `main`, its six-hourly schedule), in its `conversation-checks` job |
| `merge` | every push to `main` |
| `full` | every six hours |
| `nightly`, `chaos` | nightly; `chaos` runs the brutal profile |
| `perf` | weekly, and on demand |

Any tier also runs on demand (`workflow_dispatch`). `eval.yml` lists
`verification/eval/*/ci.json` by glob through `src/tiers.ts` and builds its
matrix from them, so adding an area or changing its tiers edits no workflow.

**One world setup.** `.github/actions/eval-world` is the shared setup: the
toolchain, the Rust cache, Node, the pnpm install, and the gateway built with
`nessa-server/terminals` and `nessa-mcp`. Every tier in `eval.yml` and the
`pr` tier in `local-auth.yml` use it, so a check meets the same gateway
everywhere, and a phase whose capability needs a build, a browser or a
service adds it there once.

The `pr` tier runs with `--changed-from` on pull requests and every area on
pushes; its step bound is
the sum of the areas' `pr` budgets plus `EVAL_HEADROOM_MINUTES`, held by
`tiers.test.ts`. Past its budget an area starts no more checks and the rest
fail as over budget, and a check still running when the area's budget runs out
is stopped and fails as over budget: its `CheckContext.abort` signal fires, a
model run takes no further step, a story passes the signal to what it waits on,
and its world is torn down. A check also stops at its own limit,
`checkMinutes` for the tier (required for each tier, no longer than the
budget), and fails as over its time. So one check that waits forever fails
alone, and the area's next check still runs, instead of spending the whole
budget and leaving every check after it over budget. `junit.xml` and
`results.json` are rewritten after every check, so a step stopped by its
timeout keeps the receipts of what finished. `eval.yml` passes each leg's `--engine` and `--profile`,
and bounds the step at the budget plus the same headroom.

### `legacy.json`

```json
{
  "area": "turns",
  "stress": ["reply", "steer"],
  "stressArgs": { "refused-access": ["--accessScenario", "ask-only"] },
  "nested": ["signInRefusal"],
  "placeholders": [],
  "pair": [],
  "checks": ["verification/desktop/scripts/turn-outcomes.mjs"],
  "chaos": ["conversation"],
  "chaosActions": []
}
```

`stressArgs` are the extra flags a step needs, `nested` are steps that run
only inside another step, `placeholders` are the "not built" stubs, and
`chaosActions` are the enterprise chaos actions the store-contract job runs
(which needs `"chaos": ["enterprise"]`). Every step file in `stress-steps/` is
named in exactly one `legacy.json`, and every entry names an existing old
place of the same area. Run the bridge with
`node verification/eval/legacy/run.ts --area <area>|all [--tier t]`.

The bridge in `legacy/` is the local entry point: it runs these through the
old runners and reports each as a `LEGACY` case. CI does not go through the
bridge; its workflows run the same listed runners directly, and
`scripts/architecture/eval-old-places.mjs` refuses a workflow line that runs
an old check, the scripted runner's checks or a chaos runner (directly or
through a `pnpm` script) that no `legacy.json` lists. `run-all.mjs` reads its checks
and their order from each `legacy.json`'s `runAll` field. An area pull request
that moves a step in deletes the old file, its entry and the workflow lines
that run it in the same change. The pull request that empties the last
area list also deletes the bridge and every shared (`final`) old place, so no
separate cleanup waits on the last area: the architecture check fails while
every area list is empty and a `final` entry or the bridge remains. Once the
bridge is gone, every `legacy.json` must be empty.

## API

The types are in `verification/eval/src/api.ts`; this is their shape.

```ts
const world = await World.start({
  needs: ["world.local", "agent.mock", "world.window.chromium"],
  gateway: gateway.local(),
  agents: { claude: mock.claude() },
  people: { owner: person() },
  clock: clock.real(),
  chaos: chaos.quiet(),
})
```

- **Capabilities, not order.** A check lists the capabilities it needs. The
  runner compares them with the registry (`src/capabilities.ts`); a missing one
  makes the check "not reached" with the capability named. Not reached is a
  JUnit `skipped`, never a failure.
- **One owner of every process.** Every process the world starts keeps its
  files under one per-world root. The world starts every process it uses and
  ends them by the [Eval world](../state/services/tooling/eval-world.md) rules:
  dependents stop first, a stop that hangs is killed hard, a whole stop that
  outlasts its limit (for each round of the dependency order, the longest
  stop grace in it plus the kill wait; `STOP_GRACE_MS` and
  `STOP_KILL_WAIT_MS` in `src/gateway-env.ts`) kills every process at once and fails the world, the process group is
  killed and a sweep finds what escaped it, by its environment tag or by a
  command line or working directory under the world root (agents and MCP
  servers start with a cleared environment, so the tag alone misses them), a crash nobody
  asked for fails the run, a death during start ends the run as "could not
  start", and a process found alive at the end fails the run even after it is
  cleaned up. The legacy bridge gives each old runner its own root and sets
  `TMPDIR` to it, so a gateway an old runner starts with a cleared environment
  is still found by the sweep. A process the product keeps on purpose past
  its parent and records (the gateway's terminal helper, under a `kept`
  folder in the gateway directory) is ended with that parent when the world
  stops, through the spec's `leaves()`, and is not a leak; a restart leaves it.
- **Exits.** After the world asks a process to stop, an exit by a signal the
  world sent, or with status 0, is planned. A process may also name exit codes
  that are its own planned stop: a replica that loses the deployment lease
  exits 75. That exit is planned once the world is checking and the world has
  cut that replica's store link or paused it. The same exit during start, or
  from a replica whose link is open and that was never paused, fails the run.
  `world.faults.exited(process, abort)` answers a process's last exit, or its
  next one if it is running, with whether it was planned. Any other exit fails the run,
  including a non-zero exit after SIGTERM. Processes start only through
  `src/process.ts`, and the core reads time only through `src/time.ts`.
- **Postgres and a pair.** `gateway.postgres()` is one replica whose
  event-stream fence, catalog and feed live in the Postgres named by
  `NESSA_EVAL_POSTGRES_URL` or `NESSA_STRESS_POSTGRES_URL`. Postgres is a CI
  service, not a process the world starts. Its variant name is `postgres`.
  Before a replica starts, `nessa auth init --local` runs against that same
  database, with the fake key service already up, so the owner exists in the
  registry the replica opens. `gateway.pair()` is two replicas on that
  database. The pair is ready, and
  the check starts, only once the deployment's lease row is held and names
  the one replica whose log says it leads. The pair serves two records:
  `deployment.lease` (`{epoch, slot, held}`, read with `psql` from the
  deployment's own `deployment_lease` row, the fact the product fences by)
  and `pair.replicas` (each replica's `process`, the `role` its own log last
  states, and `serving`, whether its `/health` answers). A person's client on
  one replica is `person.client({ replica: slot })`; it is not reached in a
  world of one gateway. `world.faults.pause(process)` stops a process group
  (SIGSTOP) and `resume` wakes it. A paused lease holder counts as having
  lost its lease, so `resume` refuses it until the lease row has moved past
  the epoch read at the pause; a paused standby resumes freely. That rule is
  the pair harness's (`PreparedHarness.pausing`); the world only asks it.
  Each replica reaches
  Postgres through a store link the world owns (`link-<slot>`).
  `fault.partition` kills that link. The cut replica loses the lease and stops
  itself, and the replica whose link is still open takes the lead. These
  capabilities are present only when the URL is set and the gateway,
  `nessa-fake-kms`, `openssl` and `psql` are available. Otherwise the check is
  not reached. A core test that prepares a pair follows that absence for the
  gateway, the fake key service and openssl, and supplies its own URL, so a
  missing one skips the test. The job that runs those tests builds the
  gateway binary and the fake key service first, and that runner has openssl,
  so the tests run. The skip is the fallback when one of them is still absent.
- **Hosted gateway.** `gateway.hosted()` starts an in-process fake OIDC/WorkOS
  identity provider (`src/hosted-oidc.ts`) before starting the gateway with
  `NESSA_IDENTITY_*` pointing at it, and closes the provider only after the
  gateway has stopped ([Eval hosted](../state/services/tooling/eval-hosted.md)).
  It serves two additional records beside `gateway.health`: `hosted.identity`
  (`GET /.well-known/nessa-identity`) and `hosted.directory` (the provider's
  active memberships and poll counts). Non-owner people (`admin` or `member`)
  are added to the provider's directory, synced by the gateway, and signed in
  through `@nessa/client`'s `HostedSignIn` PKCE flow before the check starts.
- **Enterprise authority.** `enterprise({ secondOrg, maxAgeMs })` from
  `src/enterprise.ts` is a local gateway plus the enterprise authority
  stand-in (process `enterprise-authority`, binary `nessa-enterprise-eval`,
  built by `cargo build -p nessa-enterprise --features eval --bins` or named by
  `NESSA_ENTERPRISE_EVAL`), and with `secondOrg` a second local gateway with
  its own owner (process `second-org`). The authority is ready once its
  control port answers and its two organizations have joined the served
  enterprise. It serves `enterprise.authority` (each enterprise's revision,
  organizations and audit outcomes, with the authority's boot id and refusal
  codes) and `enterprise.answers` (every call the check made and what came
  back, `unreachable` when nothing did). `enterpriseOf(world)` is the handle:
  calls, `authorityDown`/`authorityUp` (the world's pause and resume),
  `storeUnavailable`, `issueStaleViews`, `race(writers)` and `calm()`. The
  organizations it founds are its own until E2 links the world's gateways
  ([contracts §10](enterprise-layer/contracts.md)). It needs
  `enterprise.authority`.
- **People.** `person({ role })` names a person: `owner`, `admin` or
  `member`. E4 changed this signature from E0's `person({ admin })`, because
  a world needs to name its one owner; `Person` carries `role` only. A world has exactly one owner, signed in with the gateway's owner
  token; an admin other than the owner exists only on a hosted gateway, so a
  check that names one needs `world.hosted` and `gateway.hosted()`; a world that names no people has `{ owner }`. When a check names its
  people, the world signs them in at start: on a local, Postgres, or pair
  gateway the owner's client issues each other person a credential with a
  membership in the owner's organization (`credentials.issue`), and on a hosted
  gateway the provider adds them and signs them in via PKCE; a person who
  cannot be signed in means "could not start". More than one person needs `people.many`. A person has
  `principalId` and `membershipId` (for people the check named), `request(path)`
  with their own credential, and `client()`, the `@nessa/client` product
  client signed in as them. The world keeps one client per person per gateway
  run and closes it when the gateway exits, so after a restart a check asks
  `client()` again; a connect that lands after the exit is closed, never handed
  out ([Eval person clients](../state/services/tooling/person-clients.md)).
  `connect()` opens one more client for that person, a separate connection
  the check owns (two windows of one person, say); the world closes it when
  the gateway exits, as it does `client()`'s, and when the world stops, and
  refuses one asked after the stop began. The owner's `client()` holds the
  owner credential (`owner.token`, what `nessa call` uses), which is its own
  principal; the app is another one (`surface:nessa-panel`, the principal the
  window signs in as), and each sees only the chats it owns. `app()` is the
  owner's client signed in as the app, cached and closed like `client()`: a
  check that starts a chat by client and reads it in the window uses `app()`.
  Another person's `app()` signs in as them with their own credential and
  requires `people.window` in `needs` (asking without it fails as an undeclared
  capability).
  `adversarial()` takes a behaviour
  by name; a `detail` is refused until mock-agents reads one.
  `nessaClient()` loads the same `@nessa/client` module, for the readers it
  exports beside the client (`groupRefusal`, `budgetRefusal`, `NessaRpcError`).
- **Windows.** `person.window(engine?)` opens the desktop window the gateway
  serves (`--web`, the build `pnpm eval:web` makes) in a Playwright page of
  its own browser context. For the owner, it signs in through the one-time link
  `nessa web link` prints with the owner's credential, so the gateway owns
  the link's form and the page it opens. For any other person, it requires
  `people.window` in `needs` (asking without it throws `UndeclaredError`) and
  signs the context in via `POST /browser/login` with that person's own
  credential before opening `/?gateway`, so concurrent windows for different
  people stay isolated in their own browser contexts. It needs
  `world.window.chromium` or `world.window.webkit`, and a check that asks for
  a window it did not declare fails as a mistake, not as not reached; the
  world starts one Playwright browser server per engine as a process it owns,
  stopped before the gateway, launching the browser the capability check
  found. The eval-world action builds the web window and installs both
  browsers, and the desktop area's tiers require the engines they run. A window gives
  `page`, `errors()` (page errors and console errors) and `close()`. Picking a
  layout or a place is app state, so an area does it through the page or the
  client. Behaviour that only the native host has (the vault, the tray, the
  window's own controls) is outside the served window, except what the
  faked desktop host stands in for: `person.window(engine, { host: "desktop" })`
  (needs `world.window.host` beside an engine; asking for it undeclared is a
  mistake in the check) opens `desktop.html` with the fake host
  (`src/desktop-host.mjs`, the one owner; its contract is
  [the faked desktop host](eval-suite/desktop-host.md)) installed before the page's
  scripts, as Tauri installs its IPC, signed in with the desktop window's own
  credential. Its `host` handle reads what the fake host itself recorded
  (`asked()`: app dialogs, launchers placed, opened and removed, app
  credentials and grants, pickers, zooms, setup replays asked from
  Settings) and what it holds
  for an app (`appGrants`, `appHasCredential`), queues the
  answers a person gives the system's dialogs (`answerApps`, `queuePicks`)
  and sends host events (`emit`). The records live in the page, so a
  reload or a navigation starts them again: a story that reloads reads
  `asked()` before it.
- **Gateway control.** `world.server` holds the gateway's `directory` (to
  prepare a store), `restart({ args, env })` (a planned stop, then a start
  with the extra server arguments and environment on top of the first ones),
  and `run(args, { env, timeoutMs })`, a one-shot run of the world's gateway
  binary with the world's gateway environment, tagged and swept like every
  other process and killed at its timeout (30 s by default). A second
  `server` on the world's namespace is `run(["server"])`.
- **Agents.** `agents: { name: { kind, native } }` names the mock agents
  the world's gateway runs: the world gives each a control folder under its
  root and writes the gateway's `agents` config (one runtime per kind, the
  first agent selected) with the pinned `@nessalabs/mock-agents` command. Two
  agents of one kind, or agents with no gateway, are a mistake in the check.
  `world.agent(name)` (and `context.agents`) is that agent's handle:
  `queueTurn({ steps })` writes the turn the next prompt plays
  (`next-turn.json`, which the mock removes when it plays it, so a second
  queue before then is refused), `calls()` and `frames()` read
  `calls.jsonl` and `frames.jsonl`, and `adversarial()` writes `faults.json`.
  `adversarial()` and `holdTool()` need `agent.adversarial` and `agent.hold`
  in the check's `needs`; using one undeclared is a mistake in the check. Codex runs today; the other kinds
  need `agent.mock.<kind>`, and holding a tool needs `agent.hold`.
  A capability the mock-agents manifest lists is present only when the
  world also wires it (`WIRED_BY_WORLD` in `src/capabilities.ts`, today
  only `agent.mock`): `agent.adversarial` (the pinned mock does not read it
  yet), `agent.modelClient`, `agent.apiKeyTurn` and `provider.fake` stay absent until the world gives
  its agents a credential, an egress and a fake provider. A wrongly declared
  world (agents or a window with no gateway, two agents of one kind, people
  without one owner) fails the check as a mistake, in the runner too, before
  any capability is asked.
- **Records** are typed readers of the records listed in the census, ordered
  by the record's own key, never by timestamps from different clocks. They sit
  on a `RecordSource` port. In E0 the local gateway's source serves only
  `gateway.health`. An area keeps its readers in
  `verification/eval/<area>/records/` and a check passes them as
  `World.start({ records: [...] })`, each a factory given the gateway
  endpoint; the world merges them and refuses two readers of one record.
- **Waiting.** A check waits with `waitFor(read, holds, abort, what)`
  (`src/wait.ts`): it reads until `holds` is true, bounded only by the
  check's `abort`, and a stop names `what` and the last value read. A check
  has no sleeps and no counted retries of its own.
- **Window Settings.** `openSettings(page, abort, category)`,
  `openSettingsTab(page, abort, category, tab)`, `closeSettings(page, abort)` and `advancedMode(page, abort)`
  (`src/window-settings.ts`) open the window's Settings and wait on
  `waitFor` until the category, the tab or the switch says it is shown;
  `settingsPanel` is the shown page's selector. Categories and tabs match
  their whole label. An area keeps only the selectors of its own pages.
- **Process groups.** `world.groupRuns(group)` says whether any process of a
  process group still runs; one that has exited but is not yet reaped does not
  count (`ProcessPort.groupMembers` in `src/process.ts`, Linux and macOS). A
  check that asks whether the product ended a process it left uses it rather
  than a signal, which also reaches an unreaped one.
- **Effects** are what the canaries outside the gateway saw. Reading them
  needs `effects.canary`: without it they are not reached rather than an
  empty list, and an invariant that reads them says `reads: ["effects"]`, which
  adds the capability to its run's needs.
- **The core depends on no old place.** Helpers the engine needs live in
  `src/`; `eval-old-places.mjs` refuses a file under `verification/eval/src/`
  that imports an old place of any phase, `final` included.

**Story**: one outcome a user can see, quiet by default.

```ts
story({ rule: "TTOKEN-012", scenario: "budget-refusal-shows-on-turn", needs: [...] },
  async ({ world, people }) => { ... })
```

**Model run**: at most six action kinds drawn under a chaos profile, with each
invariant checked after every action.

```ts
modelRun({ rules: ["SWARM-001"], actions, invariants, atEnd, envelope })
```

An invariant names the records it reads, the rule it serves, the faults it
holds under, and its oracle control. Its `check(snapshot, effects)` is pure, so
its control, `plant(snapshot)`, is tested without a world. After a run the
runner plants each invariant's control into its last snapshot and fails the
invariant's case when the planted change still holds. An invariant the run
never checked (every action disabled, or the run stopped first) fails; it is
not skipped.

The runner: `pnpm eval [--only rule|area|file] [--tier] [--profile] [--seed]
[--shard i/n] [--retries n] [--out dir]`, writing to `target/eval` by default.
A world that finishes starting after its check's deadline is stopped in the
background; the runner awaits those stops before exiting and fails one that
does not stop clean.
A model run picks its actions from its seed and gives each step a seed of its
own (`stepSeed` in `src/chaos.ts`, which also seeds the fault schedule); an
action's `random` is seeded with it, so a replay of a step draws what the step
drew. When an invariant breaks on the last attempt (retries do not shrink), the
runner shrinks the trace (`src/shrink.ts`): it takes chunks out, halves first,
and reruns each candidate in a fresh world up to twice, keeping it when the
same invariant breaks. It first replays the whole trace; a failure that does
not come back on replay, or one whose world did not stop clean, is not shrunk.
Reruns stop after 80, after five minutes, or at the check's deadline; the time
counts against the area's budget.
The case's detail lists the shrunk trace, and the runner writes it to
`<out>/shrunk/<run>-<invariant>-<seed>.ts`: a story that replays those steps
(`replay(run, invariant, steps)`) and fails while the bug is there. Saved
beside its model run, it is a check like any other
([Eval shrink loop](../state/services/tooling/shrink-loop.md)).
An `--only` value that names no area, rule or check file exits with status 2,
so a mistyped filter does not pass by running nothing; an area name is accepted
while the area has no checks yet.

## Capabilities

The registry in `src/capabilities.ts` names every capability with the phase
that ships it. An engine phase (E0 to E4, S1) ships the harness; a feature
phase (`FEATURE_PHASES` in `src/layout.ts`, such as `artifacts-A`) ships a
product feature, and its pull request turns its capability present, so the
feature's stories, written before it, run from then on. A capability is present when its provider says so at run time
(for mock-agents, its manifest). Shipping one needs no edit to any check.
An absent capability carries why (the missing binary's path, the package's
resolution error, "not shipped yet"); a tier floor reports that reason.
Every `agent.*` capability and `provider.fake` also needs the world's agent
handles (`AGENT_HANDLES` in `src/agents.ts`, which E4 turns on), so a manifest
alone leaves them absent.

| Capability | Ships in | Means |
|---|---|---|
| `world.local` | E0 | a local gateway owned by the world |
| `world.window.chromium`, `world.window.webkit` | E4 | a desktop window in a Playwright page |
| `world.window.host` | E4 | that window under the faked desktop host: installed apps, pickers, zoom |
| `world.pair` | E4 | two replicas on one Postgres; the check starts once one leads |
| `world.postgres` | E4 | a gateway on Postgres (URL, gateway, fake KMS, openssl) |
| `world.hosted` | E4 | the hosted gateway |
| `world.cells` | E4 | cells |
| `world.sandbox.root` | E4 | root sandboxes with network namespaces |
| `people.many` | E4 | several people signed in at once |
| `people.window` | E4 | a window signed in as a person who is not the owner |
| `records.read` | E0 | typed record readers |
| `agent.mock` | E2a | mock-agents over ACP, launched by the world's gateway |
| `agent.mock.native` | E4 | mock-agents under the real adapters, launched by the world's gateway |
| `agent.mock.claude` | E2a | mock-claude runs as the gateway's claude runtime (it selects the model the session asks for) |
| `agent.mock.opencode` | E4 | mock-opencode runs as the gateway's opencode runtime |
| `agent.mock.kiro` | E4 | mock-kiro runs as the gateway's kiro runtime |
| `agent.hold` | E2a | a mock agent holds a tool call until the check releases it |
| `agent.modelClient` | E2b | the mock calls a model with the launch's credential |
| `agent.apiKeyTurn` | E2b | team turns through the egress with an API key |
| `agent.adversarial` | E2b | the mock acts as an attacker on request |
| `agent.realCli` | E4 | the real pinned CLIs (nightly) |
| `provider.fake` | E2a | the fake model provider |
| `clock.real` | E0 | the real clock |
| `clock.warp.monotonic` | E3 | warps of `now()` and every sleep |
| `clock.warp.wall` | E3 | warps of the wall clock |
| `clock.jitter` | E3 | seeded stretch of each sleep |
| `clock.window` | E3 | the window's clock follows the sim clock |
| `fault.kill` | E0 | kill and restart a process the world owns |
| `fault.proxy` | E3 | delay, stall or drop client connections |
| `fault.slowStore` | E3 | seeded delay at store statements |
| `fault.flags` | E3 | runtime guard mutations |
| `fault.loginShell` | E3 | a stand-in login shell the gateway captures from |
| `catalog.modelChoices` | E3 | model choices for agents that report none (`NESSA_EVAL_MODEL_CHOICES`) |
| `catalog.agents` | E3 | catalog agents and their stand-in programs from the control folder (`catalog-agents.json`, `programs/`) |
| `fault.partition` | E4 | cut a replica off Postgres |
| `fault.agent` | E4 | crash or hang one mock agent once |
| `effects.canary` | E3 | canary MCP server and filesystem sentinel |
| `metrics` | E4 | memory, file descriptors, CPU, latency, frame time |
| `artifact.versions` | artifacts-A | artifact ids, versions, receipts, edit_artifact, replacement and artifact.revise |
| `artifact.comments` | artifacts-B | comment threads on artifacts, their store and its tombstones |
| `artifact.agent` | artifacts-C | Ask agent on send and steer, and the agent's artifact tools |
| `artifact.window` | artifacts-D | the desktop artifact view, drafts, merge and comments |
| `artifact.library` | library-3a | the Library listing of every chat's artifacts, `artifact.library` and `artifact.opened` |
| `enterprise.status` | enterprise-E2 | a gateway with native enrollment holds an enterprise of one and answers `enterprise.status` from its view (without it the gateway answers `enterprise_not_configured`) |
| `enterprise.link` | enterprise-E2 | an organization gateway linked to an enterprise authority: join, leave, its held view and `enterprise.status` |
| `enterprise.authority` | enterprise-E8 | an enterprise authority the world serves over the enterprise wire, with two organizations of its own joined and its fault hooks (the in-memory stand-in until E1's `nessa enterprise serve`) |
| `enterprise.signer` | enterprise-E1 | views signed by the authority's key, and a rotation of that key mid-run |
| `legacy.stress`, `legacy.pair`, `legacy.chaos`, `legacy.checks` | E0 | the bridge to old runners |
| `legacy.junit` | S1 | rule tags on stress results |

`clock.warp.*` is present only when every workspace crate `nessa-server`
links (its normal dependencies, read from `cargo metadata`) is marked in
`clock-clean/` or bound in `CLOCK_BOUND` (`src/capabilities.ts`), and the
`sim-clock` feature of `nessa-timer` is no longer empty. A bound crate reads a
time no warp can move; its `CLOCK_BOUND` entry says what, which warps that
breaks, and which capabilities run the code, or that every world does. A warp
a bound crate breaks in every world is absent; one it breaks only beside some
capabilities makes a check that needs both "not reached" with the crate as its
reason (`warpClash`). A world warps only the kinds it named in its needs, so
that check covers every warp it can make. A test holds the table to the time scanner: a bound crate must
still have a read the scanner reports and no clean marker. A T0 pull request adds an empty file named after its crate. Until T0 turns the clippy
`disallowed-methods` list to deny, `census/time-sources.mjs` holds each marker;
once it does, the lint is the one authority and the scanner goes.

## Clock seam

- **Rust.** All time goes through `nessa_timer::clock`: `now`, `sleep`,
  `sleep_until`, `wall_now`, `timeout`, `timeout_at`, `interval`,
  `interval_at`, the `os` module, and the types `clock::Sleep`,
  `clock::Timeout`, `clock::Interval` and `clock::Elapsed`. Callers name those
  types, never tokio's, so the `sim-clock` feature swaps them for its own with
  the same methods ([Eval binary](#eval-binary)). T0 moves call sites onto these
  functions crate by crate and turns the lint to deny.
- **Control.** A gateway built with `sim-clock` reads warps from
  `$NESSA_EVAL_CONTROL/clock.jsonl`, one line per warp:
  `{"seq":3,"kind":"monotonic"|"wall","byMs":60000,"monoMs":60000,"wallMs":0}`,
  where `monoMs` and `wallMs` are the totals after it. A process applies the
  totals of the newest line it has seen and never moves its view back (Sim
  clock, `ViewNeverBack`). Each sleeper subscribes to warps before it reads
  the offset. Who reads and acknowledges is in [Eval binary](#eval-binary).
- **mock-agents and fake providers** read the same file in their control
  folder.
- **The window** follows through Playwright's `page.clock`; the API type is
  `ClockHandle.bridge(page)`.
- **Where a warp cannot reach**, the test sets a short duration instead. The
  census lists each such participant and the setting it needs.

## mock-agents seam

- mock-agents publishes `capabilities/eval.json` (E2a's) and
  `capabilities/model.json` (E2b's) at its package root: the capability names
  above that the pinned commit provides. Nessa reads their union, so the two
  owners never edit the same file.
- Nessa pins mock-agents by commit in `verification/eval/package.json`, a
  pnpm workspace member. pnpm builds a git dependency only when
  `pnpm-workspace.yaml`'s `allowBuilds` names its exact tarball, so that key
  repeats the commit. A key that does not match fails `pnpm install` wherever
  that commit has not been built yet, as in CI after a bump; a machine whose
  store already built it installs anyway, so CI is where drift shows. The world gateway finds the mocks by command
  name (`mock-claude`, `mock-codex`): `gatewayEnvironment` puts the package's
  commands (`verification/eval/node_modules/.bin`) first on its `PATH`.
  The release that ships a capability bumps the commit in both places and the
  lockfile; no check changes.
- Control folder (`MOCK_AGENTS_CONTROL`, already read by mock-agents):

| File | Written by | Read by | What |
|---|---|---|---|
| `next-turn.json` | the check | the mock | the scenario for the next turn (exists today) |
| `clock.jsonl` | the world | the mock | warps |
| `faults.json` | the world | the mock | `{"frames":{"delayMs":[0,40]},"crash":false,"hang":false}`; E2b adds its `adversarial` key from a type in `src/model/` |
| `calls.jsonl` | the mock | the check | every model call: `seq`, path, credential kind, status |
| `frames.jsonl` | the mock | the check | every frame sent and received, with a sequence number |

- Module layout in mock-agents (its `docs/eval-seam.md`): `src/model/` (E2b:
  the model client and everything about model calls) and `src/eval/` with the
  engine, fixtures and profiles (E2a). The two never edit the same file.

## Faults and canaries

| Interface | Shape | Ships in |
|---|---|---|
| Fault proxy | `world.faults.proxy.{delay(ms), stall(), drop(), heal()}` between clients and the gateway | E3 |
| Slow store | `NESSA_EVAL_CONTROL/faults.json` `{"slowStore":{"seed":7,"maxMs":40}}` | E3 |
| Runtime fault flags | `faults.json` `{"flags":["skip-owner-check"]}`, read only by the eval binary | E3 |
| Canary MCP server | logs each call to `effects.jsonl` | E3 |
| Filesystem sentinel | logs each write under a watched folder to `effects.jsonl` | E3 |

`effects.jsonl` lines are `{"seq":1,"source":"canary","kind":"call","target":"canary_note","detail":{}}`.
`seq` is written by the one process that writes the file.

## Eval binary

The faults and the sim clock that live in the gateway are compiled only into
a separate build, the eval binary. The stress build stays what PR, merge and
Full checks run.

**Build.** `CARGO_TARGET_DIR=target/eval-binary cargo build -p nessa-server
--features nessa-server/terminals,nessa-server/eval -p nessa-mcp
-p nessa-eval-control`, so it never shares artifacts with the normal build
(nor with `target/eval`, where the runner writes its receipts), and its CI
cache has its own key (`eval-binary`). The world finds it at
`target/eval-binary/debug/nessa`, or at `NESSA_EVAL_BINARY`. The `eval`
feature of `nessa-server` turns on `nessa-eval-control/active`, which turns on
`nessa-timer/sim-clock`; the crates that call `nessa-eval-control` (the store
statements in `nessa-sql`, the agent environment in `nessa-server`'s
composition) then run its active code. `nessa-mcp` is built in the same command, so it gets `sim-clock`
too, but it starts no control reader and so runs on real time. The eval-world
action builds it when its `eval-binary` input is set; the nightly and chaos
tiers set it.

**Never in a release.** `nessa-eval-control/active` refuses to compile without
`debug_assertions`, so no release profile can carry a fault flag or a sim
clock, whatever enables it. An architecture check refuses any `Cargo.toml`
feature that enables `nessa-eval-control/active` or `nessa-timer/sim-clock`
unless the feature is named `eval` (or is `active` itself), and any workflow
or action other than `.github/actions/eval-world` that builds with
`nessa-server/eval`.

**One reader of the control folder.** `nessa-eval-control` is the only Rust
code that reads `$NESSA_EVAL_CONTROL`. `nessa server` starts it before it
serves; other subcommands (`auth init` during provisioning) do not. A thread
polls `clock.jsonl` and `faults.json` every 10 ms of `clock::os` time, applies
what changed, and then writes what it applied to `seen/<process>.json`
(`NESSA_EVAL_PROCESS`, `gateway` by default), by writing a temporary file and
renaming it:

```json
{"pid":4242,"features":["sim-clock","slow-store","flags","login-shell","model-choices","catalog-agents"],"clock":3,"faults":2,"refused":[]}
```

The world counts a process as up only once the file names the pid it started
(an acknowledgement left by an earlier pid never counts), lists the features
the world needs, and covers every warp and fault change so far. The process
joins the warps' waiting set before it acknowledges, so a warp written while
it starts waits for it, and its start waits for that warp. The capability
registry says which capability needs which feature (`evalFeature`); a world
that needs any of them runs the eval binary. The three files' shapes are one
table, `verification/eval/src/control-wire.json`, that the world's tests write
and `nessa-eval-control`'s tests read. A gateway without them ends the start as "could not start"
([Sim clock control](../state/services/tooling/sim-clock-control.md)).

**One control folder.** Under `eval`, the gateway's composition adds
`NESSA_EVAL_CONTROL` and `MOCK_AGENTS_CONTROL`, both set to its own control
folder, to each agent's runtime environment (`AcpConfig::runtime_environment`),
so every agent it launches gets them, so mock-agents read the same `clock.jsonl` and `faults.json` the
world writes. The world is the only writer of both files.

**Model choices.** Mock agents report no model list, so model discovery does not run
for them. Under `eval`, `NESSA_EVAL_MODEL_CHOICES` stands in for it: a JSON object from
agent name to the session's `configOptions`, which the gateway reads once at start
and records as that agent's model choices, as discovery would. A world sets it
through `gateway.local({ environment })`, and a story that sets it needs `catalog.modelChoices`, which selects the eval build; CATALOG-036's story uses it.

**`clock.jsonl`** lines have the shape given under [Clock seam](#clock-seam),
running totals included. A reader applies the totals of the newest complete line; a last line without a newline
is still being written and is read on the next poll.

**`faults.json`** is written whole by the world (temporary file and rename),
with a `seq` that grows on every write:

```json
{"seq":2,"jitter":{"seed":7,"maxMs":40},"slowStore":{"seed":7,"maxMs":40},"flags":["store-fence-off"]}
```

mock-agents' keys (`frames`, `crash`, `hang`, `adversarial`) sit in the same
file, and each reader ignores keys it does not own. A check sets jitter with
`clock: { kind, jitter: { seed, maxMs } }`.

**One set of clock types.** `nessa_timer::clock` has the same types in every
build: `Sleep`, `Timeout`, `Interval` and `Elapsed` are nessa-timer's own,
with the methods callers use (`reset`, `deadline`, `is_elapsed`, `tick`,
`poll_tick`, `period`, `reset`, `missed_tick_behavior`,
`set_missed_tick_behavior`). Only what happens inside them changes under
`sim-clock`, so code that names tokio's types beside them fails in the normal
build, not only in the nightly one. `TokioTimer` measures with `clock::now()`
on both ends, so it follows warps.

**Sim clock.** Under `sim-clock`, `now()` is tokio's clock plus the monotonic
offset and `wall_now()` is the system time plus the wall offset. A sleep
subscribes to warps, reads the offset, and arms tokio's timer for the real
time left; a warp re-arms it. An interval never bursts over a warp: when a warp
moved the clock since its last tick, the ticks it passed are skipped; a tick
late for any other reason follows the interval's missed-tick behavior, as it
does in every build. `is_elapsed()` is true once a warp passed the deadline. `clock::os` is not warped: it serves
threads no runtime drives and instants a library hands back. Jitter stretches
each sim sleep by a seeded draw in `0..=maxMs`; `deadline()` still reports the
deadline asked for.

**What "clock-clean" has to mean.** A warped `clock::now()` handed to a tokio
time API waits on tokio's own clock, and `Instant::elapsed` reads tokio's
clock against a warped instant. So the time scanner counts, besides the calls
it already counts, every use of `tokio::time::{Sleep, Interval, Timeout}`,
`tokio::time::error::Elapsed` and `.elapsed()` on a clock instant, and a crate
is clean only when none is left. T0 turns the same list into clippy entries.

**Slow store.** With `slowStore` set, every statement a `nessa_sql`
transaction runs first waits (on `clock::os`; callers run transactions on
blocking threads) a delay drawn from the seed and the process's statement
count, at most `maxMs`. It reaches the stores built on `nessa_sql`: secrets,
the egress ledger, agent profiles, browser sessions, connector credentials,
sandboxes, and the leader and cell stores. The conversation store uses
`rusqlite` directly and is not slowed.

**Fault flags.** `nessa_eval_control::flag(Flag::…)` is `false` unless the
binary is built with `active` and the world set the flag. A guard reads it
right where it decides. Each flag is one variant with its name; a name in
`faults.json` that no variant has is listed in `refused`, and the world's
`flags.set` fails with it. A `faults.json` that names an unknown flag is not
applied at all (the flags, slow store and jitter already applied stay), and `flags.set` puts the previous flags back and waits for that
before it fails. The first flag is `store-fence-off`: a `nessa_sql` write at a
deposed epoch goes through; both engines ask one `nessa_sql` helper.

**A world that can warp today.** `clock.warp.*` stays not reached until every
crate `nessa-server` links is clean. `nessa-eval-control` also builds a small
binary, `eval-clock-fixture`, that links only `nessa-timer` and
`nessa-eval-control` (both clean): it sleeps, ticks an interval, and prints
what woke, on the sim clock. The core's own tests (`src/clock.test.ts`) start
it through the same acknowledgement wrapper and sim clock handle the world
uses, warp it, restart it, and read what woke, so the control path, the
acknowledgement and the re-arm are checked end to end before the gateway is
clean.

**Fault proxy.** A world that needs `fault.proxy` runs the
[fault proxy](../state/services/tooling/fault-proxy.md) in the runner's own
process, in front of the gateway; in any other world `gateway.clientUrl` is
`gateway.url`. A person's requests and
`gateway.clientUrl` go through it; `gateway.url`, which record readers use,
does not. Each direction forwards its chunks one after another, so a delay
never reorders them.

**Canaries.** A world that needs `effects.canary` runs the canary in the
runner's own process: it serves an MCP server over HTTP
(`world.effects.canary().mcpUrl`, one tool, `canary_note`) and watches a
folder under the world root (`canary().watched`). It is the one writer of `effects.jsonl`: each tool call
is `kind: "call"` with the tool name as `target`, in the order the calls
arrived. A file watcher can merge and reorder events, so the folder side
records changes, not writes: whenever the watcher fires, and when the world
asks for the effects, the canary compares each file's size and content hash
with what it saw last, and records one `kind: "write"` (or `"delete"`) per
path that changed, with the path from that folder as `target`.

**Window clock.** `world.clock.bridge(page)` fast-forwards the page by every
warp before it at once, and by each later warp once the gateway has applied
it. The page's clock must be installed (`page.clock.install()`) before its
scripts load; the window world does that. A browser keeps one clock for dates
and timers, so a monotonic warp moves a bridged page's dates as well; a check
that compares the window's dates with the gateway's uses wall warps.

**Build cost.** Measured when E3 landed and recorded here: see the table in
[Eval binary build cost](eval-suite/eval-binary-cost.md).

## Receipts

- Not reached is a skip only for a check. Run-level failures carry no tag: a
  tier floor, a replaced case not reached, and a late world that did not stop
  clean are failed cases in `eval.<area>` (late worlds: `eval`).

- **One tag per case**: `[RULE-001|test|scenario] title` for a story,
  `[RULE-001|property|scenario] title` for a model run. The ID matches
  `[A-Z][A-Z0-9]*-\d+` and the scenario `[a-z][a-z0-9]*(-[a-z0-9]+)*`, as
  spec-test reads them.
- A model run writes one case per (rule, scenario) its trace reached, and one
  per invariant (`[RULE|property|invariant-name]`). A scenario never reached
  is not written.
- Not reached is `<skipped message="not reached: agent.modelClient"/>`.
- A pass that needed a retry is a passed case with
  `<flakyFailure message="passed on retry"/>`, which spec-test reads as
  "passed only after a retry".
- Legacy cases carry no tag; their suite is `LEGACY-stress`, `LEGACY-pair`,
  `LEGACY-chaos` or `LEGACY-checks`.
- **Authoritative tier.** A rule's feature file names the tier whose result
  counts (`Tier: pr`, `full` or `nightly`). Until spec-test accepts evidence
  from an ancestor revision, a nightly rule is verified only on nightly runs.
- Samples are in `verification/eval/fixtures/receipts/`.

## Cedar table tests

`nessa-policy-table` (a test-only crate) runs a table of rows against a policy
set built from a string, and mutates each `@id` policy: drops it, flips
`permit` and `forbid`, drops each `when` or `unless` clause in turn, and
drops each top-level operand of a clause and each string member of a set. A
row expects what the product reads from the decision: `Decision` where it
reads only allow or deny, or the caller's own answer type. Its
splitter is held to Cedar's own parser by a test over a real policy file. A mutant that fails to build counts as invalid, not as
caught: `assert_every_policy_caught` takes the invalid mutants the table
expects, by `@id` and change, and fails on any other invalid one and on an
expected one that builds. A table that keeps an equivalent mutant (one that
changes no answer the product can send, such as a permit a forbid fully
masks) asserts the exact list of survivors around `check`, and its feature
file says why each changes no answer. Each area gives its own evaluators a
`from_sources` constructor.

Divergence rows, for Saurav to sign, go in the feature file:

| Row | Principal | Action | Resource | Context | Intent says | Code says | Source | Signed |
|---|---|---|---|---|---|---|---|---|

## Census

The census lists, at file:line, every authority the suite has to respect.
Each table names the script or reading that produced it.

| Table | What it settles |
|---|---|
| [Time sources](eval-suite/census-time.md) | every clock outside `nessa_timer`, and what a warp can reach |
| [Process owners and worlds](eval-suite/census-processes-and-worlds.md) | who starts, stops and reaps each process; which worlds stay outside |
| [Records](eval-suite/census-records.md) | the record that owns each fact a check asserts, and its order key |
| [Evidence paths](eval-suite/census-evidence.md) | how a result becomes a spec-test receipt |
| [Surfaces](eval-suite/census-surfaces.md) | every product surface, its area, and what covers it today |
| [Old places](eval-suite/census-old-places.md) | every old test file, its area and who deletes it |

What the census changed in the plan:

- Nothing kills what a crashed harness started, no harness sets a parent-death
  signal, and agents and MCP servers run in process groups of their own, so a
  gateway killed with SIGKILL leaves them running. The world therefore tags
  every child and sweeps by the tag, and a leak fails the run.
- Postgres is a CI service, not a process the world starts: `world.postgres`
  means a URL was given.
- There are at least 13 places that start a gateway, not 9.
- Approval mode, model and agent are each kept in several records, and two
  readers can disagree. The suite reads the record each area's E1 pass names as
  the owner, and an area that finds two owners reports it as a product bug.
- Several audit records order only by time or by a counter that restarts per
  process. Invariants over them order within one process only.
- The egress ledger keeps time in the database, so budget stories set its
  store clock rather than warp.
- Every one of the 177 Cedar policies already has an `@id`. Seven evaluators
  build from a constant or a static, not from a string.
- Running the backup inventory policy through `nessa-policy-table` showed that
  its eight `*.refuse.*` forbids survive mutation: default deny already refuses
  those principals.

## Old places

Each area's `verification/eval/<area>/old-places.json` lists the old files that
area deletes, with their replacement; `verification/eval/census/old-places.json`
lists the shared pieces (phase `final`). The
[old places table](eval-suite/census-old-places.md) counts them. An area pull
request edits only its own list. The lists only shrink: an entry missing from
the lists at the base branch's tip is refused (CI fetches the base and checks
the pull request's merge commit against it, and fails if it cannot read the
base; a push to main does not compare; a local branch behind `origin/main`
merges main first), and folders are listed file by file, except
`verification/desktop/evidence/`, where review screenshots still go until the
desktop area moves. `scripts/architecture/eval-old-places.mjs` refuses a new
file in any listed place, in `verification/` outside `eval/` (the three review
evidence folders `bounded-persistence/`, `external-events/` and
`state-models/` excepted, and the product test fixtures
`verification/agents/golden/`, `verification/agents/recordings/` and
`verification/agents/golden.rs`, which Rust unit tests read, and
`verification/hook-behavior/evidence/`), and under the old script prefixes.
One reference check reads every text file git tracks or would track (untracked
files that are not ignored count too) except records (Markdown, `docs/`, logs
and evidence folders), binaries and the lists, with its comments left out
(JavaScript and TypeScript, Rust `//` and `/* */`, HTML `<!-- -->`, and `#`
lines in YAML, shell, Python and TOML), and finds each old place a file names:
by an import, a `new URL(…, import.meta.url)`, a repo-relative path string, a
`./` or `../` path string resolved against the file's folder, an HTML `src` or
`href`, or a Rust string joined after `env!("CARGO_MANIFEST_DIR")`, resolved
against the crate's folder. A resolved path counts only when it is a file or a
listed place, or a folder holding listed places, which names every listed
place under it (a `./` or `../` string that resolves to the file's own folder
or one above it, and a Rust path a later join extends, name no folder). Each
`package.json` script is read as a pointer, named
`package.json#scripts.<name>`. A listed file may name old places of its own phase or `final` ones; any
other file that loads or reads an old place (product code, Rust tests) may
name only `final` ones, and the eval engine imports none. Anything else is listed as `final` in
the census list, keeping its area, so no area pull request deletes a file that
something it does not delete still needs. Which files name an old place is
derived from the tree on every run and never stored in a list, so an area pull
request that deletes a file naming a `final` place edits only its own list; an
entry with an `importers` field is refused. Workflows, `package.json` scripts,
`scripts/source-comments.mjs`, `.gitattributes`, `eslint.config.js`, the
`justfile` and `tsconfig.json` are pointers, not importers: they may name an
old place of any phase, and the area pull request that deletes a file edits
their lines too, because a pointer that names a missing file or folder fails.
Code that names a folder only to walk what is in it, to copy it, or to match
paths by prefix, and copes with files disappearing, is listed in
`FOLDER_POINTERS`: that folder name is a pointer, failing only once the folder
is gone. A workflow may name only old scripts that exist and
are listed, `--only` stress kinds that some `legacy.json` lists, and stress
numbers that the stress plan or a listed step takes, reading a `pnpm <script>`
as that script's command; and every old check it runs, every check the scripted
runner runs, and every chaos runner it starts must be in some `legacy.json`
(the stress and pair runners are named in `src/layout.ts`).

### Deletion receipts

An old place leaves an area's list only with a receipt. Each area keeps
`verification/eval/<area>/replaced.json`:

```json
{
  "area": "turns",
  "replaced": [
    {
      "path": "verification/desktop/scripts/stress-steps/reply.mjs",
      "cases": [{ "rule": "TURN-001", "scenario": "reply-after-failure", "tier": "pr" }]
    }
  ]
}
```

`src/replaced.ts` parses it. `eval-old-places.mjs` fails when an entry on an
area's list at the base tip is on no list now and is not a `path` in that
area's `replaced.json` (moving an entry to the census list is not a
deletion), and when a `replaced.json` path is still on any list. The runner
fails a listed case that is not reached, or absent, on its tier. So an area
can merge in any order, but it cannot delete an old place before what
replaces it runs.
