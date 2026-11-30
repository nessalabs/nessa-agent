import assert from "node:assert/strict"
import { execFileSync, spawnSync } from "node:child_process"
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"

import {
  changedPaths,
  orderCommands,
  parseCheckScript,
  plan,
  pnpmInvocation,
  pushManifestChanges,
  runScripts,
} from "./check-changed.mjs"
import { documentationOnly } from "./documentation-only.mjs"

test("an empty list runs the full local check", () => {
  assert.deepEqual(plan([]), {
    tier: "full",
    commands: ["check"],
    reason: "an empty file list is not a narrowed check",
  })
  assert.equal(plan(["", "  "]).tier, "full")
})

test("Markdown alone runs nothing locally and agrees with the CI classifier", () => {
  const paths = ["README.md", "docs/ARCHITECTURE.md"]
  const result = plan(paths)
  assert.equal(documentationOnly(paths), true)
  assert.equal(result.tier, "docs")
  assert.deepEqual(result.commands, [])
  const mixed = [...paths, "src/panel/ui/app.tsx"]
  assert.equal(documentationOnly(mixed), false)
  assert.equal(plan(mixed).tier, "narrow")
})

test("a panel change runs the frontend contract and not Rust", () => {
  assert.deepEqual(plan(["src/panel/ui/app.tsx", "README.md"]).commands, [
    "frontend:check",
  ])
})

test("frontend paths and one crate union in pnpm check order", () => {
  assert.deepEqual(
    plan([
      "crates/nessa-sdk/src/lib.rs",
      "src/panel/ui/app.tsx",
      "crates/nessa-auth/src/lib.rs",
    ]).commands,
    ["frontend:check", "auth:fmt:check", "auth:clippy", "auth:test", "sdk:check"],
  )
})

test("paths this table does not own run the full local check", () => {
  for (const path of [
    "src-tauri/src/main.rs",
    "Cargo.lock",
    "Cargo.toml",
    "package.json",
    "pnpm-lock.yaml",
    "protocol/defaults/gateway-ports.json",
    "scripts/check-changed.mjs",
    ".github/workflows/local-auth.yml",
    "crates/nessa-gateway-endpoint/src/lib.rs",
    "crates/nessa-app/src/main.rs",
  ]) {
    const result = plan([path])
    assert.equal(result.tier, "full", path)
    assert.deepEqual(result.commands, ["check"])
  }
})

test("each owned crate maps to the package script CI already runs for it", () => {
  assert.deepEqual(plan(["crates/nessa-device-client/src/session.rs"]).commands, [
    "server:fmt:check",
    "server:clippy",
    "server:test",
  ])
  assert.deepEqual(plan(["crates/nessa-server/src/lib.rs"]).commands, [
    "server:fmt:check",
    "server:clippy",
    "server:test",
  ])
  assert.deepEqual(plan(["crates/nessa-protocol/src/lib.rs"]).commands, [
    "server:fmt:check",
    "server:clippy",
    "server:test",
  ])
  assert.deepEqual(plan(["crates/nessa-mcp/src/lib.rs"]).commands, ["mcp:check"])
  assert.deepEqual(plan(["crates/nessa-images/src/lib.rs"]).commands, ["images:check"])
  assert.deepEqual(plan(["crates/nessa-local-database/src/lib.rs"]).commands, [
    "database:check",
  ])
  assert.deepEqual(plan(["scripts/agents/pin-agents.mjs"]).commands, ["agents:check"])
  assert.deepEqual(plan(["docs/generated/client-api.json"]).commands, ["frontend:check"])
})

test("a dotted path is owned only after it is normalized", () => {
  assert.equal(plan(["src/../Cargo.lock"]).tier, "full")
  assert.equal(plan(["scripts/agents/../../Cargo.lock"]).tier, "full")
  assert.equal(plan(["src/../src-tauri/src/main.rs"]).tier, "full")
  assert.deepEqual(plan(["./src/panel/ui/app.tsx"]).commands, ["frontend:check"])
  assert.deepEqual(plan(["src\\panel\\ui\\app.tsx"]).commands, ["frontend:check"])
})

test("a selected script missing from the check order runs the full local check", () => {
  const order = ["frontend:check", "images:check"]
  assert.deepEqual(orderCommands(new Set(["frontend:check"]), order), ["frontend:check"])
  assert.equal(orderCommands(new Set(["desktop:check"]), order), null)
  assert.equal(orderCommands(new Set(["images:check", "desktop:check"]), order), null)
})

