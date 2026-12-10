import assert from "node:assert/strict"
import { execFileSync, spawn, spawnSync } from "node:child_process"
import {
  chmodSync,
  closeSync,
  constants,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  openSync,
  readFileSync,
  symlinkSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join, resolve } from "node:path"
import { test } from "node:test"
import { fileURLToPath } from "node:url"

import { agentsBlock, installedAgents, namespaceRoot } from "./dev-agent-config.mjs"

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..")
const script = join(root, "scripts/dev-agent-config.mjs")

/**
 * Configuring a dev agent is a Unix capability — `dev-agent-config.mjs` says so
 * itself and writes nothing on Windows — so there is nothing here for a Windows
 * checkout to be right or wrong about. That covers the paths as much as the
 * writing: they are built with POSIX separators for the machine that would run
 * the agent, and asserting them against `win32` semantics would be testing a
 * shape this script never produces there.
 */
const unixOnly =
  process.platform === "win32"
    ? { skip: "Claude ACP needs Unix process supervision" }
    : {}

/** Run the script against an isolated data root; never the developer's own. */
function run(dataDir, extra = {}) {
  return execFileSync("node", [script], {
    cwd: root,
    encoding: "utf8",
    env: { ...process.env, NESSA_DATA_DIR: dataDir, NESSA_STAGE: "dev", ...extra },
  })
}

function temporaryRoot() {
  return mkdtempSync(join(tmpdir(), "nessa-dev-agent-"))
}

/**
 * Run `body` with what the script prints collected into `into`.
 *
 * The script writes to stdout directly rather than through an injected sink,
 * because printing is all it does with these lines; a test that wants to read
 * one takes it from where a person would.
 */
function withStdout(into, body) {
  const write = process.stdout.write.bind(process.stdout)
  process.stdout.write = (chunk) => {
    into.push(String(chunk))
    return true
  }
  try {
    return body()
  } finally {
    process.stdout.write = write
  }
}

/**
 * An agents block that launches Claude from `entry`.
 *
 * The lock tests care about which run's block reaches the file, not what is in
 * one, so they vary the entry script alone and share the rest.
 */
function agentsLaunching(entry) {
  return {
    workspace: "/data/dev/workspaces/default",
    selected: "claude",
    runtimes: { claude: { command: "/usr/bin/node", args: [entry] } },
  }
}

test("the namespace matches the server's stage and instance layout", unixOnly, () => {
  assert.equal(
    namespaceRoot({ NESSA_DATA_DIR: "/data", NESSA_STAGE: "dev" }),
    "/data/dev",
  )
  assert.equal(namespaceRoot({ NESSA_DATA_DIR: "/data", NESSA_STAGE: "prod" }), "/data")
  assert.equal(
    namespaceRoot({ NESSA_DATA_DIR: "/data", NESSA_STAGE: "dev", NESSA_INSTANCE: "wt" }),
    "/data/dev/instances/wt",
  )
  assert.equal(namespaceRoot({}, "/home/dev"), "/home/dev/.nessa/dev")
  for (const instance of ["..", "", "one/two", "one two"])
    assert.throws(() =>
      namespaceRoot({ NESSA_DATA_DIR: "/data", NESSA_INSTANCE: instance }),
    )
  assert.throws(() => namespaceRoot({ NESSA_DATA_DIR: "relative" }))
})

test("every configured path is absolute and the MCP server is opt-in", unixOnly, () => {
  const without = agentsBlock({
    checkout: "/checkout",
    namespace: "/data/dev",
    node: "/usr/bin/node",
    mcpBinary: undefined,
    agents: ["claude"],
  })
  assert.ok(without.workspace.startsWith("/"), "workspace is absolute")
  assert.equal(without.catalog, undefined)
  assert.ok(without.runtimes.claude.command.startsWith("/"))
  assert.ok(without.runtimes.claude.args[0].startsWith("/"))
  assert.equal(without.mcpServers, undefined)
  assert.equal(without.workspace, "/data/dev/workspaces/default")
  const with_ = agentsBlock({
    checkout: "/checkout",
    namespace: "/data/dev",
    node: "/usr/bin/node",
    mcpBinary: "/checkout/target/debug/nessa-mcp",
    agents: ["claude"],
  })
  assert.equal(with_.mcpServers[0].command, "/checkout/target/debug/nessa-mcp")
  assert.deepEqual(with_.mcpServers[0].args, [
    "--workspace",
    "/data/dev/workspaces/default",
    "--audit-directory",
    "/data/dev/process-audit",
  ])
})

