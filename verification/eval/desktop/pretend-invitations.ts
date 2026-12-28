import { createHash } from "node:crypto"
import type { IncomingMessage, ServerResponse } from "node:http"
import type {
  Invitation,
  InvitedPerson,
  NewParcel,
  OfferInvitationRequest,
  Parcel,
  ParcelWay,
} from "../../../crates/nessa-cloud-contract/generated/types.ts"
import { PretendKeyService } from "./pretend-key-service.ts"
import { realTimer } from "../src/time.ts"
import { PretendWebhookInbox } from "./pretend-webhook-inbox.ts"
import { startStandInCloud } from "./stand-in-cloud.ts"

const API = "/_api/v1"
const KEPT_MS = 3 * 24 * 60 * 60 * 1000

interface Asks {
  readonly account: string
  readonly device: string
  readonly method: string
  readonly path: readonly string[]
  readonly body: Buffer
}

interface Told {
  readonly status: number
  readonly body: object | Buffer
}

type Kept = { -readonly [Name in keyof Invitation]: Invitation[Name] }

const turns: Readonly<
  Record<string, { readonly from: readonly Kept["state"][]; readonly to: Kept["state"] }>
> = {
  accept: { from: ["waiting"], to: "accepted" },
  decline: { from: ["waiting"], to: "declined" },
  cancel: { from: ["packing", "waiting"], to: "cancelled" },
  "take-back": { from: ["accepted"], to: "taken_back" },
}

const wallNow = () => realTimer().wallNow!()

const notFound: Told = {
  status: 404,
  body: { error: { code: "not_found", message: "Refused." } },
}

const digestOf = (bytes: Buffer | string) =>
  `sha256:${createHash("sha256").update(bytes).digest("hex")}` as const

export class PretendInvitations {
  private readonly people = new Map<string, InvitedPerson>()
  private readonly keys = new Map<string, PretendKeyService>()
  private readonly inboxes = new Map<string, PretendWebhookInbox>()
  private readonly invitations = new Map<string, Kept>()
  private readonly parts = new Map<string, Buffer>()

  get stored(): string {
    const parts = [...this.parts.values()].map((part) => part.toString("latin1"))
    return JSON.stringify([...this.invitations.values()]) + parts.join("\n")
  }

  get states(): readonly string[] {
    return [...this.invitations.values()].map(({ state }) => state)
  }

  async person(username: string, directory: string) {
    const account = `user_eval_${username}` as const
    const keys = new PretendKeyService(account)
    this.people.set(account, { account, username })
    this.keys.set(account, keys)
    const inbox: PretendWebhookInbox = new PretendWebhookInbox(
      account,
      () => cloud.devices.newestDevice,
      wallNow,
    )
    this.inboxes.set(account, inbox)
    const cloud = await startStandInCloud({
      person: { account, name: username, email: `${username}@example.com`, username },
      routes: (asked, req, res) => {
        const signedIn = cloud.devices.signedInWith(asked.origin, req)
        if (signedIn === undefined) return false
        const { device } = signedIn.device
        return (
          this.answers({ account, device }, asked, req, res) ||
          keys.answers(req, res) ||
          inbox.answers(asked, req, res)
        )
      },
      sockets: (asked, req, socket, head) => inbox.connects(asked, req, socket, head),
    })
    const close = async () => {
      inbox.close()
      await cloud.close()
    }
    return { config: cloud.writeConfig(directory), close }
  }

  private answers(
    who: Pick<Asks, "account" | "device">,
    { pathname }: URL,
    req: IncomingMessage,
    res: ServerResponse,
  ): boolean {
    const [area = "", ...path] = pathname.slice(API.length + 1).split("/")
    const isPersonsKey = area === "keys" && path[0] === "people"
    if (!isPersonsKey && area !== "people" && area !== "invitations") return false
    const chunks: Buffer[] = []
    req.on("data", (chunk: Buffer) => chunks.push(chunk))
    req.on("end", () => {
      const asks = { ...who, method: req.method ?? "", body: Buffer.concat(chunks) }
      const { status, body } = this.told(area, { ...asks, path })
      const isPart = Buffer.isBuffer(body)
      const type = isPart ? "application/octet-stream" : "application/json"
      res.writeHead(status, { "content-type": type })
      res.end(isPart ? body : JSON.stringify(body))
    })
    return true
  }

