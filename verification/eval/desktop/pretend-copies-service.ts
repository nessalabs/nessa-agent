import type { IncomingMessage, ServerResponse } from "node:http"

const COPIES = "/_api/v1/copies"

interface Shelf {
  readonly gateway: string
  run: number
  open: boolean
}

interface SentCopy {
  readonly run: number
  readonly attempt: number
  readonly revision?: number
  readonly key: object
  readonly details: string
  readonly accountKeyVersion: number
  readonly signature: string
  readonly parts: readonly { readonly digest: string; readonly bytes: number }[]
}

interface KeptCopy {
  attempt: number
  revision: number | undefined
  copy: (Omit<SentCopy, "run" | "attempt"> & { readonly artifact: string }) | undefined
  readonly parts: Map<string, Buffer>
}

export class PretendCopiesService {
  readonly calls: string[] = []
  isAway = false
  private readonly owner: string
  private shelf: Shelf | undefined
  private readonly kept = new Map<string, KeptCopy>()

  constructor(owner: string) {
    this.owner = owner
  }

  get isOpen(): boolean {
    return this.shelf?.open === true
  }

  leftByALostComputer(): () => void {
    const shelf = this.shelf && { ...this.shelf }
    const kept = new Map(this.kept)
    return () => {
      this.shelf = shelf
      for (const [artifact, copy] of kept) this.kept.set(artifact, copy)
    }
  }

  get gateway(): string {
    return this.shelf?.gateway ?? ""
  }

  revisionOf(artifact: string): number {
    const kept = this.kept.get(artifact)
    return kept?.copy === undefined ? 0 : (kept.revision ?? 0)
  }

  get held(): string {
    const all = [...this.kept.values()].flatMap(({ copy, parts }) => [
      JSON.stringify(copy ?? {}),
      ...[...parts.values()].map((part) => part.toString("latin1")),
    ])
    return all.join("\n")
  }

  answers(req: IncomingMessage, res: ServerResponse): boolean {
    const { pathname } = new URL(req.url ?? "/", "http://127.0.0.1")
    if (pathname !== COPIES && !pathname.startsWith(`${COPIES}/`)) return false
    const path = pathname.slice(COPIES.length)
    this.calls.push(`${req.method} ${path}`)
    if (this.isAway) {
      this.refuses(res, 503, "temporarily_unavailable")
    } else if (req.method === "POST" || req.method === "PUT") {
      const chunks: Buffer[] = []
      req.on("data", (chunk: Buffer) => chunks.push(chunk))
      req.on("end", () => {
        const body = Buffer.concat(chunks)
        const [, first, , artifact = "", ...rest] = path.split("/")
        if (first === "shelves") this.changes(path, body.toString("utf8"), res)
        else this.changesCopy(artifact, rest, body, res)
      })
    } else if (path === "/shelves") {
      this.says(res, 200, { items: this.isOpen ? [this.shown()] : [] })
    } else if (path === "") {
      const copies = [...this.kept.values()].flatMap(({ copy }) => copy ?? [])
      this.says(res, 200, { items: copies })
    } else {
      this.shows(path, res)
    }
    return true
  }

  private shows(path: string, res: ServerResponse): void {
    const [, , , artifact = "", , digest] = path.split("/")
    const kept = this.kept.get(artifact)
    const part = digest === undefined ? undefined : kept?.parts.get(digest)
    if (part !== undefined) {
      res.writeHead(200, { "content-type": "application/octet-stream" }).end(part)
    } else if (digest === undefined && kept?.copy !== undefined) {
      this.says(res, 200, kept.copy)
    } else {
      this.refuses(res, 404, "not_found")
    }
  }

  private changesCopy(
    artifact: string,
    [change, digest = ""]: readonly string[],
    body: Buffer,
    res: ServerResponse,
  ): void {
    const kept: KeptCopy = this.kept.get(artifact) ?? {
      attempt: 0,
      revision: undefined,
      copy: undefined,
      parts: new Map(),
    }
    if (!this.isOpen) {
      this.refuses(res, 409, "copies_stopped")
      return
    }
    this.kept.set(artifact, kept)
    if (change === "parts") {
      kept.parts.set(digest, body)
      res.writeHead(204).end()
      return
    }
    const { revision } = kept
    if (change === "start") {
      kept.attempt += 1
      this.says(res, 200, {
        attempt: kept.attempt,
        ...(revision === undefined ? {} : { revision }),
      })
      return
    }
    const sent = JSON.parse(body.toString("utf8")) as SentCopy
    if (sent.revision !== revision) {
      this.refuses(res, 409, "changed", { current: revision ?? 0 })
      return
    }
    kept.revision = (revision ?? 0) + 1
    if (change === "remove") {
      kept.attempt += 1
      kept.copy = undefined
      kept.parts.clear()
      res.writeHead(204).end()
      return
    }
    const { key, details, accountKeyVersion, signature, parts } = sent
    const saved = { key, details, accountKeyVersion, signature, parts }
    kept.copy = {
      ...saved,
      artifact,
      revision: kept.revision,
      ...{ owner: this.owner, gateway: this.gateway, savedAtMs: kept.revision },
    }
    const named = new Set(parts.map((part) => part.digest))
    for (const old of kept.parts.keys()) if (!named.has(old)) kept.parts.delete(old)
    this.says(res, 200, kept.copy)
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
      this.kept.clear()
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
