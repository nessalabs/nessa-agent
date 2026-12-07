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
  // Each `[[bin]]` table runs to the next table header; its `path` may come
  // after an array such as `required-features = [...]`.
  for (const table of manifest.split(/^(?=\[)/m)) {
    if (!table.startsWith("[[bin]]")) continue
    const path = table.match(/^path\s*=\s*"([^"]+)"/m)?.[1]
    if (path && !roots.includes(path)) roots.push(path)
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
  "crates/nessa-aws-setup/src/infrastructure/aws_cli.rs",
  "crates/nessa-changes/src/infrastructure/git.rs",
  "crates/nessa-conversation/src/infrastructure/folder_copies.rs",
  "crates/nessa-conversation/src/workspaces/infrastructure/local_box_host.rs",
  "crates/nessa-gateway/src/agents/infrastructure/vendors/keychain.rs",
  "crates/nessa-gateway/src/agents/infrastructure/vendors/codex.rs",
  "crates/nessa-gateway/src/agents/infrastructure/accounts/sign_out.rs",
  "crates/nessa-gateway/src/agents/infrastructure/credentials.rs",
  "crates/nessa-gateway/src/cell/infrastructure/process.rs",
  "crates/nessa-gateway/src/host_client/infrastructure/browser.rs",
  "crates/nessa-gateway/src/host_install/infrastructure/files.rs",
  "crates/nessa-gateway/src/host_install/infrastructure/systemd.rs",
  "crates/nessa-gateway/src/local_team/infrastructure/process.rs",
  "crates/nessa-gateway/src/terminal/infrastructure/helper_process.rs",
  "crates/nessa-sdk/src/infrastructure/acp/binding.rs",
  "crates/nessa-sdk/src/infrastructure/acp/vendors/claude/sessions/launch.rs",
  "crates/nessa-sdk/src/infrastructure/acp/vendors/codex/sessions/launch.rs",
  "crates/nessa-sdk/src/infrastructure/harness_process.rs",
  "crates/nessa-sdk/src/infrastructure/acp/vendors/antigravity/launch.rs",
  "crates/nessa-sdk/src/infrastructure/acp/vendors/antigravity/usage.rs",
  "crates/nessa-sdk/src/infrastructure/acp/vendors/fixture/mod.rs",
  "crates/nessa-sdk/src/infrastructure/acp/vendors/kiro/sessions/launch.rs",
  "crates/nessa-sdk/src/infrastructure/mcp/process.rs",
  "crates/nessa-sdk/src/infrastructure/acp/vendors/opencode/sessions/launch.rs",
  "crates/nessa-sandbox-runner/src/infrastructure/firewall.rs",
  "crates/nessa-sandbox-runner/src/infrastructure/processes.rs",
  "crates/nessa-sdk/src/infrastructure/process.rs",
  "crates/nessa-sandbox/src/infrastructure/local_process/process.rs",
  "crates/nessa-ssh-forward/src/infrastructure/master.rs",
  "src-tauri/src/gateway/infrastructure/login_shell.rs",
  "src-tauri/src/gateway/infrastructure/macos.rs",
  "src-tauri/src/gateway/infrastructure/macos/control.rs",
  "src-tauri/src/platform/linux/mod.rs",
  "src-tauri/src/platform/macos/mod.rs",
  "src-tauri/src/platform/macos/provider_login.rs",
  "src-tauri/src/ssh_hosts/infrastructure/process.rs",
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
 * Test support compiled under a `test-support` feature, so outside
 * `cfg(test)`. Each allow sits on the `mod` that brings in one fixture file.
 */
const TEST_SUPPORT = {
  "crates/nessa-attachments/src/lib.rs": ["disallowed_methods"],
  "crates/nessa-webhooks/src/infrastructure/mod.rs": ["disallowed_methods"],
}

/**
 * Every module allowed to opt out of the clock and process lints, and which
 * lint it opts out of. A file joins this in review, by being a clock or a
 * process adapter; code that only needs one takes the port instead.
 */
const OPT_OUTS = {
  // The clock itself.
  "crates/nessa-timer/src/clock.rs": ["disallowed_methods"],
  ...TEST_SUPPORT,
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

/**
 * An allow of a whole group turns both lints off too: they are in clippy's
 * `style` group, which `clippy::all` and the `warnings` group contain.
 */
function groupOptOuts(text) {
  return [
    ...text.matchAll(
      /\b(?:allow|expect)\s*\(([^)]*?\b(?:warnings|clippy::all|clippy::style)\b[^)]*)\)/g,
    ),
  ].map((m) => m[0])
}

/**
 * The attributes written on an item that starts at `end`: every `#[...]`
 * before it, across lines, past `//` comments beside or between them.
 */
function attributesBefore(text, end) {
  let cursor = end
  let attributes = ""
  for (;;) {
    while (cursor > 0 && /\s/.test(text[cursor - 1])) cursor -= 1
    const lineStart = text.lastIndexOf("\n", cursor - 1) + 1
    const comment = text.slice(lineStart, cursor).indexOf("//")
    if (comment !== -1) {
      cursor = lineStart + comment
      continue
    }
    if (text[cursor - 1] !== "]") return attributes
    let depth = 0
    let open = cursor - 1
    for (; open >= 0; open -= 1) {
      if (text[open] === "]") depth += 1
      else if (text[open] === "[" && --depth === 0) break
    }
    if (open < 1 || text[open - 1] !== "#") return attributes
    attributes = `${text.slice(open - 1, cursor)}\n${attributes}`
    cursor = open - 1
  }
}

