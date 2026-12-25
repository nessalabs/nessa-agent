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
import { talkToServer } from "./outside-server.mjs"

const root = join(dirname(fileURLToPath(import.meta.url)), "..")
const EXAMPLE = "crates/nessa-sdk/examples/outside"
const SERVER = "crates/nessa-sdk/examples/outside-server"
const PUBLIC = "nessa-sdk"
const SCRIPTED = "scripts/fixtures/scripted-agent"
const OUR_REPOSITORIES = "github.com/nessalabs/"

const isOurs = (source) => !source || source.includes(OUR_REPOSITORIES)

export function outsiderFailures({ packages, resolve }, example = EXAMPLE) {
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
        `${example}/Cargo.toml: it names ${name}. Somebody outside has ${PUBLIC} only, so what is missing belongs in ${PUBLIC}'s public names`,
    )
  if (!ours.has(PUBLIC))
    failures.push(
      `${example}/Cargo.toml: it does not name ${PUBLIC}, so it shows nothing`,
    )
  const sdk = resolve.nodes.filter((node) => byId.get(node.id).name === PUBLIC)
  if (
    sdk.some(
      ({ id, features }) =>
        byId.get(id).features?.default && !features.includes("default"),
    )
  )
    failures.push(
      `${example}/Cargo.toml: it turns off the default features of ${PUBLIC}. The example shows what a plain dependency gives`,
    )
  const features = sdk.flatMap((node) => {
    const usual = byId.get(node.id).features?.default ?? []
    return node.features.filter((name) => name !== "default" && !usual.includes(name))
  })
  if (features.length > 0)
    failures.push(
      `${example}/Cargo.toml: it turns on ${features.join(", ")} of ${PUBLIC}. The example shows what a plain dependency gives`,
    )
  return failures
}

export function versionFailures({ packages, resolve }, lock, example = EXAMPLE) {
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
        `${example}: ${crate} is not in the workspace's Cargo.lock, so its version could change from run to run. Use a crate and version the workspace has`,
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

const SAID = [
  "Hello there.",
  "claude-sonnet-5 holds ",
  "[allowed: Write hello.txt]",
  "Allowed.",
  "released: true",
  "waits for an answer: 1",
  "left alone: Denied.",
  "open again, nothing left: true",
  "closed when it was done: true",
  "read late, some of it gone: true, and it ends with 400.",
  "cut, and owed: true",
  "goes on under its id: true",
  "the old review: Err(NotWaiting)",
  "it ended: Completed",
  "owed now: 0, and its stop: Err(Ended)",
]

export function conversationFailures(said) {
  const missing = SAID.filter((words) => !said.includes(words))
  return missing.map((words) => `${EXAMPLE}: the conversation has no ${words}`)
}

const COUNTING = {
  when: "Count",
  steps: [
    { do: "text", chunks: Array.from({ length: 400 }, (_, index) => `${index + 1}.`) },
    { do: "end" },
  ],
}

function scriptedClaude(folder, name, more = []) {
  const program = join(folder, name)
  const written = JSON.parse(readFileSync(join(root, SCRIPTED, `${name}.json`), "utf8"))
  const turns = join(folder, `${name}.json`)
  writeFileSync(turns, JSON.stringify({ ...written, turns: [...written.turns, ...more] }))
  const [node, agent, scenario] = [
    process.execPath,
    join(root, SCRIPTED, "scripted-agent.mjs"),
    turns,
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

function run(example, command, args, options = {}) {
  const result = spawnSync(command, args, {
    cwd: join(root, example),
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    stdio: ["ignore", "pipe", "inherit"],
    ...options,
  })
  if (result.error) throw result.error
  if (result.status !== 0)
    throw new Error(`${command} ${args.join(" ")} failed in ${example}`)
  return result.stdout
}

function build(example, name, target) {
  const lock = join(root, "Cargo.lock")
  copyFileSync(lock, join(root, example, "Cargo.lock"))
  const host = /^host: (.+)$/m.exec(run(example, "rustc", ["-vV"]))[1]
  const metadata = JSON.parse(
    run(example, "cargo", [
      "metadata",
      "--format-version",
      "1",
      "--filter-platform",
      host,
    ]),
  )
  const failures = [
    ...outsiderFailures(metadata, example),
    ...versionFailures(metadata, readFileSync(lock, "utf8"), example),
  ]
  if (failures.length > 0) throw new Error(failures.join("\n"))
  run(example, "cargo", ["fmt", "--check"], { stdio: "inherit" })
  run(example, "cargo", ["fetch", "--target", host])
  const start = performance.now()
  run(example, "cargo", ["rustc", "--target-dir", target, "--", "-D", "warnings"])
  return {
    metadata,
    seconds: (performance.now() - start) / 1000,
    program: join(target, "debug", process.platform === "win32" ? `${name}.exe` : name),
  }
}

function converse(program, scratch) {
  const records = join(scratch, "records")
  const agent = scriptedClaude(scratch, "outside-example", [COUNTING])
  for (const start of ["first", "second"]) {
    const said = run(EXAMPLE, program, [agent, records])
    console.log(`${start} start:\n${said}`)
    const missing = conversationFailures(said)
    if (missing.length > 0) throw new Error(missing.join("\n"))
  }
}

async function main() {
  const scratch = mkdtempSync(join(tmpdir(), "outside-example-"))
  try {
    const target = join(scratch, "target")
    const example = build(EXAMPLE, "outside-example", target)
    converse(example.program, scratch)
    const server = build(SERVER, "outside-server", target)
    run(SERVER, "cargo", ["test", "--target-dir", target], { stdio: "inherit" })
    await talkToServer({
      program: server.program,
      agent: scriptedClaude(scratch, "outside-server"),
      records: join(scratch, "server-records"),
    })
    console.log("The server kept its sessions over a restart.\n")
    const report = outsideReport(cratesBuilt(example.metadata), example.seconds)
    console.log(report)
    if (process.env.GITHUB_STEP_SUMMARY)
      appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${report}\n`)
  } finally {
    rmSync(scratch, { recursive: true, force: true })
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    await main()
  } catch (error) {
    console.error(error.stack)
    process.exitCode = 1
  }
}
