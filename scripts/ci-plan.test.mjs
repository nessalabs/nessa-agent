import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"

import {
  FILES_API_LIMIT,
  RUST_TEST_PACKAGES,
  STRESS_EVENTS,
  STRESS_SHARDS,
  githubOutput,
  memberManifest,
  planChange,
  PLATFORM_CODE,
  platformModuleFiles,
  readWorkspace,
  stressShards,
  WINDOWS_SCHEDULE,
  stringLiterals,
  workspaceGraph,
} from "./ci-plan.mjs"
import { packageArguments } from "./rust-packages.mjs"

/**
 * This plan decides which Rust suites a pull request runs. Every case here is
 * about the direction it may be wrong in: a suite that runs and could not have
 * failed costs minutes, and a suite skipped that would have failed is silent.
 * So most cases are about what still reaches everything.
 */

const manifest = (name, deps = []) =>
  `[package]\nname = "${name}"\n\n[dependencies]\n${deps
    .map((dep) => `${dep} = { path = "../${dep}" }`)
    .join("\n")}\n`

// A small workspace with the real crates' shape: storage at the bottom, the
// SDK over it, the protocol over the SDK, the server over everything, and a
// desktop crate that reads a frontend file.
const graph = workspaceGraph([
  {
    dir: "crates/nessa-local-storage",
    manifest: manifest("nessa-local-storage"),
    text: "",
  },
  { dir: "crates/nessa-timer", manifest: manifest("nessa-timer"), text: "" },
  {
    dir: "crates/nessa-sdk",
    manifest: manifest("nessa-sdk", ["nessa-local-storage", "nessa-timer"]),
    text: "",
  },
  {
    dir: "crates/nessa-protocol",
    manifest: manifest("nessa-protocol", ["nessa-sdk"]),
    text: `"../../nessa-client-core/src/hosted/http.rs" "src/hostname.ts"`,
  },
  {
    dir: "crates/nessa-server",
    manifest: manifest("nessa-server", ["nessa-sdk", "nessa-protocol", "nessa-timer"]),
    text: `"/../../docs/limits.md" "../../../../src/onboarding/adapters/agents.ts" "../../src/keychain/prompt.json"`,
    platformFiles: [
      "crates/nessa-server/src/keychain.rs",
      "crates/nessa-server/src/sandbox.rs",
      "crates/nessa-server/src/sandbox/",
    ],
    platformText: `"tunnel-releases.json" "../../src/keychain/prompt.json"`,
  },
  {
    dir: "src-tauri",
    manifest: `[package]\nname = "nessa-app"\n\n[dependencies]\nnessa-local-storage = { path = "../crates/nessa-local-storage" }\n`,
    text: `"../../src/host/window.ts" "../src/desktop/styles.css"`,
  },
])

const plan = (...files) =>
  planChange(
    files.map((file) =>
      typeof file === "string" ? { filename: file, patch: "+ok" } : file,
    ),
    graph,
  )

test("a change with no Rust consequence runs no Rust suite", () => {
  const ui = plan("src/desktop/workspace/ui/transcript/transcript.tsx", "src/styles.css")
  assert.equal(ui.code, true)
  assert.equal(ui.rust, false)
  assert.deepEqual(ui.rustPackages, [])
  assert.equal(ui.sdk, false)
  assert.equal(ui.platformTests, false)
})

test("a frontend file the desktop crate embeds reaches only the desktop crate", () => {
  // nessa-app is outside the tested crate list; its own checks are the
  // desktop jobs, which this plan never skips.
  const embedded = plan("src/host/window.ts")
  assert.equal(embedded.rust, false)
  assert.ok(embedded.reasons.some((reason) => reason.includes("named by nessa-app")))
})

test("a path is named only whole: src/hosted.rs does not name src/host", () => {
  const embedded = plan("src/host/window.ts")
  assert.ok(!embedded.reasons.some((reason) => reason.includes("nessa-protocol")))
})

test("a frontend file a server test reads reaches the server", () => {
  const read = plan("src/onboarding/adapters/agents.ts")
  assert.deepEqual(read.rustPackages, ["nessa-server"])
  assert.equal(read.sdk, false)
})

