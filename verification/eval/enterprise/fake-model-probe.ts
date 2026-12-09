import assert from "node:assert/strict"
import { createServer, type Server } from "node:http"
import type { AddressInfo } from "node:net"
import type { PersonClient, World } from "../src/index.ts"

type ProbeServer = {
  readonly url: string
  close(): Promise<void>
}

async function startModelProbe(): Promise<ProbeServer> {
  const server: Server = createServer((req, res) => {
    if (req.url === "/v1/models") {
      res.writeHead(200, { "content-type": "application/json" })
      res.end(JSON.stringify({ data: [] }))
      return
    }
    res.writeHead(404)
    res.end()
  })
  await new Promise<void>((resolve, reject) => {
    const onError = (error: Error) => reject(error)
    server.once("error", onError)
    server.listen(0, "127.0.0.1", () => {
      server.off("error", onError)
      resolve()
    })
  })
  const address = server.address() as AddressInfo
  return {
    url: `http://127.0.0.1:${address.port}`,
    close: () =>
      new Promise<void>((resolve, reject) => {
        server.closeAllConnections()
        server.close((error) => (error ? reject(error) : resolve()))
      }),
  }
}

export async function withOpenAiProbe<T>(
  world: World,
  use: () => Promise<T>,
): Promise<T> {
  const probe = await startModelProbe()
  try {
    await world.server.restart({
      env: { NESSA_EGRESS_OPENAI_URL: `${probe.url}/v1` },
    })
    return await use()
  } finally {
    await probe.close()
  }
}

export async function setOrgOpenAiKey(
  admin: PersonClient,
  rootId: string,
  requestId: string,
): Promise<void> {
  const account = await admin.modelAccounts.get(rootId)
  if (account.keys.includes("openai")) return
  await admin.modelAccounts.setKey(
    requestId,
    account.revision,
    rootId,
    "openai",
    "sk-eval-team-payer",
  )
  const after = await admin.modelAccounts.get(rootId)
  assert.ok(after.keys.includes("openai"), "the organization holds an openai payer key")
}
