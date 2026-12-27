#!/usr/bin/env node
import { readFileSync } from "node:fs"
import { dirname, resolve } from "node:path"
import { fileURLToPath } from "node:url"

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..")
const table = JSON.parse(
  readFileSync(resolve(root, "protocol/defaults/gateway-ports.json"), "utf8"),
)

export function gatewayPort(stage) {
  const port = Object.hasOwn(table.stages, stage) ? table.stages[stage] : undefined
  if (typeof port !== "number") throw new Error(`No gateway port for stage ${stage}`)
  return port
}

export function selectedStage(env = process.env) {
  const named = (env.NESSA_STAGE ?? "").trim()
  if (named === "") return "dev"
  if (!Object.hasOwn(table.stages, named))
    throw new Error(
      `NESSA_STAGE=${named} is not a stage. ` +
        `The server accepts exactly: ${Object.keys(table.stages).join(", ")}.`,
    )
  return named
}

export function selectedPort(env = process.env) {
  const override = (env.NESSA_PORT ?? "").trim()
  if (override !== "") {
    const port = Number(override)
    if (!Number.isInteger(port) || port <= 0 || port > 65535)
      throw new Error(`NESSA_PORT is not a port: ${override}`)
    return port
  }
  return gatewayPort(selectedStage(env))
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const named = process.argv[2]
  process.stdout.write(`${named ? gatewayPort(named) : selectedPort()}\n`)
}
