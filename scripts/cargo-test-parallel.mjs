#!/usr/bin/env node
import { spawn } from "node:child_process"
import path from "node:path"
import { pathToFileURL } from "node:url"
import { withFailureAnnotations } from "./cargo-test-parallel/diagnostics.mjs"
import {
  serverCasePlan,
  testRegistry,
  validateFilteredRegistry,
} from "./cargo-test-parallel/server-cases.mjs"

const PARTITIONS = ["all", "server-conversation", "server-other", "remaining"]

const TEST_KINDS = new Set(["lib", "rlib", "cdylib", "staticlib", "bin", "test"])
const SKIPPED_KINDS = new Set(["custom-build", "example", "bench"])

const USAGE =
  "usage: cargo-test-parallel.mjs --concurrency N [--partition all|server-conversation|server-other|remaining] [--run-packages '-p a -p b'] -- <cargo test args>"

export function parseArgs(argv) {
  const separator = argv.indexOf("--")
  if (separator === -1) throw new Error("cargo arguments must follow --")
  const flags = argv.slice(0, separator)
  const cargoArgs = argv.slice(separator + 1)
  if (cargoArgs.length === 0) throw new Error("cargo test package arguments are required")
  const values = new Map()
  for (let index = 0; index < flags.length; index += 2) {
    const flag = flags[index]
    if (
      !["--concurrency", "--partition", "--run-packages"].includes(flag) ||
      values.has(flag) ||
      index + 1 >= flags.length
    )
      throw new Error(USAGE)
    values.set(flag, flags[index + 1])
  }
  if (!values.has("--concurrency") || flags[0] !== "--concurrency") throw new Error(USAGE)
  const concurrency = Number(values.get("--concurrency"))
  if (!Number.isInteger(concurrency) || concurrency < 1)
    throw new Error("concurrency must be a positive integer")
  const partition = values.get("--partition") ?? "all"
  if (!PARTITIONS.includes(partition)) throw new Error("unknown test partition")
  const runPackages = runPackageNames(values.get("--run-packages") ?? "")
  return runPackages.length > 0
    ? { concurrency, cargoArgs, partition, runPackages }
    : { concurrency, cargoArgs, partition }
}

export function runPackageNames(text) {
  const words = text.split(/\s+/).filter((word) => word !== "")
  const names = []
  for (let index = 0; index < words.length; index += 2) {
    if (words[index] !== "-p" || !words[index + 1])
      throw new Error(`--run-packages takes "-p name" pairs, not ${JSON.stringify(text)}`)
    names.push(words[index + 1])
  }
  return names
}

export function testExecutables(stdout) {
  const executables = []
  const seen = new Set()
  for (const line of stdout.split(/\r?\n/)) {
    if (line.trim() === "") continue
    let message
    try {
      message = JSON.parse(line)
    } catch {
      continue
    }
    if (message.reason !== "compiler-artifact") continue
    const profile = message.profile
    const executable = message.executable
    const target = message.target
    if (!profile || profile.test !== true) continue
    if (typeof executable !== "string" || executable.length === 0) continue
    if (!target || !Array.isArray(target.kind)) continue
    if (target.kind.some((kind) => SKIPPED_KINDS.has(kind))) continue
    if (!target.kind.some((kind) => TEST_KINDS.has(kind))) continue
    if (seen.has(executable)) continue
    seen.add(executable)
    const manifest =
      typeof message.manifest_path === "string" ? message.manifest_path : ""
    const crate = path.basename(path.dirname(manifest))
    const name = typeof target.name === "string" ? target.name : path.basename(executable)
    executables.push({
      label: `${crate} ${name}`,
      executable,
      packageId: message.package_id,
      targetName: target.name,
      targetKinds: target.kind,
    })
  }
  return executables
}

export const CASE_LIBRARY = "nessa-gateway"

function libraryExecutables(executables, metadata, name) {
  const pkg = metadata.packages.find((candidate) => candidate.name === name)
  return pkg
    ? executables.filter(
        (item) => item.packageId === pkg.id && item.targetKinds.includes("lib"),
      )
    : []
}

