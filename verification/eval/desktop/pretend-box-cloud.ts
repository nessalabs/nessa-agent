import { createHash } from "node:crypto"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { delimiter, join } from "node:path"
import { pathToFileURL } from "node:url"
import { zstdCompressSync } from "node:zlib"
import { repoRoot } from "../src/capabilities.ts"
import { gatewayExecutable } from "../src/gateway-env.ts"
import { systemProcesses } from "../src/process.ts"

export type Trouble =
  "slow" | "away" | "lose-next-create" | "slow-stops" | "slow-removals" | "publishes"

export type Refusal = "funds" | "not_signed_in" | "image" | "failed"

export type PretendBoxCloud = {
  readonly environment: Readonly<Record<string, string>>
  trouble(kind: Trouble, on: boolean): void
  refuse(cause: Refusal | undefined): void
  plant(id: string): void
  machines(): readonly string[]
  events(kind?: string): readonly string[]
  close(): void
}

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

const nessaInABox = (config: string, control: string, nessa: string) => `#!/bin/sh
if [ "$1" = server ] && [ -f '${config}' ] && [ ! -f "$NESSA_DATA_DIR/config.json" ]; then
  cp '${config}' "$NESSA_DATA_DIR/config.json"
fi
NESSA_EVAL_CONTROL='${control}' exec '${nessa}' "$@"
`

const digest = (bytes: Uint8Array) => createHash("sha256").update(bytes).digest("hex")

export function pretendBoxCloud(agentsOf?: string): PretendBoxCloud {
  const root = mkdtempSync(join(tmpdir(), "nessa-eval-box-cloud-"))
  const path = (name: string) => join(root, name)
  const at = (name: string) => pathToFileURL(path(name)).href
  const put = (name: string, content: string | Uint8Array, mode = 0o644) =>
    writeFileSync(path(name), content, { mode })

  mkdirSync(path("vms"))
  mkdirSync(path("bin"))
  mkdirSync(path("bundle"))
  mkdirSync(path("control"))
  put("bin/zstd", UNPACK, 0o755)
  put("env", `PATH=${[path("bin"), process.env.PATH].join(delimiter)}\n`)
  const nessa = gatewayExecutable(undefined, process.env, repoRoot, "eval")
  if (agentsOf !== undefined) {
    const { agents } = JSON.parse(readFileSync(join(agentsOf, "config.json"), "utf8"))
    put("config.json", JSON.stringify({ agents }))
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

  return {
    environment: { NESSA_CLOUD_BOX_HOST: root },
    trouble: (kind, on) => (on ? put(kind, "") : rmSync(path(kind), { force: true })),
    refuse: (cause) =>
      cause === undefined
        ? rmSync(path("refuse"), { force: true })
        : put("refuse", cause),
    plant: (id) => {
      mkdirSync(path(`vms/${id}`))
      put(`vms/${id}/labels`, "")
    },
    machines: () => readdirSync(path("vms")).toSorted(),
    events: (kind) =>
      existsSync(path("events.log"))
        ? readFileSync(path("events.log"), "utf8")
            .split("\n")
            .filter(
              (line) => line !== "" && (kind === undefined || line.startsWith(kind)),
            )
        : [],
    close: () => {
      for (const id of readdirSync(path("vms"))) {
        const box = path(`vms/${id}/.nessa-box`)
        if (!existsSync(box)) continue
        for (const name of readdirSync(box))
          if (name.endsWith(".pid")) endGroup(readFileSync(join(box, name), "utf8"))
      }
      rmSync(root, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 })
    },
  }
}

function endGroup(written: string): void {
  const leader = Number(written.trim())
  if (Number.isInteger(leader) && leader > 1)
    systemProcesses().signalGroup(leader, "SIGKILL")
}
