import { spawn } from "node:child_process"
import { appendFileSync, existsSync, unlinkSync } from "node:fs"
import { join } from "node:path"
import { createInterface } from "node:readline"

const [directory, separator, command, ...args] = process.argv.slice(2)
if (directory === undefined || separator !== "--" || command === undefined) {
  process.stderr.write("usage: mcp-tap.mjs <directory> -- <command> [args...]\n")
  process.exit(2)
}

const EXPIRE = join(directory, "expire-next")
const CALLS = join(directory, "calls.jsonl")
const EXPIRED_CURSOR = "expired-by-tap"

function tapped(line) {
  let message
  try {
    message = JSON.parse(line)
  } catch {
    return line
  }
  if (message?.method !== "tools/call") return line
  const tool = message.params?.name
  const input = message.params?.arguments ?? {}
  let expired = false
  if (
    tool === "provider_changed" &&
    typeof input.cursor === "string" &&
    existsSync(EXPIRE)
  ) {
    unlinkSync(EXPIRE)
    input.cursor = EXPIRED_CURSOR
    expired = true
  }
  appendFileSync(
    CALLS,
    `${JSON.stringify({ tool, scope: input.scope ?? null, handle: input.handle ?? null, expired })}\n`,
  )
  return expired ? JSON.stringify(message) : line
}

const child = spawn(command, args, { stdio: ["pipe", "inherit", "inherit"] })
const lines = createInterface({ input: process.stdin, crlfDelay: Infinity })
lines.on("line", (line) => child.stdin.write(`${tapped(line)}\n`))
lines.on("close", () => child.stdin.end())
child.on("exit", (code, signal) => process.exit(signal === null ? (code ?? 1) : 1))
process.on("SIGTERM", () => child.kill("SIGTERM"))
