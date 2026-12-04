import { spawnSync } from "node:child_process"
import { readdirSync, readlinkSync } from "node:fs"
import { join } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"

export function readFdTargets(fds) {
  const targets = []
  for (const fd of readdirSync(fds)) {
    try {
      targets.push(readlinkSync(join(fds, fd)))
    } catch (error) {
      if (error?.code !== "ENOENT") throw error
    }
  }
  return targets
}

export function fdTargetsAnswer(fds) {
  try {
    return { targets: readFdTargets(fds) }
  } catch (error) {
    return { error: { code: error?.code ?? "unknown", message: String(error?.message) } }
  }
}

export function fdTargetsAsRoot(fds) {
  const listed = spawnSync(
    "sudo",
    ["-n", process.execPath, fileURLToPath(import.meta.url), fds],
    { encoding: "utf8" },
  )
  try {
    return JSON.parse(listed.stdout)
  } catch {
    return { error: { code: "sudo", message: listed.stderr.trim() } }
  }
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const answer = fdTargetsAnswer(process.argv[2])
  process.stdout.write(JSON.stringify(answer))
  process.exitCode = answer.error ? 1 : 0
}