test("pnpm check owns the narrow command order", () => {
  const script = JSON.parse(readFileSync("package.json", "utf8")).scripts.check
  const commands = parseCheckScript(script)
  assert.equal(commands.map((command) => `pnpm ${command}`).join(" && "), script)
  assert.equal(parseCheckScript("cargo test"), null)
  assert.equal(plan(["src/panel/ui/app.tsx\nCargo.lock"]).tier, "full")
})

test("a src prefix does not claim src-tauri", () => {
  assert.equal(plan(["src-tauri/tauri.conf.json"]).tier, "full")
  assert.equal(plan(["src/host/window.ts"]).tier, "narrow")
})

test("git discovery includes the branch diff and untracked files", () => {
  const calls = []
  const git = (args) => {
    calls.push(args.join(" "))
    if (args[0] === "merge-base" && args[2] === "origin/main") return "abc"
    if (args[0] === "diff") return "src/panel/ui/app.tsx\0"
    if (args[0] === "ls-files") return "src/new.tsx\0verification/test with spaces.mjs\0"
    return null
  }
  assert.deepEqual(changedPaths(git), [
    "src/panel/ui/app.tsx",
    "src/new.tsx",
    "verification/test with spaces.mjs",
  ])
  assert.equal(calls[0], "merge-base HEAD origin/main")
})

test("a desktop frontend push selects changed-file checks, desktop harness tests and TypeScript without bootstrap or Rust", () => {
  const files = [
    "src/desktop/voice/adapters/webrtc-transport.ts",
    "src/desktop/voice/adapters/webrtc-transport.test.ts",
    "verification/desktop/scripts/talk-permission-handoff.mjs",
    "verification/desktop/evidence/voice-pill-paused-chromium.png",
    "docs/state/services/desktop/voice-call.md",
  ]
  assert.deepEqual(plan(files, { push: true }).commands, [
    "frontend:changed",
    "verify:desktop:test",
    "typecheck",
  ])
  assert.deepEqual(plan(files).commands, ["frontend:check"])
})

test("push uses each fixture and rule owner without including unrelated suites", () => {
  for (const [paths, commands] of [
    [["scripts/cloud-startup.sh"], ["scripts:cloud:test"]],
    [["scripts/cloud/startup.test.mjs"], ["scripts:cloud:test"]],
    [["scripts/ensure-nessa-ui.mjs"], ["scripts:cloud:test", "scripts:ui-tooling:test"]],
    [["scripts/nessa-ui-paths.mjs"], ["scripts:ui-tooling:test"]],
    [
      ["scripts/desktop/install-linux-build-deps.sh"],
      ["scripts:push:test", "scripts:cloud:test"],
    ],
    [["scripts/pre-push.mjs", ".github/workflows/local-auth.yml"], ["scripts:push:test"]],
    [["packages/github-webhooks/src/worker.ts"], ["test:github-webhooks"]],
    [
      ["verification/desktop/fixtures/app-review/main.tsx"],
      ["verify:desktop:test", "typecheck"],
    ],
    [["scripts/eslint/one-clock.mjs"], ["lint", "lint:rules"]],
    [[".prettierignore"], ["format:check"]],
  ]) {
    assert.deepEqual(plan(paths, { push: true }).commands, [
      "frontend:changed",
      ...commands,
    ])
  }
  assert.deepEqual(plan(["Cargo.toml"], { push: true }).commands, ["check"])
  assert.deepEqual(
    plan(["src/desktop/app.tsx", "crates/nessa-auth/src/lib.rs"], { push: true })
      .commands,
    [
      "frontend:changed",
      "verify:desktop:test",
      "typecheck",
      "auth:fmt:check",
      "auth:clippy",
      "auth:test",
    ],
  )
})

test("a full push runs all owners first, independent of file order", () => {
  for (const [owned, commands] of [
    [["scripts/cloud-startup.sh"], ["scripts:cloud:test"]],
    [[".github/workflows/local-auth.yml"], ["scripts:push:test"]],
    [["scripts/nessa-ui-paths.mjs"], ["scripts:ui-tooling:test"]],
    [
      ["scripts/desktop/install-linux-build-deps.sh", "scripts/ensure-nessa-ui.mjs"],
      ["scripts:push:test", "scripts:cloud:test", "scripts:ui-tooling:test"],
    ],
    [
      ["src/desktop/workspace/adapters/in-memory/seeded-workspace.ts"],
      ["verify:desktop:test"],
    ],
  ]) {
    for (const paths of [
      [...owned, "pnpm-lock.yaml"],
      ["pnpm-lock.yaml", ...owned],
      [...owned, "/unowned"],
    ]) {
      const result = plan(paths, { push: true })
      assert.equal(result.tier, "full")
      assert.deepEqual(result.commands, [...commands, "check"])
    }
  }
  assert.deepEqual(plan(["pnpm-lock.yaml"], { push: true }).commands, ["check"])
  assert.deepEqual(plan(["scripts/cloud-startup.sh", "pnpm-lock.yaml"]).commands, [
    "check",
  ])
})

