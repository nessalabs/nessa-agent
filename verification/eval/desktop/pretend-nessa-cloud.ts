import { generateKeyPairSync, sign } from "node:crypto"
import {
  createServer,
  type IncomingMessage,
  type Server,
  type ServerResponse,
} from "node:http"
import type { AddressInfo } from "node:net"
import { realTimer } from "../src/index.ts"
import { writeCloudConfig } from "./nessa-cloud-config.ts"
import { PretendCopiesService } from "./pretend-copies-service.ts"
import { PretendKeyService } from "./pretend-key-service.ts"

const EXPIRES = 2_100_000_000

type Key = Parameters<typeof sign>[2]

function signed(context: string, claims: object, key: Key): string {
  const words = Buffer.from(JSON.stringify(claims), "utf8")
  const signature = sign(null, Buffer.concat([Buffer.from(context, "utf8"), words]), key)
  return `${words.toString("base64url")}.${signature.toString("base64url")}`
}

function admission(account: string, gatewayKey: string, key: Key): string {
  const claims = {
    user_id: account,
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

export class PretendNessaCloud {
  readonly keys = new PretendKeyService()
  readonly copies = new PretendCopiesService()
  accountToken = ""
  private readonly issuer = generateKeyPairSync("ed25519")
  private readonly account: string
  private readonly server: Server

  private constructor(account: string) {
    this.account = account
    this.server = createServer((req, res) => {
      if (this.keys.answers(req, res) || this.copies.answers(req, res)) return
      const asked = new URL(req.url ?? "/", "http://127.0.0.1")
      if (asked.pathname === "/desktop/enroll") this.signsIn(asked, res)
      else res.writeHead(404).end()
    })
  }

  static async open(account: string): Promise<PretendNessaCloud> {
    const cloud = new PretendNessaCloud(account)
    await new Promise<void>((resolve) => cloud.server.listen(0, "127.0.0.1", resolve))
    return cloud
  }

  config(directory: string): string {
    const issuer = this.issuer.publicKey.export({ format: "der", type: "spki" })
    return writeCloudConfig(
      directory,
      this.origin(),
      issuer.subarray(-32).toString("hex"),
    )
  }

  async close(): Promise<void> {
    this.server.closeAllConnections()
    await new Promise<void>((resolve) => this.server.close(() => resolve()))
  }

  private origin(): string {
    return `http://127.0.0.1:${(this.server.address() as AddressInfo).port}`
  }

  private signsIn(asked: URL, res: ServerResponse): void {
    const { privateKey } = this.issuer
    const issuedAtMs = realTimer().wallNow!()
    const claims = {
      kind: "account",
      account: this.account,
      device: asked.searchParams.get("device"),
      issuedAtMs,
      expiresAtMs: issuedAtMs + 86_400_000,
    }
    this.accountToken = signed("nessa-cloud-token-v1\0", claims, privateKey)
    this.keys.accepts(this.accountToken)
    this.copies.accepts(this.accountToken)
    const gatewayKey = asked.searchParams.get("gateway_key") ?? ""
    const bundle = {
      userId: this.account,
      username: "eval-keys",
      email: "eval-keys@example.com",
      tier: "pro",
      expiresAt: EXPIRES,
      hooksUrl: this.origin(),
      relayUrl: "127.0.0.1:443",
      hooksAdmissionToken: admission(this.account, gatewayKey, privateKey),
      accountToken: this.accountToken,
    }
    const back = new URL(asked.searchParams.get("redirect_uri") ?? "")
    back.searchParams.set("state", asked.searchParams.get("state") ?? "")
    const words = Buffer.from(JSON.stringify(bundle), "utf8")
    back.searchParams.set("bundle", words.toString("base64url"))
    res.writeHead(302, { location: back.toString() }).end()
  }
}