test("a crate change reaches that crate and everything that depends on it", () => {
  assert.deepEqual(plan("crates/nessa-server/src/webhooks/mod.rs").rustPackages, [
    "nessa-server",
  ])
  assert.deepEqual(plan("crates/nessa-sdk/src/lib.rs").rustPackages, [
    "nessa-protocol",
    "nessa-sdk",
    "nessa-server",
  ])
  const storage = plan("crates/nessa-local-storage/src/lib.rs")
  assert.deepEqual(storage.rustPackages, [
    "nessa-local-storage",
    "nessa-protocol",
    "nessa-sdk",
    "nessa-server",
  ])
  assert.equal(storage.sdk, true)
})

test("a crate that reads another crate's files by path is reached by them", () => {
  const reading = workspaceGraph([
    { dir: "crates/nessa-sdk", manifest: manifest("nessa-sdk"), text: "" },
    {
      dir: "crates/nessa-conversation",
      manifest: manifest("nessa-conversation", ["nessa-sdk"]),
      text: `"../../nessa-server/src/devices/infrastructure/machine.rs"`,
    },
    {
      dir: "crates/nessa-server",
      manifest: manifest("nessa-server", ["nessa-conversation"]),
      text: "",
    },
  ])
  const change = planChange(
    [
      {
        filename: "crates/nessa-server/src/devices/infrastructure/machine.rs",
        patch: "+ok",
      },
    ],
    reading,
  )
  assert.deepEqual(change.rustPackages, ["nessa-conversation", "nessa-server"])
})

test("a crate that embeds another crate's data file is reached by it", () => {
  const embedding = workspaceGraph([
    {
      dir: "crates/nessa-conversation",
      manifest: manifest("nessa-conversation"),
      text: `"../../../../nessa-device-pairing/data/tunnel-releases.json"`,
    },
    {
      dir: "crates/nessa-device-pairing",
      manifest: manifest("nessa-device-pairing"),
      text: "",
    },
  ])
  const reached = (filename) =>
    planChange([{ filename, patch: "+ok" }], embedding).rustPackages
  assert.ok(
    reached("crates/nessa-device-pairing/data/tunnel-releases.json").includes(
      "nessa-conversation",
    ),
  )
  assert.deepEqual(reached("crates/nessa-device-pairing/data/other.json"), [
    "nessa-device-pairing",
  ])
})

test("a renamed file counts at both its old and new path", () => {
  const moved = plan({
    filename: "crates/nessa-server/src/a.rs",
    previous_filename: "crates/nessa-sdk/src/a.rs",
    patch: "",
  })
  assert.ok(moved.rustPackages.includes("nessa-sdk"))
})

test("anything outside the members and the frontend roots reaches every crate", () => {
  for (const path of [
    "Cargo.lock",
    "Cargo.toml",
    // Cargo unifies features across every listed crate, so one crate's
    // manifest can change how the others build.
    "crates/nessa-timer/Cargo.toml",
    "src-tauri/Cargo.toml",
    "rust-toolchain.toml",
    "protocol/product/manifest.json",
    "scripts/cargo-test-parallel.mjs",
    ".github/workflows/local-auth.yml",
    "justfile",
    "some/new/folder/file.txt",
  ]) {
    const all = plan(path)
    assert.deepEqual(all.rustPackages, RUST_TEST_PACKAGES, path)
    assert.equal(all.sdk, true, path)
    assert.equal(all.platformTests, true, path)
  }
})

test("only an explicit pull request narrows, and nothing else reads the tree", () => {
  for (const event of ["push", "workflow_dispatch"]) {
    const all = planChange([{ filename: "src/styles.css" }], null, { event })
    assert.deepEqual(all.rustPackages, RUST_TEST_PACKAGES)
    assert.equal(all.platformTests, true)
    assert.equal(all.full, true)
  }
})

