import assert from "node:assert/strict"
import { existsSync, readFileSync, readdirSync } from "node:fs"
import test from "node:test"

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8")
const exists = (path) => existsSync(new URL(`../${path}`, import.meta.url))

/** The attribute that turns clippy.toml's clock and process bans on for a crate root. */
const ONE_CLOCK =
  "#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]"

/**
 * Every file cargo compiles as a crate root for a member: the library, the
 * default binary, `src/bin/*.rs`, and each `[[bin]]` path the manifest names.
 */
function crateRoots(member, manifest) {
  const roots = ["src/lib.rs", "src/main.rs"].filter((root) =>
    exists(`${member}/${root}`),
  )
  if (exists(`${member}/src/bin`)) {
    for (const file of readdirSync(new URL(`../${member}/src/bin`, import.meta.url))) {
      if (file.endsWith(".rs")) roots.push(`src/bin/${file}`)
    }
  }
  for (const bin of manifest.matchAll(/^\[\[bin\]\][^[]*?^path\s*=\s*"([^"]+)"/gms)) {
    if (!roots.includes(bin[1])) roots.push(bin[1])
  }
  return roots.map((root) => `${member}/${root}`)
}

/** The `members` array of the root `[workspace]` table. */
function workspaceMembers(manifest) {
  const block = manifest.match(/^\[workspace\][^[]*?members\s*=\s*\[([^\]]*)\]/ms)
  if (!block) return null
  return [...block[1].matchAll(/"([^"]+)"/g)].map((match) => match[1])
}

