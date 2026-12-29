import type { IncomingMessage, ServerResponse } from "node:http"
import { PretendCopiesService } from "./pretend-copies-service.ts"
import { PretendKeyService } from "./pretend-key-service.ts"
import { startStandInCloud } from "./stand-in-cloud.ts"

const ACCOUNT = "user_eval_account_key"

export async function pretendAccountCloud(directory: string) {
  const keys = new PretendKeyService(ACCOUNT)
  const copies = new PretendCopiesService(ACCOUNT)
  const deviceOf = (origin: string, req: IncomingMessage) =>
    cloud.devices.signedInWith(origin, req)?.device.device
  const cloud = await startStandInCloud({
    person: { account: ACCOUNT, name: "eval-keys", email: "eval-keys@example.com" },
    routes: (asked, req, res) =>
      keys.answers(req, res, deviceOf(asked.origin, req)) ||
      copies.answers(req, res) ||
      listsNoPages(req, res),
  })
  return {
    config: cloud.writeConfig(directory),
    bodies: keys.bodies,
    keys,
    copies,
    devices: cloud.devices,
    token: () => cloud.devices.newestToken,
    close: cloud.close,
  }
}

function listsNoPages(req: IncomingMessage, res: ServerResponse): boolean {
  const { pathname } = new URL(req.url ?? "/", "http://127.0.0.1")
  if (req.method !== "GET" || pathname !== "/_api/v1/pages") return false
  res.writeHead(200, { "content-type": "application/json" }).end('{"items":[]}')
  return true
}
