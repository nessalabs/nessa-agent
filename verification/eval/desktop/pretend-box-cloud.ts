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
import { boxesIn, endBox, prepareBoxCloud } from "../outside/boxes.ts"
import { repoRoot } from "../src/capabilities.ts"
import { gatewayExecutable } from "../src/gateway-env.ts"

export type Trouble =
  "slow" | "away" | "lose-next-create" | "slow-stops" | "slow-removals" | "publishes"

export type Refusal = "funds" | "unauthorized" | "image" | "failed"

export type PretendBoxCloud = {
  readonly environment: Readonly<Record<string, string>>
  trouble(kind: Trouble, on: boolean): void
  refuse(cause: Refusal | undefined): void
  plant(id: string): void
  machines(): readonly string[]
  events(kind?: string): readonly string[]
  close(): void
}

export function pretendBoxCloud(agentsOf?: string): PretendBoxCloud {
  const root = mkdtempSync(join(tmpdir(), "nessa-eval-box-cloud-"))
  const path = (name: string) => join(root, name)
  const put = (name: string, content: string) => writeFileSync(path(name), content)
  prepareBoxCloud({
    root,
    nessa: gatewayExecutable(undefined, process.env, repoRoot, "eval"),
    agentsOf,
  })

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
      for (const { id } of boxesIn(root)) endBox(root, id)
      rmSync(root, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 })
    },
  }
}
