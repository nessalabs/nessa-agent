import assert from "node:assert/strict"
import { existsSync, readFileSync, readdirSync } from "node:fs"
import test from "node:test"
import { ADAPTER_METADATA } from "./architecture/vendor-placement.mjs"
import { workspaceMembers } from "./rust-packages.mjs"

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8")
const exists = (path) => existsSync(new URL(`../${path}`, import.meta.url))

const ONE_CLOCK =
  "#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]"

function crateRoots(member, manifest) {
  const roots = ["src/lib.rs", "src/main.rs"].filter((root) =>
    exists(`${member}/${root}`),
  )
  if (exists(`${member}/src/bin`)) {
    for (const file of readdirSync(new URL(`../${member}/src/bin`, import.meta.url))) {
      if (file.endsWith(".rs")) roots.push(`src/bin/${file}`)
    }
  }
  for (const table of manifest.split(/^(?=\[)/m)) {
    if (!table.startsWith("[[bin]]")) continue
    const path = table.match(/^path\s*=\s*"([^"]+)"/m)?.[1]
    if (path && !roots.includes(path)) roots.push(path)
  }
  return roots.map((root) => `${member}/${root}`)
}

function inheritsWorkspaceLints(manifest) {
  return /^\[lints\]\s*\n(?:\s*#[^\n]*\n)*\s*workspace\s*=\s*true\s*$/m.test(manifest)
}

test("every workspace crate inherits the root lints table", () => {
  const root = read("Cargo.toml")
  assert.match(root, /^\[workspace\.lints\.clippy\]$/m)
  const members = workspaceMembers()
  assert.ok(members.length > 0, "root Cargo.toml lists no members")
  const missing = members.filter(
    (member) => !inheritsWorkspaceLints(read(`${member}/Cargo.toml`)),
  )
  assert.deepEqual(
    missing,
    [],
    "add `[lints]\\nworkspace = true` to these Cargo.toml files",
  )
})

test("every crate root bans direct clock calls outside its tests", () => {
  const members = workspaceMembers()
  const roots = members.flatMap((member) =>
    crateRoots(member, read(`${member}/Cargo.toml`)),
  )
  assert.ok(roots.length >= members.length, "found fewer crate roots than members")
  const missing = roots.filter((root) => !read(root).includes(ONE_CLOCK))
  assert.deepEqual(missing, [], `add \`${ONE_CLOCK}\` to these crate roots`)
})

const PROCESS_ADAPTERS = [
  "crates/nessa-app-package/src/infrastructure/server_process.rs",
  "crates/nessa-aws-setup/src/infrastructure/aws_cli.rs",
  "crates/nessa-away/src/infrastructure/worktrees.rs",
  "crates/nessa-changes-git/src/project_folder.rs",
  "crates/nessa-changes-git/src/reader.rs",
  "crates/nessa-changes-git/src/room.rs",
  "crates/nessa-changes-git/src/turns.rs",
  "crates/nessa-compute/src/infrastructure/programs.rs",
  "crates/nessa-databases/src/infrastructure/programs.rs",
  "crates/nessa-found-servers/src/platform/macos.rs",
  "crates/nessa-conversation-stores/src/infrastructure/folder_copies.rs",
  "crates/nessa-gateway-machines/src/workspaces/infrastructure/local_box_host.rs",
  "crates/nessa-gateway-machines/src/agents/infrastructure/vendors/keychain.rs",
  "crates/nessa-gateway-machines/src/agents/infrastructure/credentials.rs",
  "crates/nessa-gateway-machines/src/agents/infrastructure/runtime_probe.rs",
  "crates/nessa-gateway-host/src/cell/infrastructure/process.rs",
  "crates/nessa-gateway-desk/src/host_client/infrastructure/browser.rs",
  "crates/nessa-gateway-host/src/host_install/infrastructure/files.rs",
  "crates/nessa-gateway-host/src/host_install/infrastructure/systemd.rs",
  "crates/nessa-gateway-desk/src/terminal/infrastructure/helper_process.rs",
  "crates/nessa-acp/src/binding.rs",
  "crates/nessa-acp/src/vendors/claude/sessions/launch.rs",
  "crates/nessa-acp/src/vendors/codex/sessions/launch.rs",
  "crates/nessa-acp/src/harness_process.rs",
  "crates/nessa-acp/src/vendors/antigravity/launch.rs",
  "crates/nessa-acp/src/vendors/antigravity/usage.rs",
  "crates/nessa-acp/src/vendors/standard/mod.rs",
  "crates/nessa-acp/src/vendors/kiro/sessions/launch.rs",
  "crates/nessa-mcp-client/src/process.rs",
  "crates/nessa-acp/src/vendors/opencode/sessions/launch.rs",
  "crates/nessa-sandbox-runner/src/infrastructure/firewall.rs",
  "crates/nessa-sandbox-runner/src/infrastructure/processes.rs",
  "crates/nessa-acp/src/process.rs",
  "crates/nessa-sandbox/src/infrastructure/local_process/process.rs",
  "crates/nessa-server/src/infrastructure/sign_out.rs",
  "crates/nessa-ssh-forward/src/infrastructure/master.rs",
  "crates/nessa-login-shell/src/infrastructure/account.rs",
  "crates/nessa-shared-docs/src/infrastructure/app_moving.rs",
  "src-tauri/src/app_link/infrastructure/process.rs",
  "src-tauri/src/gateway/infrastructure/macos.rs",
  "src-tauri/src/gateway/infrastructure/macos/control.rs",
  "src-tauri/src/permission_grant/infrastructure/macos/full_disk.rs",
  "src-tauri/src/permission_grant/infrastructure/macos/records.rs",
  "src-tauri/src/platform/linux/mod.rs",
  "src-tauri/src/platform/macos/mod.rs",
  "src-tauri/src/platform/macos/provider_login.rs",
  "src-tauri/src/platform/other/mod.rs",
  "src-tauri/src/preview_pane/infrastructure/helper_process.rs",
  "src-tauri/src/ssh_hosts/infrastructure/process.rs",
  "src-tauri/src/vault/infrastructure/process.rs",
  "crates/nessa-messages-apple/src/sending.rs",
  "crates/nessa-messages-helper/src/asking.rs",
  "crates/nessa-simulators-apple/src/node_helper.rs",
  "crates/nessa-simulators-apple/src/xcrun.rs",
  "crates/nessa-workflows-keel/src/infrastructure/scripts/process.rs",
]

const BURN_DOWN = {
  "crates/nessa-gateway-host/src/core/self_restart.rs": ["disallowed_types"],
  "src-tauri/src/app_launchers.rs": ["disallowed_types"],
  "src-tauri/src/attachments/content_type/linux.rs": ["disallowed_types"],
}

const OPT_OUTS = {
  "crates/nessa-timer/src/clock.rs": ["disallowed_methods"],
  "crates/nessa-timer/src/clock/sim.rs": ["disallowed_methods"],
  ...Object.fromEntries(PROCESS_ADAPTERS.map((file) => [file, ["disallowed_types"]])),
  ...BURN_DOWN,
}

function sources(member) {
  const root = new URL(`../${member}/src`, import.meta.url)
  if (!existsSync(root)) return []
  return readdirSync(root, { recursive: true })
    .filter((file) => file.endsWith(".rs"))
    .map((file) => `${member}/src/${file.split("\\").join("/")}`)
}

function optOuts(text) {
  const rest = text.split(ONE_CLOCK).join("")
  return [
    ...new Set(
      [...rest.matchAll(/clippy::(disallowed_(?:methods|types))/g)].map((m) => m[1]),
    ),
  ].sort()
}

function groupOptOuts(text) {
  return [
    ...text.matchAll(
      /\b(?:allow|expect)\s*\(([^)]*?\b(?:warnings|clippy::all|clippy::style)\b[^)]*)\)/g,
    ),
  ].map((m) => m[0])
}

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