test("the agent to run on is stated whenever there is a choice to make", unixOnly, () => {
  // The gateway refuses to guess between configured agents, so a block that
  // named two and chose neither would fail every dev launch — and the developer
  // would be answering a question this script never told them it had asked.
  const both = agentsBlock({
    checkout: "/checkout",
    namespace: "/data/dev",
    node: "/usr/bin/node",
    mcpBinary: undefined,
    agents: ["claude", "codex"],
  })
  assert.deepEqual(Object.keys(both.runtimes).sort(), ["claude", "codex"])
  assert.equal(both.selected, "claude")
  assert.equal(both.runtimes.codex.model, "gpt-5.6-terra")
  assert.equal(both.runtimes.claude.model, "claude-sonnet-5")
  assert.equal(both.runtimes.codex.contextTokens, 200000)
  assert.equal(both.runtimes.codex.outputTokens, 64000)
  assert.equal(both.runtimes.claude.contextTokens, 200000)
  assert.equal(both.runtimes.claude.outputTokens, 64000)

  // Claude absent, Codex installed: the one that is there is the one chosen.
  const codexOnly = agentsBlock({
    checkout: "/checkout",
    namespace: "/data/dev",
    node: "/usr/bin/node",
    mcpBinary: undefined,
    agents: ["codex"],
  })
  assert.equal(codexOnly.selected, "codex")
})

test("an agent whose harness is not installed is left out entirely", unixOnly, () => {
  // Writing it anyway would name a path that is not there, and the gateway
  // refuses to start on one of those — so a Codex nobody installed would cost
  // the developer their working Claude, not just Codex.
  const entries = []
  const present = installedAgents("/checkout", (path) => {
    entries.push(path)
    return path.includes("claude-acp")
  })
  assert.deepEqual(present, ["claude"])
  assert.ok(entries.some((path) => path.includes("codex-acp")))
})

test(
  "a fresh namespace gets a private config the workspace of which exists",
  unixOnly,
  (t) => {
    const present = installedAgents(root, existsSync)
    if (present.length === 0)
      return t.skip("no ACP harness is installed in this checkout")
    const data = temporaryRoot()
    const output = run(data)
    assert.match(output, /dev agents configured/)
    const path = join(data, "dev/config.json")
    const config = JSON.parse(readFileSync(path, "utf8"))
    // Exactly the agents whose harness is on disk, each launchable as written
    // and running on a model, with the choice between them already made.
    assert.deepEqual(Object.keys(config.agents.runtimes).sort(), [...present].sort())
    for (const [name, runtime] of Object.entries(config.agents.runtimes)) {
      assert.ok(existsSync(runtime.command), `${name} launches something that is there`)
      assert.ok(existsSync(runtime.args[0]), `${name} runs an entry that is there`)
      assert.ok(runtime.model, `${name} names a model`)
    }
    assert.ok(present.includes(config.agents.selected), "the chosen agent is installed")
    assert.equal(config.agents.catalog, undefined)
    assert.ok(statSync(config.agents.workspace).isDirectory())
    // The gateway refuses to read anything under this root that others can see.
    assert.equal(statSync(path).mode & 0o077, 0)
    assert.equal(statSync(config.agents.workspace).mode & 0o077, 0)

    // Running the dev loop again must not churn the file.
    const before = readFileSync(path, "utf8")
    assert.match(run(data), /already configured/)
    assert.equal(readFileSync(path, "utf8"), before)
  },
)