/** Whether a member's manifest takes its lints from the workspace table. */
function inheritsWorkspaceLints(manifest) {
  return /^\[lints\]\s*\n(?:\s*#[^\n]*\n)*\s*workspace\s*=\s*true\s*$/m.test(manifest)
}

test("every workspace crate inherits the root lints table", () => {
  const root = read("Cargo.toml")
  assert.match(root, /^\[workspace\.lints\.clippy\]$/m)
  const members = workspaceMembers(root)
  assert.ok(members && members.length > 0, "root Cargo.toml lists no members")
  const missing = members.filter(
    (member) => !inheritsWorkspaceLints(read(`${member}/Cargo.toml`)),
  )
  assert.deepEqual(
    missing,
    [],
    "add `[lints]\\nworkspace = true` to these Cargo.toml files",
  )
})

// The one clock (CODING_STANDARDS.md): clippy.toml lists the calls that read
// or wait on time, and this attribute is what makes clippy refuse them in a
// crate's production code. A root without it is a crate where any code may read
// the clock directly, so every root carries it and nessa_timer::clock alone
// allows the calls.
test("every crate root bans direct clock calls outside its tests", () => {
  const members = workspaceMembers(read("Cargo.toml"))
  const roots = members.flatMap((member) =>
    crateRoots(member, read(`${member}/Cargo.toml`)),
  )
  assert.ok(roots.length >= members.length, "found fewer crate roots than members")
  const missing = roots.filter((root) => !read(root).includes(ONE_CLOCK))
  assert.deepEqual(missing, [], `add \`${ONE_CLOCK}\` to these crate roots`)
})

/**
 * Process adapters: infrastructure or platform modules that start or hold a
 * subprocess for a port their caller owns. They opt out of
 * `disallowed_types` and only that.
 */
const PROCESS_ADAPTERS = [
  "crates/nessa-app-package/src/infrastructure/server_process.rs",
  "crates/nessa-conversation/src/workspaces/infrastructure/local_box_host.rs",
  "crates/nessa-gateway/src/agents/infrastructure/claude.rs",
  "crates/nessa-gateway/src/agents/infrastructure/codex.rs",
  "crates/nessa-gateway/src/agents/infrastructure/credentials.rs",
  "crates/nessa-sdk/src/infrastructure/claude_acp/sessions/binding.rs",
  "crates/nessa-sdk/src/infrastructure/codex_acp/sessions/binding.rs",
  "crates/nessa-sdk/src/infrastructure/harness_process.rs",
  "crates/nessa-sdk/src/infrastructure/mcp/process.rs",
  "crates/nessa-sdk/src/infrastructure/opencode_acp/sessions/binding.rs",
  "crates/nessa-sdk/src/infrastructure/process.rs",
  "src-tauri/src/gateway/infrastructure/login_shell.rs",
  "src-tauri/src/gateway/infrastructure/macos.rs",
  "src-tauri/src/gateway/infrastructure/macos/control.rs",
  "src-tauri/src/platform/linux/mod.rs",
  "src-tauri/src/platform/macos/mod.rs",
  "src-tauri/src/platform/macos/provider_login.rs",
  "src-tauri/src/vault/infrastructure/process.rs",
]

/**
 * Burn-down: older code that still reads the clock or starts a process
 * without a port. This list only shrinks; take a file off it by giving that
 * code the port.
 */
const BURN_DOWN = {
  "crates/nessa-conversation/src/application/mod.rs": ["disallowed_methods"],
  "crates/nessa-gateway/src/core/self_restart.rs": ["disallowed_types"],
  "src-tauri/src/app_launchers.rs": ["disallowed_types"],
  "src-tauri/src/attachments/content_type/linux.rs": ["disallowed_types"],
}

/**
 * Every module allowed to opt out of the clock and process lints, and which
 * lint it opts out of. A file joins this in review, by being a clock or a
 * process adapter; code that only needs one takes the port instead.
 */
const OPT_OUTS = {
  // The clock itself.
  "crates/nessa-timer/src/clock.rs": ["disallowed_methods"],
  // Test support compiled under the `test-support` feature, so outside `cfg(test)`.
  "crates/nessa-attachments/src/lib.rs": ["disallowed_methods"],
  "crates/nessa-webhooks/src/infrastructure/mod.rs": ["disallowed_methods"],
  ...Object.fromEntries(PROCESS_ADAPTERS.map((file) => [file, ["disallowed_types"]])),
  ...BURN_DOWN,
}

/** Every Rust file under a member's `src`, relative to the repository. */
function sources(member) {
  const root = new URL(`../${member}/src`, import.meta.url)
  if (!existsSync(root)) return []
  return readdirSync(root, { recursive: true })
    .filter((file) => file.endsWith(".rs"))
    .map((file) => `${member}/src/${file.split("\\").join("/")}`)
}

/** The lints a file opts out of: every mention outside the root's own `warn`. */
function optOuts(text) {
  const rest = text.split(ONE_CLOCK).join("")
  return [
    ...new Set(
      [...rest.matchAll(/clippy::(disallowed_(?:methods|types))/g)].map((m) => m[1]),
    ),
  ].sort()
}

test("only the listed modules opt out of the clock and process lints", () => {
  const members = workspaceMembers(read("Cargo.toml"))
  const found = {}
  for (const file of members.flatMap(sources)) {
    const lints = optOuts(read(file))
    if (lints.length > 0) found[file] = lints
  }
  const expected = Object.fromEntries(
    Object.entries(OPT_OUTS).map(([file, lints]) => [file, [...lints].sort()]),
  )
  assert.deepEqual(
    found,
    expected,
    "a module allows clippy::disallowed_methods or disallowed_types that OPT_OUTS does not list (or a listed one no longer does: take it off). Read the time through nessa_timer::clock and start processes through a port; see CODING_STANDARDS.md#what-the-lints-refuse",
  )
})

test("a process adapter is an infrastructure or platform module", () => {
  const misplaced = PROCESS_ADAPTERS.filter(
    (file) => !/\/(infrastructure|platform)\//.test(file),
  )
  assert.deepEqual(
    misplaced,
    [],
    "move these behind a port, or list them under BURN_DOWN",
  )
})

test("the member and opt-in readers see what cargo sees", () => {
  assert.deepEqual(
    workspaceMembers('[workspace]\nresolver = "2"\nmembers = [\n  "a", "b/c"]\n'),
    ["a", "b/c"],
  )
  assert.equal(inheritsWorkspaceLints("[lints]\nworkspace = true\n"), true)
  assert.equal(inheritsWorkspaceLints("[lints]\nworkspace = false\n"), false)
  assert.equal(inheritsWorkspaceLints('[lints.clippy]\ntodo = "warn"\n'), false)
  assert.equal(inheritsWorkspaceLints("# [lints]\n# workspace = true\n"), false)
})