  private told(area: string, asks: Asks): Told {
    if (area === "invitations") return this.invitation(asks)
    const [first = "", second = ""] = asks.path
    if (area === "keys") {
      const key = this.keys.get(second)?.shared
      return key ? { status: 200, body: { account: second, ...key } } : notFound
    }
    const isOne = ({ account, username }: InvitedPerson) =>
      first === "named" ? username === second : account === first
    const person = [...this.people.values()].find(isOne)
    return person ? { status: 200, body: person } : notFound
  }

  private invitation(asks: Asks): Told {
    const { account, method, path, body } = asks
    const [id, step, way, ...rest] = path
    const mine = [...this.invitations.values()].filter(
      ({ from, to, state }) =>
        from === account || (to === account && state !== "packing"),
    )
    if (id === undefined || id === "")
      return { status: 200, body: { items: mine.map(listed), next: null } }
    const kept = mine.find(({ invitation }) => invitation === id)
    if (step === "offer")
      return this.offers(
        id,
        kept,
        asks,
        JSON.parse(body.toString()) as OfferInvitationRequest,
      )
    if (kept === undefined) return notFound
    if (step === "parcels") {
      const digest = rest[1] ?? ""
      const place = [id, way, digest].join("/")
      if (method === "GET") {
        const part = this.parts.get(place)
        return part ? { status: 200, body: part } : notFound
      }
      if (digestOf(body) !== digest) return notFound
      this.parts.set(place, body)
      return { status: 200, body: { digest, bytes: body.length } }
    }
    const turn = turns[step ?? ""]
    if (step === "return" && way === undefined) {
      if (kept.state !== "accepted" && kept.state !== "returned")
        return { status: 200, body: { invitation: kept, missing: [] } }
      const { parcel } = JSON.parse(body.toString()) as { parcel: NewParcel }
      const missing = this.missing(id, "back", parcel)
      const isWhole = missing.length === 0
      kept.back = parcelOf(parcel, isWhole ? "ready" : "packing")
      this.becomes(kept, "returned")
      return { status: 200, body: { invitation: kept, missing } }
    }
    if (step === "return" && kept.back) {
      kept.back = { ...kept.back, state: "taken" }
      this.becomes(kept, "returned")
    } else if (turn?.from.includes(kept.state)) {
      if (step === "accept") kept.toDevice = asks.device as Kept["fromDevice"]
      this.becomes(kept, turn.to)
    }
    return { status: 200, body: kept }
  }

  private offers(
    id: string,
    kept: Kept | undefined,
    { account, device }: Asks,
    { kind, to, parcel }: OfferInvitationRequest,
  ): Told {
    const missing = this.missing(id, "out", parcel)
    if (kept && kept.state !== "packing")
      return { status: 200, body: { invitation: kept, missing: [] } }
    const now = wallNow()
    const invitation: Kept = kept ?? {
      invitation: id as Kept["invitation"],
      kind,
      from: account as Kept["from"],
      to,
      fromDevice: device as Kept["fromDevice"],
      state: "packing",
      revision: 0,
      madeAtMs: now,
      sinceMs: now,
    }
    this.invitations.set(id, invitation)
    invitation.out = parcelOf(parcel, missing.length === 0 ? "ready" : "packing")
    this.becomes(invitation, missing.length === 0 ? "waiting" : "packing")
    return { status: 200, body: { invitation, missing } }
  }

  private becomes(kept: Kept, state: Kept["state"]): void {
    kept.state = state
    kept.revision += 1
    kept.sinceMs = wallNow()
    if (state === "packing") return
    for (const account of [kept.from, kept.to])
      setImmediate(() => this.inboxes.get(account)?.tellsOfInvitations())
  }

  private missing(id: string, way: ParcelWay, { parts }: NewParcel): readonly string[] {
    const isMissing = (digest: string) => !this.parts.has([id, way, digest].join("/"))
    return parts.map(({ digest }) => digest).filter(isMissing)
  }
}

function parcelOf(parcel: NewParcel, state: Parcel["state"]): Parcel {
  return {
    ...parcel,
    state,
    contents: digestOf(parcel.parts.map(({ digest }) => digest).join()),
    bytes: parcel.parts.reduce((all, { bytes }) => all + bytes, 0),
    goesAtMs: wallNow() + KEPT_MS,
  }
}

function listed({ out, back, ...one }: Kept): object {
  const entry = (parcel: Parcel | undefined) => {
    if (!parcel) return undefined
    const { parts: _, ...rest } = parcel
    return rest
  }
  return { ...one, out: entry(out), back: entry(back) }
}
