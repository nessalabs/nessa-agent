import type { IncomingMessage, ServerResponse } from "node:http"

const KEYS = "/_api/v1/keys/account"

interface PublicKey {
  readonly version: number
  readonly follows?: { readonly version: number; readonly approved?: string }
}

interface SentAccountKey {
  readonly requestId: string
  readonly revision?: number
  readonly publicKey: PublicKey
}

interface StoredAccountKey {
  readonly revision: number
  readonly publicKey: PublicKey
}

export class PretendKeyService {
  readonly bodies: string[] = []
  private readonly history = new Map<number, StoredAccountKey>()
  private token = ""

  accepts(token: string): void {
    this.token = token
  }

  answers(req: IncomingMessage, res: ServerResponse): boolean {
    const { pathname } = new URL(req.url ?? "/", "http://127.0.0.1")
    if (!pathname.startsWith("/_api/v1/keys/")) return false
    if (this.token === "" || req.headers.authorization !== `Bearer ${this.token}`) {
      this.refuses(res, 401, { code: "sign_in_required" })
    } else if (pathname === KEYS && req.method === "POST") {
      const chunks: Buffer[] = []
      req.on("data", (chunk: Buffer) => chunks.push(chunk))
      req.on("end", () => this.saves(Buffer.concat(chunks).toString("utf8"), res))
    } else if (pathname === KEYS && this.stored !== undefined) {
      this.says(res, 200, this.stored)
    } else if (pathname === `${KEYS}/approved` && this.approved !== undefined) {
      this.says(res, 200, this.approved)
    } else if (pathname === "/_api/v1/keys/approvals") {
      this.says(res, 200, { items: [] })
    } else if (pathname === "/_api/v1/keys/artifacts") {
      this.says(res, 200, { items: [] })
    } else {
      this.refuses(res, 404, { code: "not_found" })
    }
    return true
  }

  private get stored(): StoredAccountKey | undefined {
    return this.history.get(Math.max(...this.history.keys()))
  }

  private get approved(): StoredAccountKey | undefined {
    const isApproved = (one: StoredAccountKey): boolean => {
      const follows = one.publicKey.follows
      if (follows === undefined) return true
      const before = this.history.get(follows.version)
      return follows.approved !== undefined && before !== undefined && isApproved(before)
    }
    return [...this.history.values()].filter(isApproved).at(-1)
  }

  private saves(body: string, res: ServerResponse): void {
    this.bodies.push(body)
    const { requestId, revision, ...sent } = JSON.parse(body) as SentAccountKey
    if (requestId === "" || revision !== this.stored?.revision) {
      const current = this.stored?.revision ?? 0
      this.refuses(res, 409, { code: "changed", current })
      return
    }
    const record = { ...sent, revision: (revision ?? 0) + 1 }
    this.history.set(sent.publicKey.version, record)
    this.says(res, 200, record)
  }

  private says(res: ServerResponse, status: number, body: object): void {
    res.writeHead(status, { "content-type": "application/json" })
    res.end(JSON.stringify(body))
  }

  private refuses(res: ServerResponse, status: number, error: object): void {
    this.says(res, status, { error: { ...error, message: "Refused." } })
  }
}