export function partitionExecutables(executables, metadata) {
  const packages = metadata.packages.filter((pkg) => pkg.name === CASE_LIBRARY)
  if (packages.length !== 1) throw new Error(`expected one ${CASE_LIBRARY} package`)
  const server = packages[0]
  const libraries = server.targets.filter((target) => target.kind.includes("lib"))
  if (libraries.length !== 1)
    throw new Error(`expected one ${CASE_LIBRARY} library target`)
  const library = libraries[0]
  const serverLib = executables.filter(
    (item) =>
      item.packageId === server.id &&
      item.targetName === library.name &&
      item.targetKinds.includes("lib"),
  )
  if (serverLib.length !== 1)
    throw new Error(
      `expected one ${CASE_LIBRARY} library test executable, found ${serverLib.length}`,
    )
  const conversation = [
    "nessa-conversation",
    "nessa-conversation-local",
    "nessa-conversation-stores",
  ].flatMap((name) => libraryExecutables(executables, metadata, name))
  const composition = libraryExecutables(executables, metadata, "nessa-server")
  const remaining = executables.filter(
    (item) =>
      item !== serverLib[0] &&
      !conversation.includes(item) &&
      !composition.includes(item),
  )
  return { server: serverLib, conversation, composition, remaining }
}

export function selectPackages(executables, metadata, names) {
  const ids = new Map(metadata.packages.map((pkg) => [pkg.name, pkg.id]))
  for (const name of names)
    if (!ids.has(name)) throw new Error(`no package named ${name} in this workspace`)
  const wanted = new Set(names.map((name) => ids.get(name)))
  const selected = executables.filter((item) => wanted.has(item.packageId))
  if (selected.length === 0)
    throw new Error(`no test binaries belong to ${names.join(", ")}`)
  return selected
}

export function buildDiagnostics(stdout) {
  const rendered = []
  for (const line of stdout.split(/\r?\n/)) {
    if (line.trim() === "") continue
    let message
    try {
      message = JSON.parse(line)
    } catch {
      rendered.push(`${line}\n`)
      continue
    }
    if (
      message.reason === "compiler-message" &&
      typeof message.message?.rendered === "string"
    )
      rendered.push(message.message.rendered)
  }
  return rendered.join("")
}

export function linePrefix(label, write) {
  let pending = ""
  return {
    push(chunk) {
      pending += chunk
      const lines = pending.split("\n")
      pending = lines.pop()
      for (const line of lines) write(`[${label}] ${line}\n`)
    },
    end() {
      if (pending.length > 0) write(`[${label}] ${pending}\n`)
      pending = ""
    },
  }
}

async function runPool(tasks, concurrency, runTask) {
  const failures = []
  let index = 0
  async function worker() {
    for (;;) {
      if (index >= tasks.length) return
      const task = tasks[index]
      index += 1
      try {
        await runTask(task)
      } catch (error) {
        failures.push(error)
      }
    }
  }
  const workers = Math.min(concurrency, tasks.length)
  await Promise.all(Array.from({ length: workers }, () => worker()))
  return failures
}

function secondsSince(start) {
  return ((Date.now() - start) / 1000).toFixed(1)
}