test("a merge queue entry lints every crate and leaves the long suites to its pull request", () => {
  for (const files of [
    [],
    [{ filename: "README.md" }],
    [{ filename: "src/styles.css" }],
  ]) {
    const merge = planChange(files, null, { event: "merge_group" })
    assert.equal(merge.code, true)
    assert.equal(merge.rust, true)
    assert.deepEqual(merge.rustPackages, RUST_TEST_PACKAGES)
    assert.equal(merge.full, false)
    assert.equal(merge.sdk, false)
    assert.equal(merge.platformTests, false)
    assert.equal(merge.windows, false)
    assert.deepEqual(merge.stressShards, [])
    assert.match(githubOutput(merge), /^full=false$/m)
    assert.match(githubOutput(merge), /^stress=false$/m)
  }
})

test("only a scheduled or hand-started run runs the stress shards", () => {
  const shards = stressShards(STRESS_SHARDS)
  assert.equal(shards.length, STRESS_SHARDS)
  assert.equal(new Set(shards).size, STRESS_SHARDS)
  for (const event of STRESS_EVENTS) {
    const plan = planChange([], null, { event })
    assert.deepEqual(plan.stressShards, shards)
    assert.match(githubOutput(plan), /^stress=true$/m)
    assert.ok(
      githubOutput(plan)
        .split("\n")
        .includes(`stress_shards=${JSON.stringify(shards)}`),
    )
  }
  assert.deepEqual(STRESS_EVENTS.toSorted(), ["schedule", "workflow_dispatch"])
  for (const plan of [
    planChange([], graph),
    planChange([{ filename: "README.md" }], graph),
    planChange([{ filename: "src/styles.css" }], graph),
    planChange([{ filename: "crates/nessa-sdk/src/lib.rs" }], graph),
    planChange([], null, { event: "push" }),
    planChange([], null, { event: "merge_group" }),
    planChange([], null, { event: "superseded" }),
  ]) {
    assert.deepEqual(plan.stressShards, [])
    assert.match(githubOutput(plan), /^stress=false$/m)
    assert.match(githubOutput(plan), /^stress_shards=\["none"\]$/m)
  }
  assert.match(
    githubOutput(planChange([], null, { event: "superseded" })),
    /^windows=false$/m,
  )
  const workflow = readFileSync(
    new URL("../.github/workflows/local-auth.yml", import.meta.url),
    "utf8",
  )
  assert.match(workflow, /^ {2}schedule:\r?\n {4}- cron: "17 0,12,18 \* \* \*"\r?$/m)
})

test("the Windows tests run once a night and when started by hand", () => {
  const windows = (options) => planChange([], graph, options).windows
  assert.equal(windows({ event: "schedule", schedule: WINDOWS_SCHEDULE }), true)
  assert.equal(windows({ event: "workflow_dispatch" }), true)
  assert.equal(windows({ event: "schedule", schedule: "17 0,12,18 * * *" }), false)
  for (const event of ["schedule", "push", "pull_request", "merge_group", "superseded"])
    assert.equal(windows({ event }), false, event)
  const workflow = readFileSync(
    new URL("../.github/workflows/local-auth.yml", import.meta.url),
    "utf8",
  )
  const crons = [...workflow.matchAll(/^ {4}- cron: "([^"]+)"\r?$/gm)].map(
    (match) => match[1],
  )
  assert.deepEqual(crons, ["17 0,12,18 * * *", WINDOWS_SCHEDULE])
  assert.match(workflow, /SCHEDULE: \$\{\{ github\.event\.schedule \}\}/)
  assert.ok(
    workflow.includes(
      "node scripts/rust-packages.mjs tested cargo check --locked -p nessa-gateway-endpoint -p nessa-local-database CRATES --all-targets\n",
    ),
  )
})

test("every plan outside the merge queue runs the long suites", () => {
  const plans = [
    planChange([], graph),
    planChange([{ filename: "README.md" }], graph),
    planChange([{ filename: "src/styles.css" }], graph),
    planChange([{ filename: "crates/nessa-sdk/src/lib.rs" }], graph),
    planChange([{ filename: "Cargo.lock" }], graph),
  ]
  for (const plan of plans) {
    assert.equal(plan.full, true)
    assert.match(githubOutput(plan), /^full=true$/m)
  }
})

