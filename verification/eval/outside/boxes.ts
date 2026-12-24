import { createHash } from "node:crypto"
import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs"
import { delimiter, join } from "node:path"
import { pathToFileURL } from "node:url"
import { zstdCompressSync } from "node:zlib"
import { systemProcesses } from "../src/process.ts"
import type { MachineState } from "./machines.ts"
import type { OutsideSettings } from "./settings.ts"

const UNPACK = `#!/usr/bin/env node
const { readFileSync, writeSync } = require("node:fs")
const { zstdDecompressSync } = require("node:zlib")
const bytes = zstdDecompressSync(readFileSync(process.argv.at(-1)))
for (let at = 0; at < bytes.length; ) at += writeSync(1, bytes, at)
`

const TUNNEL = `#!/usr/bin/env node
const { createServer } = require("node:http")
const after = (name) => process.argv[process.argv.indexOf(name) + 1]
const [host, port] = after("--metrics").split(":")
createServer((_, answer) => {
  answer.setHeader("content-type", "application/json")
  answer.end(JSON.stringify({ hostname: after("--url") }))
}).listen(Number(port), host)
`

const LINUX_TOOLS_ON_A_MAC = {
  setsid: `#!/usr/bin/perl
use POSIX;
POSIX::setsid();
exec { $ARGV[0] } @ARGV or die "$ARGV[0]: $!";
`,
  sha256sum: `#!/bin/sh
exec shasum -a 256 "$@"
`,
  mv: `#!/bin/sh
if [ "$1" = -T ]; then
  shift
  exec /bin/mv -h "$@"
fi
exec /bin/mv "$@"
`,
}

const nessaInABox = (config: string, control: string, nessa: string) => `#!/bin/sh
if [ "$1" = server ] && [ -f '${config}' ] && [ ! -f "$NESSA_DATA_DIR/config.json" ]; then
  cp '${config}' "$NESSA_DATA_DIR/config.json"
fi
NESSA_EVAL_CONTROL='${control}' exec '${nessa}' "$@"
`

const digest = (bytes: Uint8Array) => createHash("sha256").update(bytes).digest("hex")

export type BoxCloudPlan = {
  readonly root: string
  readonly nessa: string
  readonly agentsOf?: string
  readonly environment?: Readonly<Record<string, string>>
  readonly platform?: NodeJS.Platform
}

export function prepareBoxCloud({
  root,
  nessa,
  agentsOf,
  environment = {},
  platform = process.platform,
}: BoxCloudPlan): void {
  const path = (name: string) => join(root, name)
  const at = (name: string) => pathToFileURL(path(name)).href
  const put = (name: string, content: string | Uint8Array, mode = 0o644) =>
    writeFileSync(path(name), content, { mode })

  for (const folder of ["vms", "bin", "bundle", "control"])
    mkdirSync(path(folder), { recursive: true, mode: 0o700 })
  put("package.json", JSON.stringify({ type: "commonjs" }))
  put("bin/zstd", UNPACK, 0o755)
  if (platform === "darwin")
    for (const [name, program] of Object.entries(LINUX_TOOLS_ON_A_MAC))
      put(`bin/${name}`, program, 0o755)
  const variables = {
    ...environment,
    PATH: [path("bin"), process.env.PATH].join(delimiter),
  }
  put(
    "env",
    Object.entries(variables)
      .map(([name, value]) => `${name}=${value}\n`)
      .join(""),
    0o600,
  )
  rmSync(path("config.json"), { force: true })
  if (agentsOf !== undefined) {
    const { agents } = JSON.parse(readFileSync(join(agentsOf, "config.json"), "utf8"))
    put("config.json", JSON.stringify({ agents }), 0o600)
  }
  put("bundle/nessa", nessaInABox(path("config.json"), path("control"), nessa), 0o755)
  const packed = systemProcesses().run(
    "tar",
    ["-cf", path("bundle.tar"), "-C", path("bundle"), "nessa"],
    { PATH: process.env.PATH ?? "" },
    `eval-box-cloud-${process.pid}`,
  )
  if (packed.status !== 0) throw new Error(`could not pack the bundle: ${packed.stderr}`)
  const bundle = zstdCompressSync(readFileSync(path("bundle.tar")))
  put("bundle.tar.zst", bundle)
  put("tunnel", TUNNEL)
  put(
    "release.json",
    JSON.stringify({
      version: "0.0.0-eval",
      bundleUrl: at("bundle.tar.zst"),
      bundleSha256: digest(bundle),
      cloudflaredUrl: at("tunnel"),
      cloudflaredSha256: digest(readFileSync(path("tunnel"))),
    }),
  )
}

export type Box = {
  readonly id: string
  readonly state: MachineState | "stopped"
  readonly madeAtMs: number
}

export function boxesIn(root: string): readonly Box[] {
  return readdirSync(join(root, "vms")).map((id) => {
    const has = (name: string) => existsSync(join(root, "vms", id, name))
    return {
      id,
      state: has("stopped")
        ? "stopped"
        : has("stopping") || has("removing")
          ? "stopping"
          : "ready",
      madeAtMs: statSync(join(root, "vms", id)).birthtimeMs,
    }
  })
}

export function endBox(root: string, id: string): void {
  const home = join(root, "vms", id)
  const running = join(home, ".nessa-box")
  if (existsSync(running))
    for (const name of readdirSync(running)) {
      if (!name.endsWith(".pid")) continue
      const leader = Number(readFileSync(join(running, name), "utf8").trim())
      if (Number.isInteger(leader) && leader > 1)
        systemProcesses().signalGroup(leader, "SIGKILL")
      rmSync(join(running, name), { force: true })
    }
  writeFileSync(join(home, "stopped"), "")
}

export function setBoxes(root: string, { machines, boat }: OutsideSettings): void {
  const say = (name: string, value: number | null) =>
    value === null
      ? rmSync(join(root, name), { force: true })
      : writeFileSync(join(root, name), String(value))
  const wait = (ms: number) => (ms > 0 ? ms : null)
  say("most", machines.most)
  say("slow-starts", wait(machines.startSeconds * 1000))
  say("slow-stops", wait(machines.stopSeconds * 1000))
  say("slow-removals", wait(machines.stopSeconds * 1000))
  say("slow", wait(boat.delayMs))
  say("away", boat.away ? 1 : null)
}