export async function runParallelCargoTests({
  cargoArgs,
  concurrency,
  partition = "all",
  runPackages = [],
  run,
  cwd,
  stdout = process.stdout,
  stderr = process.stderr,
}) {
  if (!Array.isArray(cargoArgs) || cargoArgs.length === 0)
    throw new Error("cargo test package arguments are required")
  if (!Number.isInteger(concurrency) || concurrency < 1)
    throw new Error("concurrency must be a positive integer")

  if (!PARTITIONS.includes(partition)) throw new Error("unknown test partition")

  const buildStarted = Date.now()
  let buildStdout = ""
  const buildCode = await run(
    "cargo",
    ["test", "--no-run", "--message-format=json", ...cargoArgs],
    {
      cwd,
      onStdout: (chunk) => {
        buildStdout += chunk
      },
      onStderr: (chunk) => stderr.write(chunk),
    },
  )
  const diagnostics = buildDiagnostics(buildStdout)
  if (diagnostics.length > 0)
    stderr.write(diagnostics.endsWith("\n") ? diagnostics : `${diagnostics}\n`)
  if (buildCode !== 0) throw new Error(`cargo test --no-run exited with ${buildCode}`)
  const executables = testExecutables(buildStdout)
  if (executables.length === 0)
    throw new Error("cargo test --no-run produced no test binaries")
  stderr.write(
    `test build finished in ${secondsSince(buildStarted)}s and produced ${executables.length} binaries\n`,
  )

  let selected = executables
  let metadata = null
  if (partition !== "all" || runPackages.length > 0) {
    let text = ""
    const metadataCode = await run(
      "cargo",
      ["metadata", "--no-deps", "--format-version=1"],
      {
        cwd,
        onStdout: (chunk) => {
          text += chunk
        },
        onStderr: (chunk) => stderr.write(chunk),
      },
    )
    if (metadataCode !== 0) throw new Error(`cargo metadata exited with ${metadataCode}`)
    metadata = JSON.parse(text)
  }
  if (partition !== "all") {
    const partitions = partitionExecutables(executables, metadata)
    const server = partitions.server[0]
    async function list(args) {
      let output = ""
      const code = await run(server.executable, [...args, "--list"], {
        cwd,
        onStdout: (chunk) => {
          output += chunk
        },
        onStderr: (chunk) => stderr.write(chunk),
      })
      if (code !== 0) throw new Error(`server libtest registry exited with ${code}`)
      return output
    }
    const plan = serverCasePlan(testRegistry(await list([])))
    for (const part of ["server-conversation", "server-other", "remaining"])
      for (const task of plan[part].tasks)
        validateFilteredRegistry(await list(task.args), task.names)
    const serverTasks = plan[partition].tasks.map((task) => ({
      ...server,
      label: `${server.label} ${task.label}`,
      args: task.args,
    }))
    selected =
      partition === "remaining"
        ? [...serverTasks, ...partitions.remaining]
        : partition === "server-conversation"
          ? [...serverTasks, ...partitions.conversation]
          : [...serverTasks, ...partitions.composition]
    stderr.write(
      `partition ${partition}: ${plan[partition].names.length} server cases in ${serverTasks.length} executables, ${selected.length - serverTasks.length} other binaries; doctests ${partition === "remaining" ? "included" : "owned by remaining"}\n`,
    )
  }

  if (runPackages.length > 0) {
    selected = selectPackages(selected, metadata, runPackages)
    stderr.write(
      `running the ${selected.length} binaries of ${runPackages.join(", ")}; doctests keep the full list\n`,
    )
  }

  const executionStarted = Date.now()
  const failures = await runPool(
    selected,
    concurrency,
    async ({ label, executable, args = [] }) => {
      stderr.write(`starting ${label}\n`)
      const started = Date.now()
      const prefixed = linePrefix(label, (line) => stdout.write(line))
      const code = await run(executable, args, {
        cwd,
        onStdout: (chunk) => prefixed.push(chunk),
        onStderr: (chunk) => prefixed.push(chunk),
      })
      prefixed.end()
      stderr.write(`${label} finished in ${secondsSince(started)}s with exit ${code}\n`)
      if (code !== 0) throw new Error(`${label} exited with ${code}`)
    },
  )
  stderr.write(
    `test execution finished in ${secondsSince(executionStarted)}s with concurrency ${concurrency}\n`,
  )

  if (partition === "all" || partition === "remaining") {
    const doctests = linePrefix("doctests", (line) => stdout.write(line))
    try {
      const code = await run("cargo", ["test", "--doc", ...cargoArgs], {
        cwd,
        onStdout: (chunk) => doctests.push(chunk),
        onStderr: (chunk) => doctests.push(chunk),
      })
      if (code !== 0) throw new Error(`cargo test --doc exited with ${code}`)
    } catch (error) {
      failures.push(error)
    }
    doctests.end()
  }

  if (failures.length > 0)
    throw new Error(failures.map((failure) => failure.message).join("\n"))
}

function spawnProcess(command, args, io) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, {
      cwd: io.cwd,
      stdio: ["ignore", "pipe", "pipe"],
      windowsHide: true,
    })
    child.stdout.setEncoding("utf8")
    child.stderr.setEncoding("utf8")
    child.stdout.on("data", (chunk) => io.onStdout?.(chunk))
    child.stderr.on("data", (chunk) => io.onStderr?.(chunk))
    child.on("error", reject)
    child.on("close", (code) => resolve(code ?? 1))
  })
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  try {
    const { concurrency, cargoArgs, partition, runPackages } = parseArgs(
      process.argv.slice(2),
    )
    await runParallelCargoTests({
      cargoArgs,
      concurrency,
      partition,
      runPackages,
      run:
        process.env.GITHUB_ACTIONS === "true"
          ? withFailureAnnotations(spawnProcess, (line) => process.stderr.write(line))
          : spawnProcess,
      cwd: process.cwd(),
    })
  } catch (error) {
    process.stderr.write(`${error.message}\n`)
    process.exitCode = 1
  }
}
