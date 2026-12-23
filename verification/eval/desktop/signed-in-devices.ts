import { randomBytes, verify } from "node:crypto"
import type { IncomingMessage, ServerResponse } from "node:http"
import type {
  Account,
  DescribeDeviceRequest,
  Device,
  DeviceKind,
  FinishSignInRequest,
} from "../../../crates/nessa-cloud-contract/generated/types.ts"
import examples from "../../../crates/nessa-cloud-contract/generated/examples.json" with { type: "json" }
import { bound, returnFromSignIn } from "./sign-in-answer.ts"

const DEVICES = "/_api/v1/devices"
const ED25519_KEY = Buffer.from("302a300506032b6570032100", "hex")

type Person = Partial<Omit<Account, "account">> & { readonly account: string }
type Told = { readonly status: number; readonly body: unknown }
type SignedIn = { readonly token: string; device: Device }
type Signed = {
  readonly signing: string
  readonly said: readonly (string | number | Buffer)[]
  readonly signature: string
}

const example = examples.accounts.find(
  ({ operation, answer }) => operation === "readAccount" && answer.status === 200,
)
if (example === undefined) throw new Error("the contract has no example of an account")
export const exampleAccount = example.answer.body as unknown as Account

function isSignedBy({ signing, said, signature }: Signed): boolean {
  const key = Buffer.concat([ED25519_KEY, Buffer.from(signing, "base64url")])
  return verify(
    null,
    bound(said),
    { key, format: "der", type: "spki" },
    Buffer.from(signature, "base64url"),
  )
}

async function bodyOf<Body>(request: IncomingMessage): Promise<Body> {
  const parts: Buffer[] = []
  for await (const part of request) parts.push(part as Buffer)
  return JSON.parse(Buffer.concat(parts).toString("utf8")) as Body
}

function says(response: ServerResponse, status: number, body: object): void {
  response.writeHead(status, { "content-type": "application/json" })
  response.end(JSON.stringify(body))
}

function refuses(response: ServerResponse, status: number, code: string): void {
  says(response, status, { error: { code, message: "Refused." } })
}

export class SignedInDevices {
  private readonly account: Account
  private readonly now: () => number
  private readonly told: () => Told | undefined
  private readonly codes = new Set<string>()
  private readonly signIns = new Map<string, SignedIn>()
  private newest = ""

  constructor(
    person: Person,
    now: () => number,
    told: () => Told | undefined = () => undefined,
  ) {
    this.account = { ...exampleAccount, ...person } as Account
    this.now = now
    this.told = told
  }

  get newestToken(): string {
    return this.newest
  }

  get newestDevice(): Device {
    const signedIn = this.signIns.get(this.newest)
    if (signedIn === undefined) throw new Error("no device is signed in")
    return signedIn.device
  }

  get names(): readonly string[] {
    return [...this.signIns.values()].map(({ device }) => device.name)
  }

  signsInElsewhere(name: string, kind: DeviceKind): void {
    const id = randomBytes(16).toString("hex")
    const now = this.now()
    const half = () => randomBytes(32).toString("base64url")
    const device: Device = {
      device: `device_${id}`,
      signIn: `sign_in_${id}`,
      kind,
      name,
      revision: 1,
      reach: null,
      signing: half(),
      sealing: half(),
      signedInAtMs: now,
      seenAtMs: now,
    }
    this.signIns.set(id, { token: id, device })
  }

  removesAll(): void {
    this.signIns.clear()
  }

  signedInWith(origin: string, request: IncomingMessage): SignedIn | undefined {
    const token = request.headers.authorization?.replace(/^Bearer /, "") ?? ""
    const [sentAtMs = "", bodyHash = "", signature = ""] = String(
      request.headers["nessa-proof"],
    ).split(".")
    const signedIn = this.signIns.get(token)
    if (signedIn === undefined) return undefined
    const isProved = isSignedBy({
      signing: signedIn.device.signing,
      said: [
        "nessa-request/v1",
        origin,
        token,
        request.method ?? "GET",
        request.url ?? "/",
        Number(sentAtMs),
        Buffer.from(bodyHash, "base64url"),
      ],
      signature,
    })
    return isProved ? signedIn : undefined
  }

  answers(asked: URL, request: IncomingMessage, response: ServerResponse): boolean {
    if (asked.pathname === "/device") {
      const code = randomBytes(32).toString("base64url")
      this.codes.add(code)
      response.writeHead(302, { location: returnFromSignIn(asked, { code }) }).end()
      return true
    }
    if (!asked.pathname.startsWith("/_api/")) return false
    if (asked.pathname === `${DEVICES}/sign-ins`) {
      void this.finishes(asked.origin, request, response)
      return true
    }
    const signedIn = this.signedInWith(asked.origin, request)
    if (signedIn === undefined) {
      refuses(response, 401, "sign_in_required")
      return true
    }
    if (asked.pathname === "/_api/v1/accounts/me") {
      const { status, body } = this.told() ?? { status: 200, body: this.account }
      says(response, status, body as object)
    } else if (asked.pathname === DEVICES) says(response, 200, this.list())
    else if (asked.pathname === `${DEVICES}/me`)
      void this.describes(signedIn, request, response)
    else if (asked.pathname.endsWith("/end")) {
      const signIn = asked.pathname.split("/").at(-2)
      const ended = [...this.signIns.values()].find(
        ({ device }) => device.signIn === signIn,
      )
      if (ended === undefined) refuses(response, 404, "not_found")
      else {
        this.signIns.delete(ended.token)
        says(response, 200, { signIn, left: [] })
      }
    } else return false
    return true
  }

  private list() {
    const devices = [...this.signIns.values()].map(({ device }) => device)
    return { account: this.account.account, devices }
  }

  private async finishes(
    origin: string,
    request: IncomingMessage,
    response: ServerResponse,
  ): Promise<void> {
    const { code, signature, ...card } = await bodyOf<FinishSignInRequest>(request)
    const { device: id, kind, name, signing, sealing } = card
    const keys = [signing, sealing].map((key) => Buffer.from(key, "base64url"))
    const said = ["nessa-sign-in/v1", origin, code, id, kind, name, ...keys]
    if (!this.codes.delete(code) || !isSignedBy({ signing, said, signature }))
      return refuses(response, 404, "not_found")
    const signIn = `sign_in_${randomBytes(16).toString("hex")}` as const
    const issuedAtMs = this.now()
    const { account } = this.account
    const claims = { account, device: id, signIn, issuedAtMs }
    const token = [Buffer.from(JSON.stringify(claims)), randomBytes(64)]
      .map((part) => part.toString("base64url"))
      .join(".")
    const device: Device = {
      ...card,
      kind: kind as DeviceKind,
      signIn,
      revision: 1,
      reach: null,
      signedInAtMs: issuedAtMs,
      seenAtMs: issuedAtMs,
    }
    for (const [before, one] of this.signIns)
      if (one.device.device === id) this.signIns.delete(before)
    this.signIns.set(token, { token, device })
    this.newest = token
    says(response, 200, { token, account, device })
  }

  private async describes(
    signedIn: SignedIn,
    request: IncomingMessage,
    response: ServerResponse,
  ): Promise<void> {
    const { name, reach } = await bodyOf<DescribeDeviceRequest>(request)
    const { device } = signedIn
    signedIn.device = { ...device, name, reach, revision: device.revision + 1 }
    says(response, 200, signedIn.device)
  }
}