test("desktop helper tests own cross-tree parser and schema inputs", () => {
  for (const file of [
    "src/desktop/workspace/adapters/in-memory/seeded-workspace.ts",
    "src/desktop/split-panes/model/drop.ts",
    "src/desktop/workspace/adapters/gateway/fake-gateway.ts",
  ]) {
    assert.deepEqual(plan([file], { push: true }).commands, [
      "frontend:changed",
      "verify:desktop:test",
      "typecheck",
    ])
  }
  assert.ok(
    plan(["packages/nessa-client/src/protocol/conversation-validate.ts"], {
      push: true,
    }).commands.includes("verify:desktop:test"),
  )
  for (const file of ["schema.sql", "schema_upgrades/12.sql"]) {
    assert.deepEqual(
      plan([`crates/nessa-conversation/src/infrastructure/${file}`], { push: true })
        .commands,
      ["verify:desktop:test", "server:fmt:check", "server:clippy", "server:test"],
    )
  }
})

test("desktop helper ownership covers the client's runtime and SDK model data", () => {
  for (const artifact of [
    "packages/nessa-client/src/index.ts",
    "packages/nessa-client/src/transport/mcp-resource-fetch.ts",
    "packages/nessa-client/package.json",
  ]) {
    assert.deepEqual(plan([artifact], { push: true }).commands, [
      "frontend:changed",
      "verify:desktop:test",
      "client:typecheck",
      "typecheck",
    ])
  }
  const models = "crates/nessa-sdk/data/models.json"
  assert.deepEqual(plan([models], { push: true }).commands, [
    "verify:desktop:test",
    "sdk:check",
  ])
  for (const artifact of [models, "packages/nessa-client/src/index.ts"]) {
    for (const paths of [
      [artifact, "pnpm-lock.yaml"],
      ["pnpm-lock.yaml", artifact],
    ]) {
      assert.deepEqual(plan(paths, { push: true }).commands, [
        "verify:desktop:test",
        "check",
      ])
    }
  }
  assert.deepEqual(plan(["crates/nessa-sdk/src/lib.rs"], { push: true }).commands, [
    "sdk:check",
  ])
  assert.deepEqual(plan(["protocol/defaults/github-app.json"], { push: true }).commands, [
    "verify:desktop:test",
    "check",
  ])
})

test("seeded desktop helpers retain ownership across frontend feature boundaries", () => {
  for (const file of [
    "src/onboarding/model/onboarding.ts",
    "src/host/startup-timing.json",
  ]) {
    assert.deepEqual(plan([file], { push: true }).commands, [
      "frontend:changed",
      "verify:desktop:test",
      "typecheck",
    ])
    assert.deepEqual(plan([file, "pnpm-lock.yaml"], { push: true }).commands, [
      "verify:desktop:test",
      "check",
    ])
  }
})