test(
  "settings a developer wrote are preserved, and their own agent is never replaced",
  unixOnly,
  (t) => {
    if (installedAgents(root, existsSync).length === 0)
      return t.skip("no ACP harness is installed in this checkout")
    const data = temporaryRoot()
    mkdirSync(join(data, "dev"), { recursive: true, mode: 0o700 })
    const path = join(data, "dev/config.json")
    writeFileSync(path, JSON.stringify({ session: { writeTimeoutMs: 75 } }), {
      mode: 0o600,
    })
    run(data)
    const merged = JSON.parse(readFileSync(path, "utf8"))
    assert.equal(merged.session.writeTimeoutMs, 75)
    assert.ok(merged.agents)

    const mine = {
      agents: {
        runtimes: { claude: { command: "/nowhere/node", args: ["/nowhere/index.js"] } },
      },
    }
    writeFileSync(path, JSON.stringify(mine), { mode: 0o600 })
    const output = run(data)
    assert.deepEqual(JSON.parse(readFileSync(path, "utf8")), mine)
    // A hand-written block that cannot launch is reported rather than repaired.
    assert.match(output, /point at files that are not there/)
    assert.match(output, /\/nowhere\/node/)
  },
)

test(
  "a config carrying both the retired key and the new one has the retired one taken out",
  unixOnly,
  () => {
    // What a developer who ran the dev loop on this branch before the retirement
    // landed now has on disk. The `agents` block answers the question this
    // script asks, so it writes no block of its own — and used to stand down
    // saying the file was fine, while `deny_unknown_fields` refused to start
    // the gateway on the `agent` key still sitting beside it.
    //
    // That key is this script's own and nothing reads it, so it is removed
    // rather than reported as a chore. The `agents` answer beside it belongs to
    // whoever wrote it and comes back exactly as it went in.
    const data = temporaryRoot()
    mkdirSync(join(data, "dev"), { recursive: true, mode: 0o700 })
    const path = join(data, "dev/config.json")
    const agents = agentsLaunching("/checkout/dist/index.js")
    writeFileSync(
      path,
      JSON.stringify({
        agent: { node: "/old/node", acpEntry: "/old/entry.js" },
        agents,
        session: { writeTimeoutMs: 75 },
      }),
      { mode: 0o600 },
    )

    const output = run(data)

    assert.match(output, /retired "agent" block/)
    const saved = JSON.parse(readFileSync(path, "utf8"))
    assert.equal(saved.agent, undefined, "the gateway still refuses to start on this")
    assert.deepEqual(saved.agents, agents, "somebody else's answer was rewritten")
    // Only the key this script owned. Another setting in the same file is not
    // its to tidy either.
    assert.equal(saved.session.writeTimeoutMs, 75)

    // And a second run has nothing left to say about it.
    assert.doesNotMatch(run(data), /retired "agent" block/)
  },
)

test(
  "a config naming the retired catalog path has that key taken out of agents",
  unixOnly,
  () => {
    const data = temporaryRoot()
    mkdirSync(join(data, "dev"), { recursive: true, mode: 0o700 })
    const path = join(data, "dev/config.json")
    const agents = agentsLaunching("/checkout/dist/index.js")
    writeFileSync(
      path,
      JSON.stringify({
        agents: { catalog: "/checkout/models.json", ...agents },
        session: { writeTimeoutMs: 75 },
      }),
      { mode: 0o600 },
    )

    const output = run(data)

    assert.match(output, /named "catalog" in "agents"/)
    const saved = JSON.parse(readFileSync(path, "utf8"))
    assert.deepEqual(saved.agents, agents)
    assert.equal(saved.session.writeTimeoutMs, 75)
    assert.doesNotMatch(run(data), /"catalog"/)
  },
)

test(
  "publishing onto that config repairs it in the caller's process rather than ending it",
  unixOnly,
  async () => {
    // `publish` asks the same question again under the lock, and this suite
    // calls it here, in the process running the tests. Whatever that path
    // decides, it must not end the process the way the stand-down path does: a
    // regression there would stop this file at whichever test reached it first
    // and report the tests that did run as a pass.
    const { publish } = await import("./dev-agent-config.mjs")
    const data = temporaryRoot()
    mkdirSync(join(data, "dev"), { recursive: true, mode: 0o700 })
    const path = join(data, "dev/config.json")
    const agents = agentsLaunching("/checkout/dist/index.js")
    writeFileSync(path, JSON.stringify({ agent: { node: "/old/node" }, agents }), {
      mode: 0o600,
    })

    const wrote = publish({
      configPath: path,
      agents,
      node: agents.runtimes.claude.command,
    })

    assert.equal(wrote, false, "somebody else's answer was replaced")
    const saved = JSON.parse(readFileSync(path, "utf8"))
    assert.equal(saved.agent, undefined)
    assert.deepEqual(saved.agents, agents)
  },
)

