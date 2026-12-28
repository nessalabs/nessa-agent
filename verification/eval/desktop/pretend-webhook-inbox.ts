import { createHmac, randomBytes } from "node:crypto"
import type { IncomingMessage, ServerResponse } from "node:http"
import type { Duplex } from "node:stream"
import { WebSocketServer, type WebSocket } from "ws"
import type {
  Device,
  Hook,
  LockedWebhook,
  WebhookContent,
} from "../../../crates/nessa-cloud-contract/generated/types.ts"
import { sealTo } from "./hpke.ts"
import { bound } from "./sign-in-answer.ts"

const WEBHOOKS = "/_api/v1/webhooks"
const LENGTH_BYTES = 8

type Sent = { readonly headers: Readonly<Record<string, string>>; readonly body: string }

function padded(content: Buffer): Buffer {
  const used = LENGTH_BYTES + content.length
  const exponent = Math.floor(Math.log2(used))
  const step = 2 ** Math.max(0, exponent - Math.floor(Math.log2(exponent)) - 1)
  const all = Buffer.alloc(Math.ceil(used / step) * step)
  all.writeBigUInt64BE(BigInt(content.length))
  content.copy(all, LENGTH_BYTES)
  return all
}

const newId = <Kind extends string>(kind: Kind) =>
  `${kind}_${randomBytes(16).toString("hex")}` as const

export function signedGithubWebhook(secret: string, title: string, filler = ""): Sent {
  const body = JSON.stringify({
    action: "opened",
    repository: { full_name: "nessalabs/nessa-agent" },
    sender: { login: "octocat" },
    pull_request: {
      title,
      html_url: "https://github.com/nessalabs/nessa-agent/pull/999",
    },
    filler,
  })
  const signature = createHmac("sha256", secret).update(body).digest("hex")
  return {
    headers: {
      "x-github-event": "pull_request",
      "x-github-delivery": title,
      "x-hub-signature-256": `sha256=${signature}`,
    },
    body,
  }
}

export class PretendWebhookInbox {
  readonly runsRefused: string[] = []
  readonly confirmed: number[] = []
  isAway = false
  private readonly account: string
  private readonly device: () => Device
  private readonly now: () => number
  private readonly inbox = newId("inbox")
  private readonly hooks = new Map<string, Hook>()
  private waiting: LockedWebhook[] = []
  private last = 0
  private readonly bells = new WebSocketServer({ noServer: true })

  constructor(account: string, device: () => Device, now: () => number) {
    this.account = account
    this.device = device
    this.now = now
  }

  get addresses(): readonly Hook[] {
    return [...this.hooks.values()]
  }

  get listeners(): number {
    return this.bells.clients.size
  }

  receives(url: string, { headers, body }: Sent): number {
    const hook = this.addresses.find((one) => one.url === url)
    if (hook === undefined) throw new Error("nobody has this address")
    const content: WebhookContent = {
      query: "",
      headers: Object.entries(headers).map(([name, value]) => ({
        name,
        value: Buffer.from(value).toString("base64url"),
      })),
      body: Buffer.from(body).toString("base64url"),
    }
    const { device, sealing } = this.device()
    const webhook = newId("webhook")
    const receivedAtMs = this.now()
    const locked = sealTo(Buffer.from(sealing, "base64url"), {
      cipher: "aes-256-gcm",
      info: Buffer.from("nessa-webhook/v1"),
      additional: bound([
        "webhook",
        this.account,
        device,
        hook.hook,
        webhook,
        receivedAtMs,
      ]),
      plain: padded(Buffer.from(JSON.stringify(content))),
    })
    this.last += 1
    this.waiting.push({
      webhook,
      order: this.last,
      hook: hook.hook,
      receivedAtMs,
      locked: locked.toString("base64url"),
    })
    this.rings()
    return this.last
  }

  answers(asked: URL, request: IncomingMessage, response: ServerResponse): boolean {
    if (!asked.pathname.startsWith(`${WEBHOOKS}/`)) return false
    const chunks: Buffer[] = []
    request.on("data", (chunk: Buffer) => chunks.push(chunk))
    request.on("end", () => {
      const said = Buffer.concat(chunks).toString("utf8")
      const body = said === "" ? {} : (JSON.parse(said) as Record<string, unknown>)
      const { status, answer } = this.answer(asked, request, body)
      response.writeHead(status, { "content-type": "application/json" })
      response.end(answer === undefined ? undefined : JSON.stringify(answer))
    })
    return true
  }

  connects(asked: URL, request: IncomingMessage, socket: Duplex, head: Buffer): void {
    if (asked.pathname !== `${WEBHOOKS}/socket`) return void socket.destroy()
    this.bells.handleUpgrade(request, socket, head, (bell: WebSocket) => {
      bell.send(JSON.stringify({ kind: "ring", last: this.last }))
    })
  }

  close(): void {
    for (const bell of this.bells.clients) bell.terminate()
    this.bells.close()
  }

  tellsOfInvitations(): void {
    this.rings("invitations")
  }

  private rings(about: "webhooks" | "invitations" = "webhooks"): void {
    for (const bell of this.bells.clients)
      bell.send(JSON.stringify({ kind: "ring", last: this.last, about }))
  }

  private answer(asked: URL, request: IncomingMessage, body: Record<string, unknown>) {
    const refuses = (status: number, code: string) => ({
      status,
      answer: { error: { code, message: "Refused." } },
    })
    if (this.isAway) {
      this.runsRefused.push(String(request.headers["x-request-id"]))
      return refuses(503, "temporarily_unavailable")
    }
    const path = asked.pathname.slice(WEBHOOKS.length)
    const [, , hookId = ""] = path.split("/")
    if (path === "/addresses" && request.method === "GET")
      return { status: 200, answer: { items: this.addresses, next: null } }
    if (path === "/addresses") {
      const requestId = String(body.requestId)
      const made = this.hooks.get(requestId) ?? {
        hook: newId("hook"),
        name: String(body.name),
        url: `${asked.origin}${WEBHOOKS}/in/${randomBytes(32).toString("base64url")}`,
        madeAtMs: this.now(),
      }
      this.hooks.set(requestId, made)
      return { status: 200, answer: made }
    }
    if (path.endsWith("/remove")) {
      const found = [...this.hooks].find(([, one]) => one.hook === hookId)
      if (found === undefined) return refuses(404, "not_found")
      this.hooks.delete(found[0])
      return { status: 204, answer: undefined }
    }
    if (path === "/confirm") {
      const through = Number(body.through)
      if (body.inbox === this.inbox) {
        this.waiting = this.waiting.filter(({ order }) => order > through)
        this.confirmed.push(through)
      }
      return { status: 204, answer: undefined }
    }
    if (path === "/waiting") {
      const after = Number(asked.searchParams.get("after"))
      const limit = Number(asked.searchParams.get("limit"))
      const webhooks = this.waiting.filter(({ order }) => order > after).slice(0, limit)
      return {
        status: 200,
        answer: { inbox: this.inbox, webhooks, last: this.last, lostThrough: 0 },
      }
    }
    return refuses(404, "not_found")
  }
}