test("generated Rust and TypeScript artifacts run the same protocol drift check", () => {
  for (const artifact of [
    "packages/nessa-client/src/generated/protocol.ts",
    "packages/nessa-client/src/generated/catalog.ts",
    "packages/nessa-client/src/generated/product.ts",
  ]) {
    assert.deepEqual(plan([artifact], { push: true }).commands, [
      "frontend:changed",
      "verify:desktop:test",
      "protocol:check",
      "client:typecheck",
      "typecheck",
    ])
    assert.deepEqual(plan(["pnpm-lock.yaml", artifact], { push: true }).commands, [
      "verify:desktop:test",
      "protocol:check",
      "check",
    ])
  }
  for (const artifact of [
    "crates/nessa-protocol/src/product/generated.rs",
    "crates/nessa-protocol/src/product_contract/generated.rs",
    "crates/nessa-protocol/src/protocol/generated_catalog.rs",
    "crates/nessa-protocol/src/protocol/generated_types.rs",
  ]) {
    assert.deepEqual(plan([artifact], { push: true }).commands, [
      "protocol:check",
      "server:fmt:check",
      "server:clippy",
      "server:test",
    ])
    for (const paths of [
      [artifact, "pnpm-lock.yaml"],
      ["pnpm-lock.yaml", artifact],
    ]) {
      assert.deepEqual(plan(paths, { push: true }).commands, ["protocol:check", "check"])
    }
  }
  for (const artifact of [
    "protocol/product/surface-catalog.generated.json",
    "protocol/product/pairing-values.generated.json",
    "protocol/product/v1.json",
    "src-tauri/src/vault/application/contract.rs",
  ]) {
    assert.deepEqual(plan([artifact], { push: true }).commands, [
      "protocol:check",
      "check",
    ])
  }
  assert.deepEqual(
    plan(["crates/nessa-auth/src/domain/pairing/value_objects/wire_values.rs"], {
      push: true,
    }).commands,
    ["protocol:check", "auth:fmt:check", "auth:clippy", "auth:test"],
  )
  assert.deepEqual(
    plan(["crates/nessa-protocol/src/protocol/encode.rs"], { push: true }).commands,
    ["server:fmt:check", "server:clippy", "server:test"],
  )
  for (const file of [
    "scripts/check-protocol.mjs",
    "scripts/check-product-protocol.mjs",
    "scripts/generate-protocol-types.mjs",
    "scripts/generate-product-protocol.mjs",
    "scripts/product-protocol/outputs.mjs",
    "scripts/product-protocol/protocol-generation.test.mjs",
  ]) {
    assert.deepEqual(plan([file], { push: true }).commands, [
      "scripts:push:test",
      "protocol:check",
      "check",
    ])
  }
})

test("changing root test cannot substitute for the webhook owner's check", () => {
  const manifest = pushManifestChanges(
    JSON.stringify({ scripts: { test: "pnpm test:github-webhooks" } }),
    JSON.stringify({ scripts: { test: "vitest run" } }),
  )
  const webhook = "packages/github-webhooks/src/worker.ts"
  assert.deepEqual(plan(["package.json", webhook], { push: true, manifest }).commands, [
    "scripts:push:test",
    "test:github-webhooks",
    "check",
  ])
  assert.deepEqual(plan(["vite.config.ts", webhook], { push: true }).commands, [
    "frontend:changed",
    "verify:desktop:test",
    "typecheck",
    "test",
    "test:github-webhooks",
  ])
})

test("direct tooling owners actually invoke their suites", () => {
  const { scripts } = JSON.parse(readFileSync("package.json", "utf8"))
  assert.ok(
    scripts["scripts:push:test"]
      .split(" ")
      .includes("scripts/desktop/ci-harness.test.mjs"),
  )
  assert.deepEqual(scripts["scripts:ui-tooling:test"].split(" ").slice(2), [
    "scripts/ensure-nessa-ui.test.mjs",
    "scripts/nessa-ui-paths.test.mjs",
  ])
  assert.ok(
    scripts["verify:desktop:test"]
      .split(" ")
      .includes("verification/desktop/scripts/lib/*.test.mjs"),
  )
})

test("the shared thread report fixture selects its Rust and frontend tests", () => {
  assert.deepEqual(
    plan(["crates/nessa-conversation/tests/fixtures/thread-report.json"], { push: true })
      .commands,
    ["frontend:changed", "server:fmt:check", "server:clippy", "server:test"],
  )
})

test("a manifest change is narrow only for push-owned scripts, and runs the changed wrappers", () => {
  const base = { scripts: { check: "pnpm frontend:check" } }
  const changed = (before, after) =>
    pushManifestChanges(JSON.stringify(before), JSON.stringify(after))
  assert.deepEqual(plan(["package.json"], { push: true }).commands, [
    "scripts:push:test",
    "check",
  ])
  for (const command of [
    "frontend:changed",
    "scripts:push:test",
    "scripts:cloud:test",
    "scripts:ui-tooling:test",
    "verify:desktop:test",
    "protocol:check",
    "test:github-webhooks",
  ]) {
    const next = { scripts: { ...base.scripts, [command]: 'node -e "process.exit(1)"' } }
    for (const manifest of [changed(base, next), changed(next, base)]) {
      assert.deepEqual(manifest, { commands: [command], narrow: true })
      const result = plan(["package.json"], { push: true, manifest })
      assert.equal(result.tier, "narrow")
      assert.deepEqual(result.commands, [
        ...new Set(["frontend:changed", "scripts:push:test", command]),
      ])
    }
    const manifest = changed(base, { ...next, dependencies: { foo: "1.0.0" } })
    assert.equal(manifest.narrow, false)
    assert.deepEqual(plan(["package.json"], { push: true, manifest }).commands, [
      ...new Set(
        command === "frontend:changed"
          ? [command, "scripts:push:test"]
          : ["scripts:push:test", command],
      ),
      "check",
    ])
  }
  const manifest = changed(base, {
    scripts: { ...base.scripts, "test:github-webhooks": "node test" },
  })
  assert.deepEqual(
    plan(["package.json", "vitest.config.ts"], { push: true, manifest }).commands,
    [
      "frontend:changed",
      "scripts:push:test",
      "typecheck",
      "test",
      "test:github-webhooks",
    ],
  )
})