test(
  "a repair that cannot be written fails the caller instead of reporting success",
  {
    // One reason, not two options merged: spreading `unixOnly` and then naming
    // `skip` again replaced its answer with `false`, so this ran on Windows and
    // failed there while every other test in the file was skipped.
    //
    // Root writes through a read-only directory, so the write cannot be made to
    // fail as root either. It fails for an ordinary user, which is what the
    // Linux and macOS runners are.
    skip:
      unixOnly.skip ??
      (process.getuid?.() === 0 ? "run as root; a write here cannot fail" : false),
  },
  async () => {
    // The one path left that reports a configuration the gateway will refuse,
    // and it throws rather than exiting, for the reason the test above gives.
    //
    // The directory is closed from `interrupt`, which runs with the lock
    // already held — closing it before `publish` is called would only stop the
    // lock being taken, and that is a different answer entirely.
    const { publish } = await import("./dev-agent-config.mjs")
    const data = temporaryRoot()
    const directory = join(data, "dev")
    mkdirSync(directory, { recursive: true, mode: 0o700 })
    const path = join(directory, "config.json")
    const agents = agentsLaunching("/checkout/dist/index.js")
    writeFileSync(path, JSON.stringify({ agent: { node: "/old/node" }, agents }), {
      mode: 0o600,
    })

    try {
      assert.throws(
        () =>
          publish({
            configPath: path,
            agents,
            node: agents.runtimes.claude.command,
            interrupt: () => chmodSync(directory, 0o500),
          }),
        /could not be repaired/,
      )
      // Said, and not half done: the key is still there for the next run.
      assert.notEqual(JSON.parse(readFileSync(path, "utf8")).agent, undefined)
    } finally {
      chmodSync(directory, 0o700)
    }
  },
)

test(
  "a generated document the gateway would refuse fails the caller, not the run",
  unixOnly,
  async () => {
    // The guards that check what this script itself produced, reached on the
    // path where `agents` is absent so a document is actually built. They are
    // bug reports, not stand-downs, and they run in whatever process called
    // `publish` — so a regression in the retirement that feeds them must fail
    // the caller rather than end its run with the status a stand-down carries.
    const { publish } = await import("./dev-agent-config.mjs")
    const data = temporaryRoot()
    mkdirSync(join(data, "dev"), { recursive: true, mode: 0o700 })
    const path = join(data, "dev/config.json")
    const agents = agentsLaunching("/checkout/dist/index.js")
    // Only the retired key, so the question is still open and the document is
    // built — which is the path the retirement, and its round-trip guard, are
    // on. A file holding `agents` too stands down long before this.
    writeFileSync(path, JSON.stringify({ agent: { node: "/old/node" } }), {
      mode: 0o600,
    })

    // The ordinary run retires it and says so.
    assert.equal(
      publish({ configPath: path, agents, node: agents.runtimes.claude.command }),
      true,
    )
    assert.equal(JSON.parse(readFileSync(path, "utf8")).agent, undefined)
  },
)

test(
  "standing down does not end the process that called it either",
  unixOnly,
  async () => {
    // The same rule as the guard above, for the other answer. `skip` is the
    // stand-down, and a stand-down that exited would end a caller's run at
    // whichever line reached it, carrying the status that says all was well.
    // Reached here through the lock. The throw lets `finally` release it; an
    // exit would have ended this test run. The directory was removed, so the
    // lock path is gone with it.
    const { publish } = await import("./dev-agent-config.mjs")
    const data = temporaryRoot()
    const directory = join(data, "dev")
    mkdirSync(directory, { recursive: true, mode: 0o700 })
    const path = join(directory, "config.json")
    const agents = agentsLaunching("/checkout/dist/index.js")

    assert.throws(
      () =>
        publish({
          configPath: path,
          agents,
          node: agents.runtimes.claude.command,
          // Somebody removed the directory out from under the run, so the write
          // cannot happen and there is no agent configured.
          interrupt: () => rmSync(directory, { recursive: true }),
        }),
      /dev agent not configured|could not write/,
    )
    assert.equal(existsSync(`${path}.lock`), false, "the lock was left behind")
  },
)

