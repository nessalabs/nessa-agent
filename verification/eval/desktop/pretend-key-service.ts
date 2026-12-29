import type { IncomingMessage, ServerResponse } from "node:http"
import { realTimer } from "../src/time.ts"
import { PretendNessaKey } from "./nessa-lock.ts"

const KEYS = "/_api/v1/keys/account"
const ARTIFACT_KEYS = "/_api/v1/keys/artifacts"

interface PublicKey {
  readonly version: number
  readonly follows?: { readonly version: number; readonly approved?: string }
}

interface SentAccountKey {
  readonly requestId: string
  readonly revision?: number
  readonly publicKey: PublicKey
  readonly locks: readonly AccountKeyLock[]
}

interface AccountKeyLock {
  readonly holder: { readonly kind: string; readonly sealing?: string }
  readonly locked: string
}

interface Opening {
  readonly device: string
  readonly version: number
  readonly atMs: number
}

interface StoredAccountKey {
  readonly revision: number
  readonly locks: readonly AccountKeyLock[]
  readonly publicKey: PublicKey
}

interface SentArtifactKey {
  readonly requestId: string
  readonly key: { readonly key: string; readonly version: number }
  readonly use: "copy" | "page"
  readonly previousRevision?: number
  readonly holders: readonly {
    readonly holder: { readonly kind: string; readonly accountKeyVersion?: number }
    readonly locked: string
  }[]
  readonly signature: string
}

type StoredArtifactKey = Omit<SentArtifactKey, "requestId" | "previousRevision"> & {
  readonly owner: string
  readonly revision: number
}

export class PretendKeyService {
  readonly bodies: string[] = []
  private readonly history = new Map<number, StoredAccountKey>()
  private readonly artifacts = new Map<string, StoredArtifactKey>()
  private readonly account: string
  private beforeSaving: (() => Promise<void>) | undefined

  private readonly openings: Opening[] = []
  private nessa: PretendNessaKey | undefined

  private readonly now: () => number

  constructor(account: string, now = () => realTimer().wallNow!()) {
    this.account = account
    this.now = now
  }

  offersHelp() {
    this.nessa = new PretendNessaKey()
  }

  get nessasLock(): AccountKeyLock | undefined {
    return this.stored?.locks.find(({ holder }) => holder.kind === "nessa")
  }

  get shared(): PublicKey | undefined {
    return this.approved?.publicKey
  }

  get artifactKeys(): readonly StoredArtifactKey[] {
    return [...this.artifacts.values()]
  }

  holdsNextSave() {
    const arrived = Promise.withResolvers<void>()
    const released = Promise.withResolvers<void>()
    this.beforeSaving = () => {
      this.beforeSaving = undefined
      arrived.resolve()
      return released.promise
    }
    return { arrived: arrived.promise, release: () => released.resolve() }
  }

  answers(req: IncomingMessage, res: ServerResponse, device = ""): boolean {
    const { pathname } = new URL(req.url ?? "/", "http://127.0.0.1")
    if (!pathname.startsWith("/_api/v1/keys/")) return false
    const removal = /^\/_api\/v1\/keys\/artifacts\/([^/]+)\/\d+\/remove$/.exec(pathname)
    if (pathname === KEYS && req.method === "POST") {
      const held = this.beforeSaving?.() ?? Promise.resolve()
      this.reads(req, (body) => void held.then(() => this.saves(body, res)))
    } else if (pathname === "/_api/v1/keys/nessa" && this.nessa !== undefined) {
      this.says(res, 200, { sealing: this.nessa.sealing })
    } else if (pathname === `${KEYS}/openings`) {
      this.says(res, 200, { openings: this.openings })
    } else if (pathname === `${KEYS}/open` && req.method === "POST") {
      this.reads(req, (body) => this.opens(body, device, res))
    } else if (pathname === KEYS && this.stored !== undefined) {
      this.says(res, 200, this.stored)
    } else if (pathname === `${KEYS}/approved` && this.approved !== undefined) {
      this.says(res, 200, this.approved)
    } else if (pathname === "/_api/v1/keys/approvals") {
      this.says(res, 200, { items: [] })
    } else if (pathname === ARTIFACT_KEYS && req.method === "POST") {
      this.reads(req, (body) => this.makes(body, res))
    } else if (pathname === ARTIFACT_KEYS) {
      this.says(res, 200, { items: this.artifactKeys.map(listed) })
    } else if (removal !== null && req.method === "POST") {
      this.reads(req, (body) => this.removes(removal[1] ?? "", body, res))
    } else if (this.artifacts.has(pathname.slice(ARTIFACT_KEYS.length + 1))) {
      const key = this.artifacts.get(pathname.slice(ARTIFACT_KEYS.length + 1))
      this.says(res, 200, key ?? {})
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

  private reads(req: IncomingMessage, then: (body: string) => void): void {
    const chunks: Buffer[] = []
    req.on("data", (chunk: Buffer) => chunks.push(chunk))
    req.on("end", () => then(Buffer.concat(chunks).toString("utf8")))
  }

  private makes(body: string, res: ServerResponse): void {
    this.bodies.push(body)
    const { requestId, previousRevision, ...sent } = JSON.parse(body) as SentArtifactKey
    const name = sent.key.key
    if (requestId === "" || previousRevision !== undefined || this.artifacts.has(name)) {
      const current = this.artifacts.get(name)?.revision ?? 0
      this.refuses(res, 409, { code: "changed", current })
      return
    }
    const made = { ...sent, owner: this.account, revision: 1 }
    this.artifacts.set(name, made)
    this.says(res, 200, made)
  }

  private removes(name: string, body: string, res: ServerResponse): void {
    this.bodies.push(body)
    const kept = this.artifacts.get(name)
    const { revision } = JSON.parse(body) as { readonly revision?: number }
    if (kept === undefined || revision !== kept.revision) {
      this.refuses(res, 409, { code: "changed", current: kept?.revision ?? 0 })
      return
    }
    this.artifacts.delete(name)
    res.writeHead(204).end()
  }

  private opens(body: string, device: string, res: ServerResponse): void {
    this.bodies.push(body)
    const { revision, sealing } = JSON.parse(body) as {
      readonly revision: number
      readonly sealing: string
    }
    const { stored, nessa, nessasLock } = this
    if (stored === undefined || revision !== stored.revision) {
      this.refuses(res, 409, { code: "changed", current: stored?.revision ?? 0 })
      return
    }
    if (nessa === undefined || nessasLock === undefined) {
      this.refuses(res, 403, { code: "forbidden" })
      return
    }
    const { version } = stored.publicKey
    const holder = { account: this.account, version, device }
    const locked = nessa.locksAgain(nessasLock.locked, holder, sealing)
    this.openings.unshift({ device, version, atMs: this.now() })
    this.says(res, 200, { device, version, revision, locked })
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

function listed({ key, use, revision, holders }: StoredArtifactKey): object {
  const versions = holders.map(({ holder }) => holder.accountKeyVersion)
  return {
    key,
    use,
    revision,
    serverAccess: holders.some(({ holder }) => holder.kind === "server") ? "on" : "off",
    accountKeyVersion: versions.find((version) => version !== undefined),
  }
}
