import type { IncomingMessage, ServerResponse } from "node:http"

const KEYS = "/_api/v1/keys/account"

interface SentAccountKey {
  readonly requestId: string
  readonly revision?: number
}

export class PretendKeyService {
  readonly bodies: string[] = []
  private stored: { readonly revision: number } | undefined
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
    } else if (pathname === "/_api/v1/keys/approvals") {
      this.says(res, 200, { items: [] })
    } else if (pathname === "/_api/v1/keys/artifacts") {
      this.says(res, 200, { items: [] })
    } else {
      this.refuses(res, 404, { code: "not_found" })
    }
    return true
  }

  private saves(body: string, res: ServerResponse): void {
    this.bodies.push(body)
    const { requestId, revision, ...sent } = JSON.parse(body) as SentAccountKey
    if (requestId === "" || revision !== this.stored?.revision) {
      const current = this.stored?.revision ?? 0
      this.refuses(res, 409, { code: "changed", current })
      return
    }
    this.stored = { ...sent, revision: (revision ?? 0) + 1 }
    this.says(res, 200, this.stored)
  }

  private says(res: ServerResponse, status: number, body: object): void {
    res.writeHead(status, { "content-type": "application/json" })
    res.end(JSON.stringify(body))
  }

  private refuses(res: ServerResponse, status: number, error: object): void {
    this.says(res, status, { error: { ...error, message: "Refused." } })
  }
}