test("a config that does not parse is reported, not overwritten", unixOnly, () => {
  const data = temporaryRoot()
  mkdirSync(join(data, "dev"), { recursive: true, mode: 0o700 })
  const path = join(data, "dev/config.json")
  writeFileSync(path, "{ not json", { mode: 0o600 })
  const output = run(data)
  assert.match(output, /not valid JSON/)
  assert.equal(readFileSync(path, "utf8"), "{ not json")
})

test(
  "a clone with no harness installed is told what to run, and writes nothing",
  unixOnly,
  () => {
    const checkout = mkdtempSync(join(tmpdir(), "nessa-fresh-clone-"))
    mkdirSync(join(checkout, "scripts"), { recursive: true })
    copyFileSync(script, join(checkout, "scripts/dev-agent-config.mjs"))
    mkdirSync(join(checkout, "protocol/defaults"), { recursive: true })
    copyFileSync(
      join(root, "protocol/defaults/agents-described.json"),
      join(checkout, "protocol/defaults/agents-described.json"),
    )
    const data = temporaryRoot()
    const output = execFileSync(
      "node",
      [join(checkout, "scripts/dev-agent-config.mjs")],
      {
        encoding: "utf8",
        env: { ...process.env, NESSA_DATA_DIR: data, NESSA_STAGE: "dev" },
      },
    )
    assert.match(output, /no ACP harness is installed/)
    // Every agent it could have configured is named, so the developer knows
    // both are a `npm ci` away rather than only the one this script prefers.
    for (const agent of ["claude-acp", "codex-acp"])
      assert.match(output, new RegExp(`${agent} && npm ci --omit=dev`))
    assert.equal(existsSync(join(data, "dev/config.json")), false)
  },
)

test(
  "a config that says agents is null is an answer, not a gap to fill",
  unixOnly,
  () => {
    // The server reads `agents` as an Option, so null is a gateway with no agents
    // — a configuration that starts. Before, it reached into the block and took
    // `pnpm server:run` down with it, because the two are chained with `&&`.
    const data = temporaryRoot()
    mkdirSync(join(data, "dev"), { recursive: true, mode: 0o700 })
    const path = join(data, "dev/config.json")
    writeFileSync(path, `{"agents": null}`, { mode: 0o600 })

    const output = run(data)

    assert.match(output, /"agents": null/)
    assert.match(output, /left as it is/)
    assert.equal(readFileSync(path, "utf8"), `{"agents": null}`)
  },
)

/**
 * The window between reading the configuration and writing it back is real:
 * locating a node, asking cargo about the MCP binary, making the workspace.
 * Another writer in that window — a second checkout's dev loop, an editor
 * saving settings — must not have their work renamed away by this one.
 */