test("an empty or possibly cut file list runs everything", () => {
  assert.equal(planChange([], graph).platformTests, true)
  const many = Array.from({ length: FILES_API_LIMIT }, (_, index) => ({
    filename: `src/file-${index}.ts`,
  }))
  assert.deepEqual(planChange(many, graph).rustPackages, RUST_TEST_PACKAGES)
})

test("Markdown alone still skips everything, as documentation-only says", () => {
  const docs = plan("README.md", "crates/nessa-sdk/docs/claude-acp.md")
  assert.equal(docs.code, false)
  assert.equal(docs.rust, false)
})

test("a Markdown file a Rust test reads reaches that test's crate", () => {
  for (const files of [["docs/limits.md"], ["docs/limits.md", "src/styles.css"]]) {
    const limits = plan(...files)
    assert.equal(limits.code, true)
    assert.deepEqual(limits.rustPackages, ["nessa-server"])
  }
})

test("macOS and Windows test suites run only for platform code", () => {
  assert.equal(
    plan({
      filename: "crates/nessa-server/src/a.rs",
      patch: "@@ -1 +1 @@\n-let a = 1;\n+let a = 2;",
    }).platformTests,
    false,
  )
  for (const line of [
    "+#[cfg(unix)]",
    "-#[cfg(windows)]",
    '+    if cfg!(target_os = "macos") {',
    "+use std::os::unix::fs::PermissionsExt;",
    "+#[cfg(not(test))]",
  ]) {
    const changed = plan({
      filename: "crates/nessa-server/src/a.rs",
      patch: `@@ -1 +1 @@\n${line}`,
    })
    assert.equal(changed.platformTests, true, line)
  }
  // A platform word in an unchanged context line of a shared file is not a
  // change to it.
  assert.equal(
    plan({
      filename: "crates/nessa-server/src/a.rs",
      patch: "@@ -1 +1 @@\n // unix sockets\n+let a = 2;",
    }).platformTests,
    false,
  )
})

test("any change to a platform file or module runs the platform suites", () => {
  // The edited line names no platform, but the file holds platform code, so
  // the line may sit inside a `#[cfg(windows)]` block.
  for (const filename of [
    "crates/nessa-server/src/keychain.rs",
    "crates/nessa-server/src/sandbox.rs",
    "crates/nessa-server/src/sandbox/rules/apply.rs",
  ]) {
    const changed = plan({ filename, patch: "@@ -1 +1 @@\n-let a = 1;\n+let a = 2;" })
    assert.equal(changed.platformTests, true, filename)
  }
  assert.equal(
    plan({ filename: "crates/nessa-server/src/sandboxes.rs", patch: "+let a = 2;" })
      .platformTests,
    false,
  )
})

test("a data file only platform code reads runs the platform suites", () => {
  assert.equal(plan("crates/nessa-server/data/tunnel-releases.json").platformTests, true)
  assert.equal(plan("crates/nessa-server/data/other.json").platformTests, false)
  assert.equal(plan("src/keychain/prompt.json").platformTests, true)
})

test("removing the last system-crate call is a platform change", () => {
  const removed = plan({
    filename: "crates/nessa-server/src/a.rs",
    patch: "@@ -1 +1 @@\n-    unsafe { windows_sys::Win32::Foundation::CloseHandle(h) };",
  })
  assert.equal(removed.platformTests, true)
})

test("a build script reading the target system is a platform change", () => {
  const build = plan({
    filename: "crates/nessa-server/build.rs",
    patch: '@@ -1 +1 @@\n-    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "macos" {',
  })
  assert.equal(build.platformTests, true)
  assert.ok(PLATFORM_CODE.test('let os = env::var("CARGO_CFG_TARGET_OS");'))
})

test("a comment full of slashes after a platform cfg is read in linear time", () => {
  const started = performance.now()
  for (const line of ["/".repeat(200), `// see ${"// x ".repeat(60)}`])
    assert.deepEqual(
      platformModuleFiles("crates/x/src/lib.rs", `#[cfg(windows)]\n${line}\nfn x() {}\n`),
      [],
    )
  assert.ok(performance.now() - started < 1000)
})

