#!/usr/bin/env node
import { spawn } from "node:child_process"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..")

const STEPS = [
  ["check", ["check", "-p", "nessa-server"]],
  ["build", ["build", "-p", "nessa-server"]],
]

const EDIT = "REBUILD_TIME_EDIT"

export function editedFile(target, exists) {
  const candidates = target.endsWith(".rs")
    ? [target]
    : [`crates/${target}/src/lib.rs`, `crates/${target}/src/main.rs`]
  const file = candidates.find(exists)
  if (file === undefined)
    throw new Error(`no such crate or file here: ${target} (looked for ${candidates})`)
  return file
}

export async function timeRebuild({ read, write, cargo, now }) {
  for (const [, args] of STEPS) await cargo(args)
  const seconds = {}
  let failure
  const edit = `\n#[allow(dead_code)]\nconst ${EDIT}: u64 = ${now()};\n`
  write(read() + edit)
  try {
    for (const [name, args] of STEPS) {
      const start = now()
      await cargo(args)
      seconds[name] = (now() - start) / 1000
    }
  } catch (error) {
    failure = error
  }
  write(read().replace(edit, ""))
  if (read().includes(EDIT)) {
    const left = `the file changed meanwhile; take ${EDIT} out of it by hand`
    throw new Error(failure ? `${failure.message}\n${left}` : left)
  }
  if (failure) throw failure
  return seconds
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  let child
  let stopped = false
  for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"])
    process.on(signal, () => {
      stopped = true
      child?.kill(signal)
    })
  const cargo = (args) =>
    new Promise((resolve, reject) => {
      if (stopped) return reject(new Error("stopped"))
      child = spawn("cargo", args, { cwd: root, stdio: ["ignore", "ignore", "inherit"] })
      child.once("error", reject)
      child.once("exit", (code) =>
        code === 0
          ? resolve()
          : reject(new Error(stopped ? "stopped" : `cargo ${args.join(" ")} failed`)),
      )
    })
  try {
    const targets = process.argv.slice(2)
    if (targets.length === 0)
      throw new Error("usage: just rebuild-time <crate or file>...")
    const files = targets.map((target) =>
      editedFile(target, (path) => existsSync(join(root, path))),
    )
    for (const file of files) {
      const path = join(root, file)
      const { check, build } = await timeRebuild({
        read: () => readFileSync(path, "utf8"),
        write: (text) => writeFileSync(path, text),
        cargo,
        now: Date.now,
      })
      console.log(`${file}: check ${check.toFixed(1)} s, build ${build.toFixed(1)} s`)
    }
  } catch (error) {
    console.error(error.message)
    process.exitCode = 1
  }
}