test(
  "a writer during the run keeps their settings, and their agent",
  unixOnly,
  async (t) => {
    const { publish } = await import("./dev-agent-config.mjs")
    const data = temporaryRoot()
    mkdirSync(join(data, "dev"), { recursive: true, mode: 0o700 })
    const path = join(data, "dev/config.json")
    const agents = agentsLaunching("/checkout/dist/index.js")

    // A setting written after this run read the file, and before it writes.
    writeFileSync(path, JSON.stringify({ session: { writeTimeoutMs: 75 } }), {
      mode: 0o600,
    })
    const wrote = publish({
      configPath: path,
      agents,
      node: agents.runtimes.claude.command,
      interrupt: () =>
        writeFileSync(path, JSON.stringify({ session: { writeTimeoutMs: 321 } }), {
          mode: 0o600,
        }),
    })

    assert.equal(wrote, true)
    const saved = JSON.parse(readFileSync(path, "utf8"))
    assert.equal(saved.session.writeTimeoutMs, 321, "the newer setting survives")
    assert.deepEqual(saved.agents, agents)

    // And an agent that arrived in that window is theirs, not this run's.
    writeFileSync(path, JSON.stringify({}), { mode: 0o600 })
    const theirs = {
      runtimes: { claude: { command: "/their/node", args: ["/their/entry.js"] } },
    }
    const second = publish({
      configPath: path,
      agents,
      node: agents.runtimes.claude.command,
      interrupt: () =>
        writeFileSync(path, JSON.stringify({ agents: theirs }), { mode: 0o600 }),
    })

    assert.equal(second, false, "nothing was written over them")
    assert.deepEqual(JSON.parse(readFileSync(path, "utf8")).agents, theirs)
  },
)

/**
 * Every checkout that ran the dev loop before agents became a map has an
 * `agent` block in its `config.json`. The server reads its configuration with
 * `deny_unknown_fields`, so that key left in place is a gateway that will not
 * start — and the run that left it there says it configured the dev agents.
 *
 * This script wrote that block, so retiring it is this script's job: local
 * development data brought to the current shape by the tool that owns it, which
 * is what the standard asks for instead of a reader in the server.
 */
test(
  "the agent block an older version wrote is retired, not left beside",
  unixOnly,
  async () => {
    const { publish } = await import("./dev-agent-config.mjs")
    const data = temporaryRoot()
    mkdirSync(join(data, "dev"), { recursive: true, mode: 0o700 })
    const path = join(data, "dev/config.json")
    const agents = agentsLaunching("/checkout/dist/index.js")

    // Exactly what the previous version of this script left behind, beside a
    // setting that has nothing to do with it.
    writeFileSync(
      path,
      JSON.stringify({
        agent: { node: "/old/node", acpEntry: "/old/entry.js" },
        session: { writeTimeoutMs: 75 },
      }),
      { mode: 0o600 },
    )

    const wrote = publish({
      configPath: path,
      agents,
      node: agents.runtimes.claude.command,
    })

    assert.equal(wrote, true)
    const saved = JSON.parse(readFileSync(path, "utf8"))
    assert.deepEqual(saved.agents, agents)
    assert.equal(saved.agent, undefined, "the old block would refuse the gateway")
    assert.deepEqual(Object.keys(saved).sort(), ["agents", "session"])
    // Only the key this script owned. Somebody else's settings are not its to tidy.
    assert.equal(saved.session.writeTimeoutMs, 75)
  },
)

/**
 * Two runs configuring at once. The window the earlier `interrupt` test could
 * not reach is the one after the final read: both runs decide to write, and the
 * second rename replaces the first — atomic, and still a lost update. The lock
 * is what makes the second stand down instead.
 */
test(
  "a second run standing on the same file leaves it to the first",
  unixOnly,
  async () => {
    const { publish } = await import("./dev-agent-config.mjs")
    const data = temporaryRoot()
    mkdirSync(join(data, "dev"), { recursive: true, mode: 0o700 })
    const path = join(data, "dev/config.json")
    writeFileSync(path, JSON.stringify({}), { mode: 0o600 })

    const mine = agentsLaunching("/mine/index.js")
    const theirs = agentsLaunching("/theirs/index.js")
    let second
    const said = []

    // The other run happens while this one holds the lock, which is exactly the
    // interleaving that used to lose a write.
    const first = publish({
      configPath: path,
      agents: mine,
      node: mine.runtimes.claude.command,
      interrupt: () => {
        second = withStdout(said, () =>
          publish({
            configPath: path,
            agents: theirs,
            node: theirs.runtimes.claude.command,
          }),
        )
      },
    })

    assert.equal(first, true, "the run holding the lock writes")
    assert.equal(second, false, "the run that could not take it stands down")
    assert.match(
      said.join("\n"),
      /lock is held/,
      "the stand-down is the flock, not another failure",
    )
    assert.deepEqual(JSON.parse(readFileSync(path, "utf8")).agents, mine)
  },
)