test("a module declared under a platform cfg marks its file and folder", () => {
  const source = [
    '#[cfg(target_os = "macos")]',
    "mod keychain;",
    "#[cfg(unix)]",
    "#[allow(dead_code)]",
    "pub(crate) mod sockets;",
    "#[cfg(windows)]",
    '#[path = "../tests/windows_acl.rs"]',
    "mod acl;",
    "#[cfg(test)]",
    "mod tests;",
    "mod shared;",
  ].join("\n")
  assert.deepEqual(platformModuleFiles("crates/x/src/lib.rs", source), [
    "crates/x/src/keychain.rs",
    "crates/x/src/keychain/",
    "crates/x/src/sockets.rs",
    "crates/x/src/sockets/",
    "crates/x/tests/windows_acl.rs",
    "crates/x/tests/windows_acl/",
  ])
  // A file that is not `mod.rs` or `lib.rs` usually holds its children in its
  // own folder.
  assert.deepEqual(
    platformModuleFiles("crates/x/src/gateway.rs", "#[cfg(unix)]\nmod peer;"),
    [
      // `gateway.rs` may be a crate root (a `[[bin]]`), so both homes count.
      "crates/x/src/peer.rs",
      "crates/x/src/peer/",
      "crates/x/src/gateway/peer.rs",
      "crates/x/src/gateway/peer/",
    ],
  )
  // rustfmt wraps a long cfg; a comment may sit between it and the module.
  assert.deepEqual(
    platformModuleFiles(
      "crates/x/tests/it.rs",
      '#[cfg(any(\n    target_os = "macos",\n    windows\n))]\n/// Native only.\nmod native;\n#[cfg(test)] mod plain;',
    ),
    [
      "crates/x/tests/native.rs",
      "crates/x/tests/native/",
      "crates/x/tests/it/native.rs",
      "crates/x/tests/it/native/",
    ],
  )
  assert.ok(
    PLATFORM_CODE.test('#[cfg(all(\n    test,\n    target_os = "macos"\n))]\nfn a() {}'),
  )
  assert.ok(!PLATFORM_CODE.test("#[cfg(test)]\nfn a() { let windows = 2; }"))
})

test("a platform-named path or a missing diff runs the platform suites", () => {
  assert.equal(
    plan("crates/nessa-server/src/gateway/macos/staging.rs").platformTests,
    true,
  )
  assert.equal(plan("crates/nessa-server/src/platform_paths.rs").platformTests, true)
  assert.equal(plan({ filename: "crates/nessa-server/src/big.rs" }).platformTests, true)
  // The files API sends `null` for a missing diff or an unrenamed file.
  assert.equal(
    plan({
      filename: "crates/nessa-server/src/big.rs",
      previous_filename: null,
      patch: null,
    }).platformTests,
    true,
  )
})

test("a comment that cites a path does not count as reading it", () => {
  assert.deepEqual(
    stringLiterals(
      '/// See `verification/desktop/scripts/stress.mjs`.\n// "src/x.ts"\nlet a = include_str!("../src/host/window.ts"); let b = "a\\"b";',
    ),
    ['"../src/host/window.ts"', '"a\\"b"'],
  )
})

test("a manifest is read for its name and every kind of path dependency", () => {
  assert.deepEqual(
    memberManifest(
      '[package]\nname = "x"\n[dependencies]\na = { path = "../a" }\n[dev-dependencies]\nb = { path = "../b", features = ["t"] }\n[build-dependencies]\nc = { path = "../c" }\n',
    ),
    { name: "x", paths: ["../a", "../b", "../c"] },
  )
})

test("the release packaging is built here only when the packaging changes", () => {
  for (const path of [
    "scripts/desktop/prepare-runtime.mjs",
    "scripts/desktop/host-bundle.mjs",
    "scripts/terminal/ghostty.sh",
    "src-tauri/tauri.conf.json",
    "crates/nessa-sdk/harnesses/claude-acp/package.json",
    "Cargo.lock",
  ])
    assert.equal(plan(path).packaging, true, path)
  for (const path of ["crates/nessa-server/src/a.rs", "src/desktop/a.tsx"])
    assert.equal(plan(path).packaging, false, path)
  assert.equal(planChange([], null, { event: "push" }).packaging, false)
  assert.equal(planChange([], null, { event: "merge_group" }).packaging, false)
  assert.equal(planChange([], null, { event: "schedule" }).packaging, true)
})

