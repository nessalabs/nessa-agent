import { mkdtempSync, rmSync } from "node:fs"
import type { AddressInfo } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import type { NessaClient } from "@nessa/client/internal"
import { listens } from "../outside/http.ts"
import { LAMBDA_KEY, lambdaCloud } from "../outside/lambda.ts"
import { PretendMachines } from "../outside/machines.ts"
import { realTimer } from "../src/time.ts"

export { LAMBDA_KEY }

const A10 = {
  cloud: "lambda",
  shape: "gpu_1x_a10",
  gpu: "A10 (24 GB PCIe)",
  gpus: 1,
  microsPerHour: 750_000,
} as const

export async function listenAsLambda({ lingers = false } = {}) {
  const folder = mkdtempSync(join(tmpdir(), "nessa-eval-lambda-"))
  const settings = { most: null, startSeconds: 0, stopSeconds: lingers ? 3 : 0 }
  const machines = new PretendMachines(folder, realTimer().wallNow, () => settings)
  machines.make(
    {
      cloud: "lambda",
      shape: A10.shape,
      name: "left",
      region: "us-west-1",
      tags: {
        "nessa-group": "left",
        "nessa-index": "0",
        "nessa-until": "1",
        "nessa-ask": "0123456789abcdef",
      },
      endsAfterMs: null,
    },
    "i0",
  )
  const server = await listens(
    0,
    lambdaCloud(machines, () => ({ checkedOn: "2026-12-23", prices: [A10] })),
  )
  const { port } = server.address() as AddressInfo
  return {
    url: `http://127.0.0.1:${port}/api/v1`,
    running: () =>
      machines.running().filter((machine) => machines.state(machine) !== "stopping")
        .length,
    close: () => {
      server.closeAllConnections()
      server.close()
      machines.endAll()
      rmSync(folder, { recursive: true, force: true })
    },
  }
}

export async function openVault(owner: Pick<NessaClient, "calls">) {
  const vault = await owner.calls.account.getVaultStatus()
  const passphrase = "eval-compute-vault-passphrase"
  if (vault.state === "unconfigured")
    await owner.calls.account.createVault({ passphrase })
  else if (vault.state === "locked") await owner.calls.account.unlockVault({ passphrase })
}