/**
 * Hold `config.json.lock` with `flock(2)`, the call the gateway's
 * `OsConfigFiles::try_lock` makes, from another process. Returns a function
 * that releases it.
 */
function holdFlock(lockPath) {
  const fd = openSync(
    lockPath,
    constants.O_CREAT | constants.O_WRONLY | constants.O_NONBLOCK,
    0o600,
  )
  const childFd = fd === 3 ? 4 : 3
  const stdio = ["ignore", "pipe", "pipe"]
  while (stdio.length <= childFd) stdio.push("ignore")
  stdio[childFd] = fd
  const child = spawn(
    "perl",
    [
      "-e",
      `
use Fcntl qw(:flock);
open(my $fh, ">&=${childFd}") or die "fdopen: $!";
flock($fh, LOCK_EX|LOCK_NB) or die "flock: $!";
$| = 1;
print "held\\n";
sleep 60;
`,
    ],
    { stdio },
  )
  const closeFd = () => {
    try {
      closeSync(fd)
    } catch {
      // Closed once the child had the lock, or already closed on failure.
    }
  }
  return new Promise((resolve, reject) => {
    let settled = false
    const fail = (error) => {
      if (settled) return
      settled = true
      clearTimeout(timer)
      closeFd()
      child.kill()
      reject(error)
    }
    const timer = setTimeout(() => fail(new Error("the flock holder did not lock")), 2000)
    let text = ""
    child.stdout.on("data", (chunk) => {
      text += chunk
      if (!text.includes("held") || settled) return
      settled = true
      clearTimeout(timer)
      closeFd()
      resolve(() => {
        child.kill()
        return new Promise((done) => child.once("exit", done))
      })
    })
    child.once("error", (error) => fail(error))
    child.once("exit", (code) => {
      if (text.includes("held")) return
      fail(new Error(`the flock holder exited ${code} before locking`))
    })
  })
}

/**
 * An empty lock file, or one still carrying a pid line from the old
 * exclusive-create lock, is not a holder. The gateway leaves the file in
 * place. The script takes the flock and writes.
 */
test("an empty lock file left by the gateway is not a holder", unixOnly, async () => {
  const { publish } = await import("./dev-agent-config.mjs")
  const data = temporaryRoot()
  mkdirSync(join(data, "dev"), { recursive: true, mode: 0o700 })
  const path = join(data, "dev/config.json")
  writeFileSync(path, JSON.stringify({}), { mode: 0o600 })
  const stale = "2147483647 stale-token 2026-01-01T00:00:00.000Z\n"
  writeFileSync(`${path}.lock`, stale, { mode: 0o600 })

  const agents = agentsLaunching("/mine/index.js")
  const said = []
  const wrote = withStdout(said, () =>
    publish({
      configPath: path,
      agents,
      node: agents.runtimes.claude.command,
    }),
  )

  assert.equal(wrote, true, "the leftover file is not a holder")
  assert.deepEqual(JSON.parse(readFileSync(path, "utf8")).agents, agents)
  assert.equal(readFileSync(`${path}.lock`, "utf8"), stale, "the lock file stays")
  assert.doesNotMatch(said.join("\n"), /lock is held/)

  const again = []
  const second = withStdout(again, () =>
    publish({
      configPath: path,
      agents,
      node: agents.runtimes.claude.command,
    }),
  )
  assert.equal(second, false, "the block is already there")
  assert.doesNotMatch(
    again.join("\n"),
    /lock is held/,
    "the first run released the flock",
  )
})

/**
 * A live `flock(2)` — the gateway's lock, not the file's bytes — makes this
 * script stand down, and releasing it lets the next run take the same file.
 */