function productionChildren(text) {
  const declaration = /^[ \t]*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*;/gm
  return [...text.matchAll(declaration)]
    .map((match) => attributesBefore(text, match.index))
    .filter((attributes) => !/cfg\(\s*(?:test\s*\)|all\(\s*test\b)/.test(attributes))
}

function reachesChildModules(text) {
  const lint = /\b(?:allow|expect)\([^\]]*clippy::disallowed_(?:methods|types)/
  const inner = new RegExp(`^\\s*#!\\[[^\\]]*?${lint.source}`, "m")
  const children = productionChildren(text)
  return (
    (inner.test(text) && children.length > 0) ||
    children.some((attributes) => lint.test(attributes))
  )
}

test("only the listed modules opt out of the clock and process lints", () => {
  const members = workspaceMembers()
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

test("a process adapter is an infrastructure or platform module, or in an adapter crate", () => {
  const misplaced = PROCESS_ADAPTERS.filter(
    (file) =>
      !/\/(infrastructure|platform)\//.test(file) &&
      !ADAPTER_METADATA.test(read(`${file.split("/src/")[0]}/Cargo.toml`)),
  )
  assert.deepEqual(
    misplaced,
    [],
    "move these behind a port, or list them under BURN_DOWN",
  )
})

test("no listed opt-out reaches a child module", () => {
  const reaching = Object.keys(OPT_OUTS).filter(
    (file) => !Object.hasOwn(BURN_DOWN, file) && reachesChildModules(read(file)),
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
  assert.equal(
    reachesChildModules(
      '#[cfg(any(test, target_os = "macos"))]\n#[allow(clippy::disallowed_types)]\nmod child;\n',
    ),
    true,
  )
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

test("the opt-in reader sees what cargo sees", () => {
  assert.equal(inheritsWorkspaceLints("[lints]\nworkspace = true\n"), true)
  assert.equal(inheritsWorkspaceLints("[lints]\nworkspace = false\n"), false)
  assert.equal(inheritsWorkspaceLints('[lints.clippy]\ntodo = "warn"\n'), false)
  assert.equal(inheritsWorkspaceLints("# [lints]\n# workspace = true\n"), false)
})
