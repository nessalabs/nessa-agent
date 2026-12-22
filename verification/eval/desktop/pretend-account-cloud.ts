import { generateKeyPairSync, sign } from "node:crypto"
import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import { realTimer } from "../src/time.ts"
import { writeCloudConfig } from "./nessa-cloud-config.ts"
import { PretendKeyService } from "./pretend-key-service.ts"

const ACCOUNT = "user_eval_account_key"
const EXPIRES = 2_100_000_000

type Key = Parameters<typeof sign>[2]

function signed(context: string, claims: object, key: Key): string {
  const words = Buffer.from(JSON.stringify(claims), "utf8")
  const signature = sign(null, Buffer.concat([Buffer.from(context, "utf8"), words]), key)
  return `${words.toString("base64url")}.${signature.toString("base64url")}`
}

function admission(gatewayKey: string, key: Key): string {
  const claims = {
    user_id: ACCOUNT,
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
    exp: EXPIRES,
  }
  return signed("nessa-hooks-admission-v1\0", claims, key)
}

export async function pretendAccountCloud(directory: string) {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519")
  const issuer = publicKey.export({ format: "der", type: "spki" }).subarray(-32)
  const keys = new PretendKeyService(ACCOUNT)
  let accountToken = ""
  let origin = ""
  const cloud = createServer((req, res) => {
    if (keys.answers(req, res)) return
    const asked = new URL(req.url ?? "/", "http://127.0.0.1")
    if (asked.pathname !== "/desktop/enroll") {
      res.writeHead(404).end()
      return
    }
    const issuedAtMs = realTimer().wallNow!()
    const claims = {
      kind: "account",
      account: ACCOUNT,
      device: asked.searchParams.get("device"),
      issuedAtMs,
      expiresAtMs: issuedAtMs + 86_400_000,
    }
    accountToken = signed("nessa-cloud-token-v1\0", claims, privateKey)
    keys.accepts(accountToken)
    const bundle = {
      userId: ACCOUNT,
      username: "eval-keys",
      email: "eval-keys@example.com",
      tier: "pro",
      expiresAt: EXPIRES,
      hooksUrl: origin,
      relayUrl: "127.0.0.1:443",
      hooksAdmissionToken: admission(
        asked.searchParams.get("gateway_key") ?? "",
        privateKey,
      ),
      accountToken,
    }
    const back = new URL(asked.searchParams.get("redirect_uri") ?? "")
    back.searchParams.set("state", asked.searchParams.get("state") ?? "")
    back.searchParams.set(
      "bundle",
      Buffer.from(JSON.stringify(bundle), "utf8").toString("base64url"),
    )
    res.writeHead(302, { location: back.toString() }).end()
  })
  await new Promise<void>((resolve) => cloud.listen(0, "127.0.0.1", resolve))
  origin = `http://127.0.0.1:${(cloud.address() as AddressInfo).port}`
  return {
    config: writeCloudConfig(directory, origin, issuer.toString("hex")),
    bodies: keys.bodies,
    token: () => accountToken,
    close: async () => {
      cloud.closeAllConnections()
      await new Promise<void>((resolve) => cloud.close(() => resolve()))
    },
  }
}