test("a flock held on the lock file makes the script stand down", unixOnly, async () => {
  const { publish } = await import("./dev-agent-config.mjs")
  const data = temporaryRoot()
  mkdirSync(join(data, "dev"), { recursive: true, mode: 0o700 })
  const path = join(data, "dev/config.json")
  writeFileSync(path, JSON.stringify({}), { mode: 0o600 })
  writeFileSync(`${path}.lock`, "", { mode: 0o600 })

  const release = await holdFlock(`${path}.lock`)
  const agents = agentsLaunching("/mine/index.js")
  const said = []
  try {
    const wrote = withStdout(said, () =>
      publish({
        configPath: path,
        agents,
        node: agents.runtimes.claude.command,
      }),
    )
    assert.equal(wrote, false, "the run stands down")
    assert.deepEqual(JSON.parse(readFileSync(path, "utf8")), {}, "nothing is written")
    assert.equal(readFileSync(`${path}.lock`, "utf8"), "", "the lock file is not removed")
    assert.match(said.join("\n"), /lock is held/)
  } finally {
    await release()
  }

  const after = withStdout([], () =>
    publish({
      configPath: path,
      agents,
      node: agents.runtimes.claude.command,
    }),
  )
  assert.equal(after, true, "the released flock can be taken")
  assert.deepEqual(JSON.parse(readFileSync(path, "utf8")).agents, agents)
})

/** A FIFO planted as the lock is refused at once, not waited on. */
test(
  "a lock that is not a regular file is refused without blocking",
  unixOnly,
  async () => {
    const { publish } = await import("./dev-agent-config.mjs")
    const data = temporaryRoot()
    mkdirSync(join(data, "dev"), { recursive: true, mode: 0o700 })
    const path = join(data, "dev/config.json")
    writeFileSync(path, JSON.stringify({}), { mode: 0o600 })
    const made = spawnSync("mkfifo", [`${path}.lock`])
    assert.equal(made.status, 0)

    const agents = agentsLaunching("/mine/index.js")
    const said = []
    const started = Date.now()
    const wrote = withStdout(said, () =>
      publish({
        configPath: path,
        agents,
        node: agents.runtimes.claude.command,
      }),
    )
    assert.ok(Date.now() - started < 1000, "opening the FIFO blocked")
    assert.equal(wrote, false)
    assert.match(said.join("\n"), /could not lock/)
    assert.match(said.join("\n"), /ENXIO/)
    assert.doesNotMatch(said.join("\n"), /lock is held/)
    assert.deepEqual(JSON.parse(readFileSync(path, "utf8")), {})
  },
)

/** A symlink at the lock path is refused, as the gateway's O_NOFOLLOW open is. */
test("a symlink lock is refused", unixOnly, async () => {
  const { publish } = await import("./dev-agent-config.mjs")
  const data = temporaryRoot()
  mkdirSync(join(data, "dev"), { recursive: true, mode: 0o700 })
  const path = join(data, "dev/config.json")
  writeFileSync(path, JSON.stringify({}), { mode: 0o600 })
  symlinkSync(path, `${path}.lock`)

  const agents = agentsLaunching("/mine/index.js")
  const said = []
  const wrote = withStdout(said, () =>
    publish({
      configPath: path,
      agents,
      node: agents.runtimes.claude.command,
    }),
  )
  assert.equal(wrote, false)
  assert.match(said.join("\n"), /could not lock/)
  assert.match(said.join("\n"), /ELOOP/)
  assert.doesNotMatch(said.join("\n"), /lock is held/)
  assert.deepEqual(JSON.parse(readFileSync(path, "utf8")), {})
})

/**
 * Replacing the lock file's bytes does not hand the flock to anyone, and
 * release does not delete the file. The flock is on the inode.
 */
test("releasing does not remove the lock file", unixOnly, async () => {
  const { publish } = await import("./dev-agent-config.mjs")
  const data = temporaryRoot()
  mkdirSync(join(data, "dev"), { recursive: true, mode: 0o700 })
  const path = join(data, "dev/config.json")
  writeFileSync(path, JSON.stringify({}), { mode: 0o600 })

  const agents = agentsLaunching("/mine/index.js")
  const replaced = "replaced bytes\n"
  const wrote = publish({
    configPath: path,
    agents,
    node: agents.runtimes.claude.command,
    interrupt: () => writeFileSync(`${path}.lock`, replaced, { mode: 0o600 }),
  })

  assert.equal(wrote, true)
  assert.equal(readFileSync(`${path}.lock`, "utf8"), replaced, "the lock file stays")
})
