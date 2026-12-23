#!/usr/bin/env node
import { spawnSync } from "node:child_process"
import {
  appendFileSync,
  copyFileSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"

const root = join(dirname(fileURLToPath(import.meta.url)), "..")
const EXAMPLE = "crates/nessa-sdk/examples/outside"
const PUBLIC = "nessa-sdk"
const SCRIPTED = "scripts/fixtures/scripted-agent"
const OUR_REPOSITORIES = "github.com/nessalabs/"

const isOurs = (source) => !source || source.includes(OUR_REPOSITORIES)

export function outsiderFailures({ packages, resolve }) {
  const byId = new Map(packages.map((pkg) => [pkg.id, pkg]))
  const nodes = new Map(resolve.nodes.map((node) => [node.id, node]))
  const named = [
    ...byId.get(resolve.root).dependencies,
    ...nodes.get(resolve.root).deps.map((dep) => byId.get(dep.pkg)),
  ]
  const ours = new Set(named.filter((dep) => isOurs(dep.source)).map((dep) => dep.name))
  const failures = [...ours]
    .filter((name) => name !== PUBLIC)
    .map(
      (name) =>
        `${EXAMPLE}/Cargo.toml: it names ${name}. Somebody outside has ${PUBLIC} only, so what is missing belongs in ${PUBLIC}'s public names`,
    )
  if (!ours.has(PUBLIC))
    failures.push(
      `${EXAMPLE}/Cargo.toml: it does not name ${PUBLIC}, so it shows nothing`,
    )
  const sdk = resolve.nodes.filter((node) => byId.get(node.id).name === PUBLIC)
  if (
    sdk.some(
      ({ id, features }) =>
        byId.get(id).features?.default && !features.includes("default"),
    )
  )
    failures.push(
      `${EXAMPLE}/Cargo.toml: it turns off the default features of ${PUBLIC}. The example shows what a plain dependency gives`,
    )
  const features = sdk.flatMap((node) => {
    const usual = byId.get(node.id).features?.default ?? []
    return node.features.filter((name) => name !== "default" && !usual.includes(name))
  })
  if (features.length > 0)
    failures.push(
      `${EXAMPLE}/Cargo.toml: it turns on ${features.join(", ")} of ${PUBLIC}. The example shows what a plain dependency gives`,
    )
  return failures
}

export function versionFailures({ packages, resolve }, lock) {
  const locked = new Set(
    [...lock.matchAll(/^name = "(.+)"\r?\nversion = "(.+)"/gm)].map(
      ([, name, version]) => `${name} ${version}`,
    ),
  )
  return packages
    .filter(({ id }) => id !== resolve.root)
    .map(({ name, version }) => `${name} ${version}`)
    .filter((crate) => !locked.has(crate))
    .map(
      (crate) =>
        `${EXAMPLE}: ${crate} is not in the workspace's Cargo.lock, so its version could change from run to run. Use a crate and version the workspace has`,
    )
}

export function cratesBuilt(metadata) {
  const packages = new Map(metadata.packages.map((pkg) => [pkg.id, pkg]))
  const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]))
  const reached = new Set([metadata.resolve.root])
  for (const id of reached)
    for (const { pkg, dep_kinds: kinds } of nodes.get(id).deps)
      if (kinds.some(({ kind }) => kind !== "dev")) reached.add(pkg)
  reached.delete(metadata.resolve.root)
  const built = [...reached].map((id) => packages.get(id))
  const ours = built.filter((pkg) => isOurs(pkg.source)).map((pkg) => pkg.name)
  return { ours: ours.sort(), others: built.length - ours.length }
}

const SAID = ["Hello there.", "[allowed: Write hello.txt]", "Allowed.", "released: true"]

export function conversationFailures(said) {
  const missing = SAID.filter((words) => !said.includes(words))
  return missing.map((words) => `${EXAMPLE}: the conversation has no ${words}`)
}

function scriptedClaude(folder) {
  const program = join(folder, "claude-agent-acp")
  const [node, agent, scenario] = [
    process.execPath,
    join(root, SCRIPTED, "scripted-agent.mjs"),
    join(root, SCRIPTED, "outside-example.json"),
  ].map((path) => `'${path.replaceAll("'", `'\\''`)}'`)
  writeFileSync(
    program,
    `#!/bin/sh\nexec ${node} ${agent} claude --scenario ${scenario}\n`,
    { mode: 0o755 },
  )
  return program
}

export function outsideReport({ ours, others }, seconds) {
  return [
    `An outside project that uses ${PUBLIC} builds ${ours.length + others} crates in ${seconds.toFixed(0)} s, from nothing.`,
    `Ours: ${ours.length} (${ours.join(", ")}). From others: ${others}.`,
  ].join("\n")
}

function run(command, args, options = {}) {
  const result = spawnSync(command, args, {
    cwd: join(root, EXAMPLE),
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    stdio: ["ignore", "pipe", "inherit"],
    ...options,
  })
  if (result.error) throw result.error
  if (result.status !== 0)
    throw new Error(`${command} ${args.join(" ")} failed in ${EXAMPLE}`)
  return result.stdout
}

function main() {
  const scratch = mkdtempSync(join(tmpdir(), "outside-example-"))
  try {
    copyFileSync(join(root, "Cargo.lock"), join(root, EXAMPLE, "Cargo.lock"))
    const host = /^host: (.+)$/m.exec(run("rustc", ["-vV"]))[1]
    const metadata = JSON.parse(
      run("cargo", ["metadata", "--format-version", "1", "--filter-platform", host]),
    )
    const lock = readFileSync(join(root, "Cargo.lock"), "utf8")
    const failures = [...outsiderFailures(metadata), ...versionFailures(metadata, lock)]
    if (failures.length > 0) throw new Error(failures.join("\n"))
    run("cargo", ["fmt", "--check"], { stdio: "inherit" })
    run("cargo", ["fetch", "--target", host])
    const target = join(scratch, "target")
    const start = performance.now()
    run("cargo", ["rustc", "--target-dir", target, "--", "-D", "warnings"])
    const seconds = (performance.now() - start) / 1000
    const program = join(
      target,
      "debug",
      `outside-example${process.platform === "win32" ? ".exe" : ""}`,
    )
    const records = join(scratch, "records")
    const agent = scriptedClaude(scratch)
    for (const start of ["first", "second"]) {
      const said = run(program, [agent, records])
      console.log(`${start} start:\n${said}`)
      const missing = conversationFailures(said)
      if (missing.length > 0) throw new Error(missing.join("\n"))
    }
    const report = outsideReport(cratesBuilt(metadata), seconds)
    console.log(report)
    if (process.env.GITHUB_STEP_SUMMARY)
      appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${report}\n`)
  } finally {
    rmSync(scratch, { recursive: true, force: true })
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    main()
  } catch (error) {
    console.error(error.message)
    process.exitCode = 1
  }
}
