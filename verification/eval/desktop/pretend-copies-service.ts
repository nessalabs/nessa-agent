import type { IncomingMessage, ServerResponse } from "node:http"

const COPIES = "/_api/v1/copies"

interface Shelf {
  readonly gateway: string
  run: number
  open: boolean
}

export class PretendCopiesService {
  readonly calls: string[] = []
  isAway = false
  private shelf: Shelf | undefined
  private token = ""

  accepts(token: string): void {
    this.token = token
  }

  get isOpen(): boolean {
    return this.shelf?.open === true
  }

  answers(req: IncomingMessage, res: ServerResponse): boolean {
    const { pathname } = new URL(req.url ?? "/", "http://127.0.0.1")
    if (pathname !== COPIES && !pathname.startsWith(`${COPIES}/`)) return false
    const path = pathname.slice(COPIES.length)
    this.calls.push(`${req.method} ${path}`)
    if (this.isAway) {
      this.refuses(res, 503, "temporarily_unavailable")
    } else if (
      this.token === "" ||
      req.headers.authorization !== `Bearer ${this.token}`
    ) {
      this.refuses(res, 401, "sign_in_required")
    } else if (req.method === "POST") {
      const chunks: Buffer[] = []
      req.on("data", (chunk: Buffer) => chunks.push(chunk))
      req.on("end", () => this.changes(path, Buffer.concat(chunks).toString("utf8"), res))
    } else if (path === "/shelves") {
      this.says(res, 200, { items: this.isOpen ? [this.shown()] : [] })
    } else if (path === "") {
      this.says(res, 200, { items: [] })
    } else {
      this.refuses(res, 404, "not_found")
    }
    return true
  }

  private changes(path: string, body: string, res: ServerResponse): void {
    const [, , gateway = "", change] = path.split("/")
    if (change === "start") {
      this.shelf = { gateway, run: (this.shelf?.run ?? 0) + 1, open: true }
      this.says(res, 200, this.shown())
    } else if (change === "stop" && this.shelf !== undefined) {
      const { run } = JSON.parse(body) as { readonly run: number }
      if (run !== this.shelf.run) {
        this.refuses(res, 409, "changed", { current: this.shelf.run })
        return
      }
      this.shelf.open = false
      res.writeHead(204).end()
    } else {
      this.refuses(res, 404, "not_found")
    }
  }

  private shown(): object {
    return { gateway: this.shelf?.gateway, run: this.shelf?.run, copies: 0, bytes: 0 }
  }

  private says(res: ServerResponse, status: number, body: object): void {
    res.writeHead(status, { "content-type": "application/json" })
    res.end(JSON.stringify(body))
  }

  private refuses(
    res: ServerResponse,
    status: number,
    code: string,
    more: object = {},
  ): void {
    this.says(res, status, { error: { code, message: "Refused.", ...more } })
  }
}