test("literal Git names keep their spelling instead of borrowing CLI ownership", () => {
  assert.equal(plan(["src\\scratch.ts"], { push: true, git: true }).tier, "full")
  assert.equal(plan([" src/scratch.ts"], { push: true, git: true }).tier, "full")
  assert.equal(plan(["README.md "], { push: true, git: true }).tier, "full")
  assert.deepEqual(
    plan(["src/file with spaces.ts"], { push: true, git: true }).commands,
    ["frontend:changed", "verify:desktop:test", "typecheck"],
  )
  assert.deepEqual(
    plan(["scripts/cloud/startup.test.mjs", "src\\scratch.ts"], { push: true, git: true })
      .commands,
    ["scripts:cloud:test", "check"],
  )
})

test("git discovery fails closed when the base cannot be named", () => {
  assert.deepEqual(
    changedPaths(() => null),
    [],
  )
  assert.equal(plan(changedPaths(() => null)).tier, "full")
})

test("an empty pipe is an empty list, and arguments do not need --", () => {
  const empty = spawnSync(process.execPath, ["scripts/check-changed.mjs", "--plan"], {
    input: "",
    encoding: "utf8",
  })
  assert.equal(empty.status, 0)
  assert.equal(empty.stderr, "")
  assert.equal(
    JSON.parse(empty.stdout).reason,
    "an empty file list is not a narrowed check",
  )

  const named = spawnSync(
    process.execPath,
    ["scripts/check-changed.mjs", "--plan", "src/panel/ui/app.tsx"],
    { encoding: "utf8" },
  )
  assert.equal(named.status, 0)
  assert.deepEqual(JSON.parse(named.stdout).commands, ["frontend:check"])
})

test("the plan command prints JSON on stdout and does not run pnpm", () => {
  const result = spawnSync(
    process.execPath,
    ["scripts/check-changed.mjs", "--plan", "--", "src/panel/ui/app.tsx"],
    { encoding: "utf8" },
  )
  assert.equal(result.status, 0)
  assert.equal(result.stderr, "")
  assert.deepEqual(JSON.parse(result.stdout), plan(["src/panel/ui/app.tsx"]))
})

test("explicit Git discovery includes committed, staged, unstaged and untracked changes with piped stdin", (t) => {
  const root = mkdtempSync(join(tmpdir(), "nessa-changed-discovery-"))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  const git = (...args) => execFileSync("git", args, { cwd: root, stdio: "pipe" })
  const write = (path, text) => {
    const file = join(root, path)
    mkdirSync(dirname(file), { recursive: true })
    writeFileSync(file, text)
  }
  const discover = (...args) => {
    const result = spawnSync(
      process.execPath,
      [fileURLToPath(new URL("./check-changed.mjs", import.meta.url)), "--plan", ...args],
      { cwd: root, input: "Cargo.lock\n", encoding: "utf8" },
    )
    assert.equal(result.status, 0, result.stderr)
    assert.equal(result.stderr, "")
    return JSON.parse(result.stdout)
  }
  git("init", "--initial-branch=main")
  git("config", "user.name", "Changed-check fixture")
  git("config", "user.email", "changed-check@localhost")
  for (const path of [
    "src/panel.tsx",
    "crates/nessa-sdk/src/lib.rs",
    "crates/nessa-auth/src/lib.rs",
  ])
    write(path, "initial\n")
  git("add", ".")
  git("-c", "commit.gpgsign=false", "commit", "-m", "base")
  git("update-ref", "refs/remotes/origin/main", "HEAD")
  git("checkout", "-b", "topic")
  assert.equal(discover("--git").tier, "full", "empty discovery stays full")

  write("src/panel.tsx", "committed\n")
  git("add", ".")
  git("-c", "commit.gpgsign=false", "commit", "-m", "branch change")
  write("crates/nessa-sdk/src/lib.rs", "staged\n")
  git("add", "crates/nessa-sdk/src/lib.rs")
  write("crates/nessa-auth/src/lib.rs", "unstaged\n")
  write("crates/nessa-server/src/new.rs", "untracked\n")
  const expected = plan([
    "src/panel.tsx",
    "crates/nessa-sdk/src/lib.rs",
    "crates/nessa-auth/src/lib.rs",
    "crates/nessa-server/src/new.rs",
  ])
  assert.deepEqual(discover("--git"), expected)
  assert.deepEqual(discover("--", "--git"), expected)
  assert.equal(discover().tier, "full", "stdin remains an explicit unknown path")
  assert.equal(discover("--").tier, "full", "explicit empty paths ignore stdin")

  write("Cargo.lock", "unknown path\n")
  assert.equal(discover("--git").tier, "full", "unknown discovered paths stay full")
  rmSync(join(root, "Cargo.lock"))
  if (process.platform !== "win32") {
    write("src\\scratch.ts", "Git stores a backslash in this root filename\n")
    assert.equal(discover("--git").tier, "full")
    assert.equal(discover("--push", "--git").tier, "full")
    rmSync(join(root, "src\\scratch.ts"))
  }
  git("update-ref", "-d", "refs/remotes/origin/main")
  assert.deepEqual(discover("--git"), expected, "local main remains the fallback")
  git("branch", "-D", "main")
  assert.equal(discover("--git").tier, "full", "missing bases stay full")
})

