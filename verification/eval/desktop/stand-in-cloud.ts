import { createHash, generateKeyPairSync, sign, type KeyObject } from "node:crypto"
import { createServer, type IncomingMessage, type ServerResponse } from "node:http"
import type { AddressInfo } from "node:net"
import type { Duplex } from "node:stream"
import { realTimer } from "../src/time.ts"
import { writeCloudConfig } from "./nessa-cloud-config.ts"

export const cloudUser = "user_eval_cloud_1"
const ADMISSION_CONTEXT = "nessa-hooks-admission-v1\0"
const ACCOUNT_CONTEXT = "nessa-cloud-token-v1\0"
const DAY_MS = 86_400_000
const EXPIRES_SECONDS = 2_100_000_000

export type CloudAnswer = { readonly status: number; readonly body: unknown }

function signed(context: string, claims: unknown, key: KeyObject): string {
  const payload = Buffer.from(JSON.stringify(claims), "utf8")
  const signature = sign(null, Buffer.concat([Buffer.from(context), payload]), key)
  return `${payload.toString("base64url")}.${signature.toString("base64url")}`
}

function deviceOf(gatewayKey: string): string {
  const digest = createHash("sha256")
    .update("nessa-cloud-device-v1\0")
    .update(Buffer.from(gatewayKey, "hex"))
    .digest("hex")
  return `device_${digest.slice(0, 32)}`
}

export async function startStandInCloud({
  usage,
  routes,
  sockets,
  wallNow = realTimer().wallNow,
}: {
  usage?: () => CloudAnswer
  routes?: (asked: URL, req: IncomingMessage, res: ServerResponse) => boolean
  sockets?: (asked: URL, req: IncomingMessage, socket: Duplex, head: Buffer) => void
  wallNow?: () => number
} = {}) {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519")
  const spki = publicKey.export({ format: "der", type: "spki" })
  const providers: string[] = []
  const askedWith: (string | undefined)[] = []
  let accountToken = ""
  let url = ""

  const enroll = (asked: URL, res: ServerResponse) => {
    const gatewayKey = asked.searchParams.get("gateway_key") ?? ""
    providers.push(asked.searchParams.get("provider") ?? "")
    const admission = {
      user_id: cloudUser,
      gateway_key: gatewayKey,
      tier: "pro",
      max_gateways: 500,
      limits: {
        max_body_bytes: 262_144,
        max_header_bytes: 8_192,
        burst_per_min_per_hook: 60,
        daily_ingest_events: 1_000,
        daily_egress_bytes: 52_428_800,
        max_hooks_per_gateway: 10,
        max_gateways_per_user: 500,
        max_queued_events: 250,
        max_queued_bytes: 10_485_760,
        delivery_ttl_secs: 172_800,
      },
      iat: 1_750_000_000,
      exp: EXPIRES_SECONDS,
    }
    const now = wallNow()
    accountToken = signed(
      ACCOUNT_CONTEXT,
      {
        kind: "account",
        account: cloudUser,
        device: deviceOf(gatewayKey),
        issuedAtMs: now,
        expiresAtMs: now + DAY_MS,
      },
      privateKey,
    )
    const bundle = {
      userId: cloudUser,
      username: "eval-octo",
      email: "eval-octo@example.com",
      tier: "pro",
      expiresAt: EXPIRES_SECONDS,
      hooksUrl: url,
      relayUrl: "127.0.0.1:443",
      hooksAdmissionToken: signed(ADMISSION_CONTEXT, admission, privateKey),
      ...(usage || routes ? { accountToken } : {}),
    }
    const callback = new URL(asked.searchParams.get("redirect_uri") ?? "")
    callback.searchParams.set("state", asked.searchParams.get("state") ?? "")
    callback.searchParams.set(
      "bundle",
      Buffer.from(JSON.stringify(bundle), "utf8").toString("base64url"),
    )
    res.writeHead(302, { location: callback.toString() }).end()
  }

  const answer = (req: IncomingMessage, res: ServerResponse) => {
    const asked = new URL(req.url ?? "/", url)
    if (asked.pathname === "/desktop/enroll") return enroll(asked, res)
    if (usage && asked.pathname === "/_api/v1/limits/usage") {
      askedWith.push(req.headers.authorization)
      const { status, body } = usage()
      res.writeHead(status, { "content-type": "application/json" })
      return void res.end(JSON.stringify(body))
    }
    if (routes?.(asked, req, res)) return
    res.writeHead(404).end()
  }

  const server = createServer(answer)
  if (sockets)
    server.on("upgrade", (req, socket, head) =>
      sockets(new URL(req.url ?? "/", url), req, socket, head),
    )
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve))
  url = `http://localhost:${(server.address() as AddressInfo).port}`
  return {
    providers,
    askedWith,
    accountToken: () => accountToken,
    writeConfig: (directory: string) =>
      writeCloudConfig(directory, url, spki.subarray(spki.length - 32).toString("hex")),
    close: () =>
      new Promise<void>((resolve) => {
        server.close(() => resolve())
        server.closeAllConnections()
      }),
  }
}
