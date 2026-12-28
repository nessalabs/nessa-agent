import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { fileURLToPath } from "node:url"
import test from "node:test"
import {
  PACKAGE_DENYLISTS,
  PORTABLE_RUST_PACKAGES,
  builtPackages,
  rustDependencyGraphViolations,
} from "./rust-dependency-graphs.mjs"

function metadata(edges) {
  const packages = [
    { id: "portable 0.1.0", name: "portable", version: "0.1.0" },
    { id: "bridge 0.1.0", name: "bridge", version: "0.1.0" },
    { id: "host 0.1.0", name: "host", version: "0.1.0" },
    { id: "tauri 2.0.0", name: "tauri", version: "2.0.0" },
  ]
  return {
    packages,
    workspace_members: ["portable 0.1.0", "bridge 0.1.0", "host 0.1.0"],
    resolve: {
      nodes: packages.map((pkg) => ({
        id: pkg.id,
        deps: (edges[pkg.name] ?? []).map(([name, dependency]) => ({
          name,
          pkg: packages.find((candidate) => candidate.name === dependency).id,
          dep_kinds: [{ kind: null, target: null }],
        })),
      })),
    },
  }
}

test("an unrelated desktop workspace member does not taint a selected package", () => {
  const graph = metadata({ host: [["tauri", "tauri"]] })
  assert.deepEqual(rustDependencyGraphViolations(graph, ["portable"]), [])
})

test("a direct desktop framework dependency is rejected", () => {
  const graph = metadata({ portable: [["tauri", "tauri"]] })
  assert.match(
    rustDependencyGraphViolations(graph, ["portable"])[0],
    /portable@0\.1\.0 --tauri--> tauri@2\.0\.0/,
  )
})

test("Tauri support and webview framework packages are rejected", () => {
  for (const packageName of ["tauri-plugin-dialog", "tao", "wry"]) {
    const graph = metadata({ portable: [["framework", "tauri"]] })
    graph.packages.find((pkg) => pkg.name === "tauri").name = packageName
    assert.match(
      rustDependencyGraphViolations(graph, ["portable"])[0],
      new RegExp(`desktop framework package "${packageName}"`),
    )
  }
})

test("a renamed transitive target dependency is resolved by package ID", () => {
  const graph = metadata({
    portable: [["bridge", "bridge"]],
    bridge: [["desktop_shell", "tauri"]],
  })
  graph.resolve.nodes.find(
    (node) => node.id === "bridge 0.1.0",
  ).deps[0].dep_kinds[0].target = 'cfg(target_os = "macos")'

  const violations = rustDependencyGraphViolations(graph, ["portable"])
  assert.equal(violations.length, 1)
  assert.match(
    violations[0],
    /portable@0\.1\.0 --bridge--> bridge@0\.1\.0 --desktop_shell \(renamed\)--> tauri@2\.0\.0/,
  )
})

test("a missing selected package makes the gate fail explicitly", () => {
  assert.deepEqual(rustDependencyGraphViolations(metadata({}), ["missing"]), [
    'expected exactly one workspace package named "missing", found 0',
  ])
})

test("the default portable selection rejects a renamed transitive desktop dependency from the native device client", () => {
  const graph = metadata({
    portable: [["bridge", "bridge"]],
    bridge: [["desktop_shell", "tauri"]],
  })
  graph.packages.find((pkg) => pkg.name === "portable").name = "nessa-device-client"
  for (const name of PORTABLE_RUST_PACKAGES) {
    if (name === "nessa-device-client") continue
    const id = `${name} 0.1.0`
    graph.packages.push({ id, name, version: "0.1.0" })
    graph.workspace_members.push(id)
    graph.resolve.nodes.push({ id, deps: [] })
  }

  assert.deepEqual(rustDependencyGraphViolations(graph), [
    '"nessa-device-client" reaches desktop framework package "tauri" through nessa-device-client@0.1.0 --bridge--> bridge@0.1.0 --desktop_shell (renamed)--> tauri@2.0.0',
  ])
  graph.resolve.nodes.find((node) => node.id === "bridge 0.1.0").deps = []
  assert.deepEqual(rustDependencyGraphViolations(graph), [])
})

test("a package on the selected crate's denylist is rejected, transitively", () => {
  const graph = metadata({
    portable: [["bridge", "bridge"]],
    bridge: [["host", "host"]],
  })
  assert.deepEqual(rustDependencyGraphViolations(graph, ["portable"], {}), [])
  assert.match(
    rustDependencyGraphViolations(graph, ["portable"], { portable: ["host"] })[0],
    /"portable" reaches denied package "host" through portable@0\.1\.0 --bridge--> bridge@0\.1\.0 --host--> host@0\.1\.0/,
  )
  assert.deepEqual(
    rustDependencyGraphViolations(graph, ["bridge"], { portable: ["host"] }),
    [],
  )
})

test("a package only another member's features turn on is not this crate's, and one it builds is", () => {
  const graph = metadata({
    portable: [["bridge", "bridge"]],
    bridge: [["host", "host"]],
  })
  const violations = (tree) =>
    rustDependencyGraphViolations(graph, ["portable"], { portable: ["host"] }, () =>
      builtPackages(tree),
    )
  const without = "portable v0.1.0 (/work/portable)\nbridge v0.1.0 (/work/bridge)\n"
  assert.deepEqual(violations(without), [])
  assert.match(
    violations(`${without}host v0.1.0 (/work/host)\n`)[0],
    /denied package "host"/,
  )
})

test("the device client stays portable and cannot reach the gateway, including renamed transitive edges", () => {
  assert.ok(PORTABLE_RUST_PACKAGES.includes("nessa-client-core"))
  const graph = metadata({
    portable: [["bridge", "bridge"]],
    bridge: [["gateway", "host"]],
  })
  graph.packages.find((pkg) => pkg.name === "portable").name = "nessa-client-core"
  graph.packages.find((pkg) => pkg.name === "host").name = "nessa-server"
  assert.deepEqual(rustDependencyGraphViolations(graph, ["nessa-client-core"], {}), [])
  assert.match(
    rustDependencyGraphViolations(graph, ["nessa-client-core"], PACKAGE_DENYLISTS)[0],
    /reaches denied package "nessa-server"/,
  )
})

test("[DATA-001|test|client-builds-no-postgres] the client stores its tables without building Postgres", () => {
  const tree = (name) =>
    execFileSync(
      "cargo",
      ["tree", "--locked", "-p", name, "-e", "normal", "--prefix", "none", "-f", "{p}"],
      {
        cwd: fileURLToPath(new URL("../..", import.meta.url)),
        encoding: "utf8",
        maxBuffer: 1 << 26,
      },
    )
  const postgres = /^(?:nessa-postgres|tokio-postgres) /m
  assert.match(tree("nessa-client-core"), /^nessa-data /m)
  assert.doesNotMatch(tree("nessa-client-core"), postgres)
  assert.match(tree("nessa-server"), postgres)
})