test("Git discovery refuses mixed paths rather than silently omitting them", () => {
  for (const args of [
    ["--git", "Cargo.lock"],
    ["--", "--git", "Cargo.lock"],
  ]) {
    const result = spawnSync(
      process.execPath,
      ["scripts/check-changed.mjs", "--plan", ...args],
      { input: "", encoding: "utf8" },
    )
    assert.notEqual(result.status, 0)
    assert.equal(result.stdout, "")
    assert.match(result.stderr, /--git cannot be combined with paths/)
  }
})

test("selected checks spawn pnpm directly, and through cmd.exe on Windows", () => {
  const calls = []
  const spawn = (file, args, options) => {
    calls.push({ file, args, options })
    return { status: 0 }
  }
  assert.equal(runScripts(["frontend:check", "sdk:check"], spawn, "linux"), 0)
  assert.deepEqual(calls, [
    {
      file: "pnpm",
      args: ["frontend:check"],
      options: { stdio: "inherit" },
    },
    {
      file: "pnpm",
      args: ["sdk:check"],
      options: { stdio: "inherit" },
    },
  ])

  calls.length = 0
  assert.equal(runScripts(["frontend:check"], spawn, "darwin"), 0)
  assert.equal(calls[0].file, "pnpm")
  assert.equal(calls[0].options.shell, undefined)

  calls.length = 0
  assert.equal(runScripts(["frontend:check"], spawn, "win32"), 0)
  const windows = pnpmInvocation("frontend:check", "win32")
  assert.deepEqual(calls, [windows])
  assert.match(windows.file, /cmd\.exe$/i)
  assert.deepEqual(windows.args, ["/d", "/s", "/c", '"pnpm frontend:check"'])
  assert.equal(windows.options.windowsVerbatimArguments, true)
  assert.equal(windows.options.shell, undefined)
})

test("a pnpm script name with shell metacharacters is refused before spawn", () => {
  for (const command of [
    "frontend:check && calc",
    "check\n",
    "check|more",
    "check>out",
  ]) {
    assert.throws(() => pnpmInvocation(command, "win32"), /not one token/)
    assert.throws(() => pnpmInvocation(command, "linux"), /not one token/)
  }
})

test("a failing check stops the chain and a spawn error is thrown", () => {
  const calls = []
  const spawn = (file, args) => {
    calls.push(args)
    return { status: 2 }
  }
  assert.equal(runScripts(["frontend:check", "sdk:check"], spawn, "linux"), 2)
  assert.deepEqual(calls, [["frontend:check"]])

  const error = Object.assign(new Error("spawn pnpm ENOENT"), { code: "ENOENT" })
  assert.throws(
    () => runScripts(["frontend:check"], () => ({ error, status: null }), "linux"),
    /ENOENT/,
  )
})

test("required CI does not call the local narrower", () => {
  const workflow = readFileSync(".github/workflows/local-auth.yml", "utf8")
  assert.equal(workflow.includes("check-changed"), false)
  assert.equal(workflow.includes("check:changed"), false)
})
