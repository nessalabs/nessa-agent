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
import { join } from "node:path"
import { repoRoot } from "../src/capabilities.ts"
import { gatewayExecutable } from "../src/gateway-env.ts"
import { systemProcesses } from "../src/process.ts"
import { endBoxes, prepareBoxCloud } from "../outside/boxes.ts"

export type Trouble =
  "slow" | "away" | "lose-next-create" | "slow-stops" | "slow-removals" | "publishes"

export type Refusal = "funds" | "not_signed_in" | "image" | "failed"

export type PretendBoxCloud = {
  readonly environment: Readonly<Record<string, string>>
  trouble(kind: Trouble, on: boolean): void
  refuse(cause: Refusal | undefined): void
  release(is: "published" | "unpublished" | "broken"): void
  plant(id: string): void
  machines(): readonly string[]
  events(kind?: string): readonly string[]
  gatewayOf(machine: string): { call(method: string, params: object): unknown }
  close(): Promise<void>
}

const variablesOf = (lines: string): Record<string, string> =>
  Object.fromEntries(
    lines
      .split("\n")
      .filter((line) => line.includes("="))
      .map((line) => [
        line.slice(0, line.indexOf("=")),
        line.slice(line.indexOf("=") + 1),
      ]),
  )

export function pretendBoxCloud(
  agentsOf?: string,
  boxes: Readonly<Record<string, string>> = {},
): PretendBoxCloud {
  const root = mkdtempSync(join(tmpdir(), "nessa-eval-box-cloud-"))
  const path = (name: string) => join(root, name)
  const put = (name: string, content: string) => writeFileSync(path(name), content)
  prepareBoxCloud({ root, agentsOf, environment: boxes })
  const published = readFileSync(path("release.json"), "utf8")

  return {
    environment: { NESSA_CLOUD_BOX_HOST: root },
    trouble: (kind, on) => (on ? put(kind, "") : rmSync(path(kind), { force: true })),
    refuse: (cause) =>
      cause === undefined
        ? rmSync(path("refuse"), { force: true })
        : put("refuse", cause),
    release: (is) => {
      if (is === "unpublished") rmSync(path("release.json"), { force: true })
      else if (is === "published") put("release.json", published)
      else
        put(
          "release.json",
          JSON.stringify({ ...JSON.parse(published), bundleSha256: "0".repeat(64) }),
        )
    },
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
    gatewayOf: (machine) => ({
      call(method, params) {
        const home = path(`vms/${machine}`)
        writeFileSync(path("asked.json"), JSON.stringify(params), { mode: 0o600 })
        const ran = systemProcesses().run(
          "sh",
          [
            "-c",
            '"$HOME/.nessa-box/bin/nessa-gateway-bootstrap" call-as-window "$1" <"$2"',
            "sh",
            method,
            path("asked.json"),
          ],
          {
            ...variablesOf(readFileSync(join(home, "box.env"), "utf8")),
            HOME: home,
            PATH: process.env.PATH ?? "",
            NESSA_BOX_PROGRAM: gatewayExecutable(undefined, process.env, repoRoot),
          },
          `eval-box-call-${process.pid}`,
        )
        if (ran.status !== 0)
          throw new Error(`${method} on the box: ${ran.stdout} ${ran.stderr}`)
        return JSON.parse(ran.stdout)
      },
    }),
    close: async () => {
      await endBoxes(root)
      rmSync(root, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 })
    },
  }
}