/**
 * The `mod name;` declarations in a file that bring in production code, each
 * as the attributes written on it. A child compiled only for tests is left
 * out: the lints are off there. Only `cfg(test)` and `cfg(all(test, ...))`
 * require a test build; `cfg(any(test, ...))` also builds without one.
 */
function productionChildren(text) {
  const declaration = /^[ \t]*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*;/gm
  return [...text.matchAll(declaration)]
    .map((match) => attributesBefore(text, match.index))
    .filter((attributes) => !/cfg\(\s*(?:test\s*\)|all\(\s*test\b)/.test(attributes))
}

/**
 * Whether an opt-out in this file reaches modules beyond it: an inner
 * `#![allow]` in a file that declares production child modules, or an
 * `#[allow]` written on a production `mod name;` declaration.
 */
function reachesChildModules(text) {
  const lint = /\b(?:allow|expect)\([^\]]*clippy::disallowed_(?:methods|types)/
  // An inner attribute counts whether written plainly or under a
  // `cfg_attr(condition, ...)`: on that condition it covers children too.
  const inner = new RegExp(`^\\s*#!\\[[^\\]]*?${lint.source}`, "m")
  const children = productionChildren(text)
  return (
    (inner.test(text) && children.length > 0) ||
    children.some((attributes) => lint.test(attributes))
  )
}

test("only the listed modules opt out of the clock and process lints", () => {
  const members = workspaceMembers(read("Cargo.toml"))
  const found = {}
  const groups = []
  for (const file of members.flatMap(sources)) {
    const text = read(file)
    const lints = optOuts(text)
    if (lints.length > 0) found[file] = lints
    for (const allow of groupOptOuts(text)) groups.push(`${file}: ${allow}`)
  }
  assert.deepEqual(
    groups,
    [],
    "these allow a whole lint group, which turns the clock and process lints off too",
  )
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

// An opt-out is for the module that is the clock or the adapter. One placed
// on a parent module silently covers every child module too, which is how a
// new spawn in an unrelated child would pass. Burn-down entries may still do
// so until they are taken off the list.
test("no listed opt-out reaches a child module", () => {
  const reaching = Object.keys(OPT_OUTS).filter(
    (file) =>
      !Object.hasOwn(BURN_DOWN, file) &&
      !Object.hasOwn(TEST_SUPPORT, file) &&
      reachesChildModules(read(file)),
  )
  assert.deepEqual(
    reaching,
    [],
    "move the allow onto the items that spawn (or read the clock), not the module that declares children",
  )
})

test("the opt-out readers see what clippy sees", () => {
  assert.equal(
    reachesChildModules("#![allow(clippy::disallowed_types)]\nmod child;\n"),
    true,
  )
  assert.equal(
    reachesChildModules("#![allow(clippy::disallowed_types)]\nmod child {}\n"),
    false,
  )
  assert.equal(
    reachesChildModules(
      "#![cfg_attr(unix, allow(clippy::disallowed_types))]\nmod child;\n",
    ),
    true,
  )
  assert.equal(
    reachesChildModules(
      "#![cfg_attr(\n    not(test),\n    expect(clippy::disallowed_methods)\n)]\npub mod child;\n",
    ),
    true,
  )
  assert.equal(
    reachesChildModules("#[allow(clippy::disallowed_methods)]\nmod service;\n"),
    true,
  )
  assert.equal(
    reachesChildModules(
      "#[allow(clippy::disallowed_methods)] // why\npub(crate) mod service;\n",
    ),
    true,
  )
  assert.equal(
    reachesChildModules(
      "mod child;\n#[allow(clippy::disallowed_types)]\nfn spawn() {}\n",
    ),
    false,
  )
  assert.equal(
    reachesChildModules(
      "#![allow(clippy::disallowed_types)]\n#[cfg(all(test, unix))]\nmod tests;\n",
    ),
    false,
  )
  // `any(test, ...)` also builds outside tests, so its child is production.
  assert.equal(
    reachesChildModules(
      '#[cfg(any(test, target_os = "macos"))]\n#[allow(clippy::disallowed_types)]\nmod child;\n',
    ),
    true,
  )
  // An attribute written across lines is still the attribute.
  assert.equal(
    reachesChildModules("#[allow(\n    clippy::disallowed_types\n)]\nmod child;\n"),
    true,
  )
  assert.equal(
    reachesChildModules(
      '#[allow(\n    clippy::disallowed_types,\n)] // why\n// more\n#[path = "c.rs"]\npub(crate) mod child;\n',
    ),
    true,
  )
  assert.deepEqual(groupOptOuts("#![allow(clippy::all)]"), ["allow(clippy::all)"])
  assert.deepEqual(groupOptOuts('#[expect(clippy::style, reason = "x")]').length, 1)
  assert.deepEqual(groupOptOuts("#[allow(warnings)]").length, 1)
  assert.deepEqual(groupOptOuts("#[allow(clippy::too_many_lines)]"), [])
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
