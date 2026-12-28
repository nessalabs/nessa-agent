import { createServer, type IncomingMessage, type ServerResponse } from "node:http"
import type { AddressInfo } from "node:net"
import type { Duplex } from "node:stream"
import type { Account } from "../../../crates/nessa-cloud-contract/generated/types.ts"
import { realTimer } from "../src/time.ts"
import { writeCloudConfig } from "./nessa-cloud-config.ts"
import { SignedInDevices } from "./signed-in-devices.ts"

export const cloudUser = "user_eval_cloud_1"

export type CloudAnswer = { readonly status: number; readonly body: unknown }

type Person = Pick<Account, "name" | "email" | "username"> & { readonly account: string }

const OCTO: Person = {
  account: cloudUser,
  name: "eval-octo",
  email: "eval-octo@example.com",
  username: "eval-octo",
}

export async function startStandInCloud({
  person = OCTO,
  usage,
  routes,
  sockets,
  wallNow = () => realTimer().wallNow!(),
}: {
  person?: Person
  usage?: () => CloudAnswer | undefined
  routes?: (asked: URL, req: IncomingMessage, res: ServerResponse) => boolean
  sockets?: (asked: URL, req: IncomingMessage, socket: Duplex, head: Buffer) => void
  wallNow?: () => number
} = {}) {
  const devices = new SignedInDevices(person, wallNow, usage)
  let url = ""

  const answer = (req: IncomingMessage, res: ServerResponse) => {
    const asked = new URL(req.url ?? "/", url)
    if (devices.answers(asked, req, res) || routes?.(asked, req, res)) return
    res.writeHead(404).end()
  }

  const server = createServer(answer)
  if (sockets)
    server.on("upgrade", (req, socket, head) => {
      const asked = new URL(req.url ?? "/", url)
      if (devices.signedInWith(asked.origin, req) === undefined)
        return void socket.end("HTTP/1.1 401 Unauthorized\r\n\r\n")
      sockets(asked, req, socket, head)
    })
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve))
  url = `http://localhost:${(server.address() as AddressInfo).port}`
  return {
    devices,
    writeConfig: (directory: string) => writeCloudConfig(directory, url),
    close: () =>
      new Promise<void>((resolve) => {
        server.close(() => resolve())
        server.closeAllConnections()
      }),
  }
}
