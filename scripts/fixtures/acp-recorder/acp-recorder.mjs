#!/usr/bin/env node
import { spawn } from "node:child_process"
import { appendFileSync } from "node:fs"
import { constants as osConstants } from "node:os"
import { StringDecoder } from "node:string_decoder"
import { fileURLToPath } from "node:url"

export function record(direction, line) {
  let frame
  try {
    frame = JSON.parse(line)
  } catch {
    return `${JSON.stringify({ direction, text: line })}\n`
  }
  return `${JSON.stringify({ direction, frame })}\n`
}

export function lines(pending, chunk, each) {
  const parts = (pending + chunk).split("\n")
  const rest = parts.pop()
  for (const part of parts) if (part.trim()) each(part)
  return rest
}

function direction(log, name) {
  const decoder = new StringDecoder("utf8")
  let pending = ""
  const write = (line) => appendFileSync(log, record(name, line))
  return {
    take: (chunk) => {
      pending = lines(pending, decoder.write(chunk), write)
    },
    end: () => {
      const rest = pending + decoder.end()
      pending = ""
      if (rest.trim()) write(rest)
    },
  }
}

const SECRET = /(KEY|_TOKEN$|SECRET|PASSWORD|CREDENTIAL|OAUTH)/i

export function launchRecord(argv, environment) {
  const kept = Object.fromEntries(
    Object.keys(environment)
      .sort()
      .map((name) => [name, SECRET.test(name) ? "<secret>" : environment[name]]),
  )
  return `${JSON.stringify({ direction: "launch", argv, environment: kept })}\n`
}

export function main([target, command, ...args], { launch = false } = {}) {
  const log = launch && target ? `${target}-${Date.now()}-${process.pid}.jsonl` : target
  if (!log || !command) {
    process.stderr.write(
      `usage: ${launch ? "acp-launch-recorder.mjs <marker>" : "acp-recorder.mjs <log.jsonl>"} <command> [args...]\n`,
    )
    process.exit(2)
  }
  const fail = (error) => {
    process.stderr.write(`acp-recorder: ${error?.message ?? error}\n`)
    process.exit(1)
  }
  if (launch) appendFileSync(log, launchRecord([command, ...args], process.env))
  const child = spawn(command, args, { stdio: ["pipe", "pipe", "inherit"] })
  child.on("error", fail)
  const release = () => {
    process.stdin.unpipe(child.stdin)
    process.stdin.destroy()
  }
  child.stdin.on("error", (error) => {
    if (error.code !== "EPIPE" && error.code !== "ERR_STREAM_DESTROYED") fail(error)
    release()
  })
  process.stdout.on("error", fail)
  const toAgent = direction(log, "to-agent")
  const fromAgent = direction(log, "from-agent")
  process.stdin.on("data", (chunk) => toAgent.take(chunk))
  process.stdin.on("end", () => toAgent.end())
  process.stdin.pipe(child.stdin)
  child.stdout.on("data", (chunk) => fromAgent.take(chunk))
  child.stdout.on("end", () => fromAgent.end())
  child.stdout.pipe(process.stdout)
  child.on("exit", (code, signal) => {
    process.exitCode = code ?? 128 + (signal ? (osConstants.signals[signal] ?? 0) : 0)
    release()
  })
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main(process.argv.slice(2))
