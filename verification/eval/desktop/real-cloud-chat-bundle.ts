#!/usr/bin/env node
import { createHash } from "node:crypto"
import {
  chmodSync,
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"
import { parseArgs } from "node:util"
import { AGENT_MODELS } from "../src/agents.ts"
import { repoRoot } from "../src/capabilities.ts"
import { systemProcesses } from "../src/process.ts"
import { NO_REAL_KEY, scenarioThere } from "./real-cloud-chat-turns.ts"

const USAGE = `Usage: node verification/eval/desktop/real-cloud-chat-bundle.ts --runtime <dir> --out <dir> [--at <dir>]

Packs the prepared Linux runtime with a scripted agent in place of the real
ones, and writes the test-boxes.json that NESSA_TEST_BOXES names.
--runtime  what scripts/desktop/prepare-linux.mjs made
--out      where the two files go
--at       where they will be on the computer that runs it, when not in --out`

const MACHINE_STOPS_AFTER_SECONDS = 3_000
const BUNDLE = "nessa-real-run-linux-x86_64.tar.zst"

const nessaWithScriptedAgent = `#!/bin/sh
here="$(dirname "$(readlink -f "$0")")"
if [ "$1" = server ]; then
  namespace="$NESSA_DATA_DIR"
  [ "$NESSA_STAGE" = prod ] || namespace="$NESSA_DATA_DIR/$NESSA_STAGE"
  if [ ! -f "$namespace/config.json" ]; then
    mkdir -p "$namespace"
    sed "s|@here@|$here|g; s|@home@|$HOME|g" "$here/scripted/config.json" > "$namespace/config.json"
    chmod 600 "$namespace/config.json"
  fi
  export ANTHROPIC_API_KEY=${NO_REAL_KEY}
  for word do
    shift
    if [ "$word" = --runtime ]; then skip=1; elif [ -n "$skip" ]; then skip=; else set -- "$@" "$word"; fi
  done
fi
exec "$here/nessa-itself" "$@"
`

const config = {
  agents: {
    workspace: "@home@",
    selected: "claude",
    mcpServers: [],
    runtimes: {
      claude: {
        command: "@here@/node",
        stagedRuntime: ["@here@/scripted/mock-agents/dist/src/cli/mock-claude.js"],
        args: ["acp", "--scenario", "@here@/scripted/turns.json", "--assume-signed-in"],
        model: AGENT_MODELS.claude,
        toolsEnabled: true,
      },
    },
  },
}

type TunnelBuild = {
  readonly operatingSystem: string
  readonly architecture: string
  readonly packaging: string
  readonly url: string
  readonly programDigest: string
}

function pinnedTunnel(): TunnelBuild {
  const pins = join(repoRoot, "crates/nessa-device-pairing/data/tunnel-releases.json")
  const { builds } = JSON.parse(readFileSync(pins, "utf8")) as {
    readonly builds: readonly TunnelBuild[]
  }
  const tunnel = builds.find(
    (build) =>
      build.operatingSystem === "linux" &&
      build.architecture === "x86_64" &&
      build.packaging === "program",
  )
  if (tunnel === undefined) throw new Error("no Linux tunnel is pinned")
  return tunnel
}

function main() {
  const { values } = parseArgs({
    options: {
      runtime: { type: "string" },
      out: { type: "string" },
      at: { type: "string" },
    },
  })
  if (!values.runtime || !values.out) throw new Error(USAGE)
  const out = resolve(values.out)
  mkdirSync(out, { recursive: true })
  const tree = mkdtempSync(join(tmpdir(), "nessa-real-run-"))
  try {
    cpSync(resolve(values.runtime), tree, { recursive: true, verbatimSymlinks: true })
    if (!existsSync(join(tree, "nessa"))) throw new Error("that runtime has no nessa")
    renameSync(join(tree, "nessa"), join(tree, "nessa-itself"))
    writeFileSync(join(tree, "nessa"), nessaWithScriptedAgent)
    chmodSync(join(tree, "nessa"), 0o755)
    chmodSync(tree, 0o755)
    const scripted = join(tree, "scripted")
    mkdirSync(scripted)
    const mock = fileURLToPath(
      new URL("../..", import.meta.resolve("@nessalabs/mock-agents")),
    )
    cpSync(mock, join(scripted, "mock-agents"), {
      recursive: true,
      dereference: true,
    })
    writeFileSync(join(scripted, "config.json"), JSON.stringify(config))
    writeFileSync(join(scripted, "turns.json"), JSON.stringify(scenarioThere))
    const bundle = join(out, BUNDLE)
    const packed = systemProcesses().run(
      "tar",
      ["--zstd", "-cf", bundle, "-C", tree, "."],
      { PATH: process.env.PATH ?? "" },
      `eval-real-run-${process.pid}`,
    )
    if (packed.status !== 0) throw new Error(packed.stderr)
    const tunnel = pinnedTunnel()
    writeFileSync(
      join(out, "test-boxes.json"),
      JSON.stringify(
        {
          release: {
            version: "0.0.0-real-run",
            bundleUrl: pathToFileURL(join(resolve(values.at ?? out), BUNDLE)).href,
            bundleSha256: createHash("sha256").update(readFileSync(bundle)).digest("hex"),
            cloudflaredUrl: tunnel.url,
            cloudflaredSha256: tunnel.programDigest,
          },
          machineStopsAfterSeconds: MACHINE_STOPS_AFTER_SECONDS,
        },
        null,
        2,
      ),
    )
    process.stdout.write(`${bundle}\n`)
  } finally {
    rmSync(tree, { recursive: true, force: true })
  }
}

main()