test("the GitHub output spells every answer, the package list as cargo takes it", () => {
  const output = githubOutput(plan("crates/nessa-server/src/a.rs"))
  assert.equal(
    output,
    [
      "code=true",
      "rust=true",
      "rust_packages=-p nessa-server",
      "sdk=false",
      "platform_tests=false",
      "full=true",
      "windows=false",
      "packaging=false",
      "stress=false",
      'stress_shards=["none"]',
      "",
    ].join("\n"),
  )
  assert.equal(packageArguments([]), "")
})

test("the real workspace reads, and every tested crate is a member", () => {
  const real = readWorkspace(new URL("..", import.meta.url).pathname)
  const names = real.members.map((member) => member.name)
  for (const name of RUST_TEST_PACKAGES) assert.ok(names.includes(name), name)
  // Facts the narrowing relies on, checked against the tree rather than assumed.
  assert.ok(real.dependents.get("nessa-sdk").has("nessa-server"))
  assert.ok(real.dependents.get("nessa-types").has("nessa-protocol"))
  const ui = planChange(
    [{ filename: "src/desktop/workspace/ui/transcript/transcript.tsx" }],
    real,
  )
  assert.equal(ui.rust, false)
  const host = planChange([{ filename: "src/host/window.ts" }], real)
  assert.equal(host.rust, false)
  assert.ok(host.reasons.some((reason) => reason.includes("nessa-app")))
  const limits = planChange([{ filename: "docs/limits.md", patch: "+a" }], real)
  assert.ok(limits.rustPackages.includes("nessa-server"))
  const pins = "crates/nessa-device-pairing/data/tunnel-releases.json"
  assert.ok(
    planChange([{ filename: pins }], real).rustPackages.includes(
      "nessa-gateway-machines",
    ),
  )
  // `windows-server-tests` is skipped on `platform_tests` alone. That is right
  // only while every tested crate leads to the server.
  for (const name of RUST_TEST_PACKAGES) {
    const reach = new Set([name])
    const queue = [name]
    while (queue.length > 0)
      for (const next of real.dependents.get(queue.pop()) ?? [])
        if (!reach.has(next)) reach.add(next) && queue.push(next)
    assert.ok(
      reach.has("nessa-server"),
      `${name} does not lead to nessa-server: give it a CI step and an entry in NOT_SHARED (scripts/rust-packages.mjs)`,
    )
  }
  // The platform scan sees the real platform modules.
  const storage = real.members.find((member) => member.name === "nessa-local-storage")
  assert.ok(storage.platformFiles.includes("crates/nessa-local-storage/src/windows/"))
})

test("the workflow builds this script's list and narrows only the Linux run", () => {
  const workflow = readFileSync(
    new URL("../.github/workflows/local-auth.yml", import.meta.url),
    "utf8",
  )
  assert.ok(
    workflow.includes(
      "node scripts/rust-packages.mjs tested cargo clippy CRATES --all-targets",
    ),
  )
  assert.ok(
    workflow.includes(
      `--run-packages "\${{ runner.os == 'Linux' && needs.changes.outputs.rust_packages || '' }}" -- CRATES`,
    ),
  )
  assert.ok(workflow.includes("node scripts/ci-plan.mjs --files-jsonl --github-output"))
  // The macOS and Windows suites, and the steps that only they run, wait on
  // the plan's platform answer.
  assert.match(
    workflow,
    /if: \$\{\{ !cancelled\(\) && needs\.changes\.outputs\.rust != 'false' && \(runner\.os == 'Linux' \|\| needs\.changes\.outputs\.platform_tests != 'false'\)/,
  )
  assert.match(
    workflow,
    /if: \$\{\{ !cancelled\(\) && runner\.os == 'Windows' && needs\.changes\.outputs\.platform_tests != 'false'/,
  )
  assert.match(
    workflow,
    /if: runner\.os == 'Windows' && !cancelled\(\) && needs\.changes\.outputs\.platform_tests != 'false'/,
  )
})
