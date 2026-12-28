import {
  createHash,
  generateKeyPairSync,
  type KeyObject,
  randomBytes,
  sign,
  X509Certificate,
} from "node:crypto"
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { request as httpsRequest } from "node:https"
import { dirname, join } from "node:path"
import type {
  Action,
  Build,
  CheckContext,
  HarnessVariant,
  Invariant,
  PersonClient,
  PreparedHarness,
  ProcessContext,
  ProcessSpec,
  Random,
  RecordRow,
  RecordSnapshot,
  RecordSource,
  World,
} from "./api.ts"
import { repoRoot } from "./capabilities.ts"
import {
  AUTHORITY_BUILD,
  authorityExecutable,
  freePort,
  type HostEnvironment,
  signedOutEnvironment,
  STOP_GRACE_MS,
} from "./gateway-env.ts"
import { waitHealthy } from "./gateway-health.ts"
import { gateway, type LocalGatewayOptions } from "./gateway.ts"
import {
  HOSTED_OIDC_CLIENT,
  type HostedIdentityProvider,
  startHostedOidc,
} from "./hosted-oidc.ts"
import { loadClient } from "./person.ts"
import { mergeRecordSources } from "./records.ts"
import { realTimer } from "./time.ts"

export const AUTHORITY_PROCESS = "enterprise-authority"
export const SECOND_ORG_PROCESS = "second-org"
export const AUTHORITY_RECORDS = "enterprise.authority"
export const ANSWER_RECORDS = "enterprise.answers"
export const SERVED_ENTERPRISE = "ent-eval"
export const CALL_TIMEOUT_MS = 5_000
export const PAUSED_CALL_TIMEOUT_MS = 400
export const INVITE_LIFETIME_MS = 86_400_000

const FOUNDER_SUBJECT = "founder"
const CALL_STATEMENT_LIFE_MS = 60_000
const CALLER_TAG = "nessa-enterprise-caller/v1"
const ADMIN_INTENT_TAG = "nessa-enterprise-admin-intent/v1"
const ORG_STATEMENT_PREFIX = Buffer.from("nessa-org-statement-v1\0", "utf8")
const ENTERPRISE_CALL_KIND = Buffer.from("enterprise-call\0", "utf8")
const STORE_UNAVAILABLE_FLAG = "enterprise-store-unavailable"
const BOOT_HEADER = "x-nessa-eval-boot"

export type Answer =
  | { readonly kind: "committed"; readonly revision: number }
  | {
      readonly kind: "invited"
      readonly revision: number
      readonly invite: string
      readonly token: string
    }
  | { readonly kind: "unchanged" }
  | { readonly kind: "bound"; readonly person: string; readonly revision: number }
  | { readonly kind: "view"; readonly view: Readonly<Record<string, unknown>> }
  | { readonly kind: "notModified" }
  | { readonly kind: "error"; readonly code: string; readonly message: string }
  | { readonly kind: "unreachable"; readonly reason: string }

export type AnswerRow = {
  readonly seq: number
  readonly boot: string | null
  readonly lostIn?: string | null
  readonly method: string
  readonly race?: number
  readonly answer: Answer
}

export type AuditRow = {
  readonly outcome: "founded" | "committed" | "refused" | "splitFrom" | "retiredInto"
  readonly revision?: number
  readonly atMs?: number
  readonly change?: string | null
  readonly refusal?: string
  readonly invite?: string | null
}

export type EnterpriseRow = {
  readonly enterprise: string
  readonly revision: number | null
  readonly orgs: readonly {
    readonly organization: string
    readonly state: string
    readonly leaveDueAtMs?: number | null
  }[]
  readonly audit: readonly AuditRow[]
}

export type AuthorityAuditRow = {
  readonly atMs: number
  readonly initiator: string | null
  readonly event: Readonly<Record<string, unknown>>
}

export type AuthorityRow = EnterpriseRow & {
  readonly boot: string
  readonly refusals: readonly string[]
}

export type RotationResult = {
  readonly status: string
  readonly asked: number
  readonly settled: number
  readonly epoch?: number
  readonly from?: string
  readonly to?: string
  readonly before?: number
  readonly after?: number
  readonly initiator: string
}

export type FixtureOrg = {
  readonly organization: string
  readonly key: string
  readonly ofOne: string
}

export type SecondOrg = {
  readonly url: string
  readonly ownerTokenFile: string
  owner(): Promise<PersonClient>
}

export type OrgFront = {
  environment(): Readonly<Record<string, string>>
  forward(gatewayUrl: string): void
}

export type EnterpriseOptions = {
  readonly orgs?: number
  readonly joined?: boolean
  readonly linked?: boolean
  readonly secondOrg?: boolean
  readonly maxAgeMs?: number
  readonly fronts?: () => Promise<readonly OrgFront[]>
  readonly local?: LocalGatewayOptions
  readonly host?: HostEnvironment
}

type OrgCredential = {
  readonly organization: string
  readonly ofOne: string
  readonly key: string
  readonly publicHex: string
  readonly privateKey: KeyObject
  readonly certPem: Buffer
  readonly keyPem: Buffer
  readonly channelHash: Buffer
}

type PreparedInvite = {
  readonly organization: string
  readonly invite: string
  readonly token: string
  readonly revision: number
  readonly inviteRef: string
}

type Health = {
  readonly boot: string
  readonly enterprise: string
  readonly founder: string
  readonly refusals: readonly string[]
  readonly maxAgeMs: number
  readonly orgs: readonly { readonly organization: string; readonly ofOne: string }[]
}

type Authority = {
  readonly executable: string
  readonly run: ProcessContext["run"]
  readonly baseEnv: Readonly<Record<string, string>>
  readonly origin: string
  readonly callPort: number
  readonly controlUrl: string
  readonly serverCaPem: Buffer
  readonly orgs: ReadonlyMap<string, OrgCredential>
  readonly orgList: readonly OrgCredential[]
  readonly founder: string
  readonly idp: HostedIdentityProvider
  readonly initialInvites: readonly PreparedInvite[]
  readonly joined: boolean
  readonly answers: AnswerRow[]
  readonly secondOrg: SecondOrg | undefined
  wallNow: () => number
  bindWallClock: (fn: () => number) => void
  health: Health | undefined
  boot: string | undefined
  seq: number
  races: number
  paused: boolean
  storeFlagSet: boolean
  joinedDone: boolean
}

const authorities = new Map<string, Authority>()

function field(value: unknown, name: string): unknown {
  return typeof value === "object" && value !== null && Object.hasOwn(value, name)
    ? (value as Record<string, unknown>)[name]
    : undefined
}

function text(value: unknown, name: string): string {
  const found = field(value, name)
  if (typeof found !== "string")
    throw new MalformedAnswer(`the authority sent no string ${name}`)
  return found
}

export class MalformedAnswer extends Error {}

export function readAnswer(frame: unknown): Answer {
  const failed = field(frame, "error")
  if (failed !== undefined)
    return { kind: "error", code: text(failed, "code"), message: text(failed, "message") }
  const result = field(frame, "result")
  const kind = text(result, "kind")
  switch (kind) {
    case "committed": {
      const revision = field(result, "revision")
      if (typeof revision !== "number")
        throw new MalformedAnswer("a commit without a revision")
      return { kind, revision }
    }
    case "invited": {
      const revision = field(result, "revision")
      if (typeof revision !== "number")
        throw new MalformedAnswer("an invite without a revision")
      return {
        kind,
        revision,
        invite: text(result, "invite"),
        token: text(result, "token"),
      }
    }
    case "unchanged":
    case "notModified":
      return { kind }
    case "bound": {
      const revision = field(result, "revision")
      if (typeof revision !== "number")
        throw new MalformedAnswer("a bind without a revision")
      return { kind, person: text(result, "person"), revision }
    }
    case "view": {
      const view = field(result, "view")
      if (typeof view !== "object" || view === null)
        throw new MalformedAnswer("a view answer without a view")
      return { kind, view: view as Record<string, unknown> }
    }
    default:
      throw new MalformedAnswer(`the authority answered an unknown kind ${kind}`)
  }
}

function realWallMs(): number {
  const wallNow = realTimer().wallNow
  if (wallNow === undefined) throw new Error("the real timer has no wall clock")
  return wallNow()
}

function canonical(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(canonical).join(",")}]`
  if (value !== null && typeof value === "object") {
    return `{${Object.keys(value as Record<string, unknown>)
      .sort()
      .map(
        (key) =>
          `${JSON.stringify(key)}:${canonical((value as Record<string, unknown>)[key])}`,
      )
      .join(",")}}`
  }
  return JSON.stringify(value)
}

function sha256(bytes: Uint8Array | string): Buffer {
  return createHash("sha256").update(bytes).digest()
}

function certSpkiSha256(pem: Buffer): Buffer {
  const spki = new X509Certificate(pem).publicKey.export({
    type: "spki",
    format: "der",
  })
  return sha256(spki)
}

function adminIntentBytes(
  enterprise: string,
  audience: string,
  change: unknown,
  expectedRevision: number,
): Buffer {
  const body = canonical({
    tag: ADMIN_INTENT_TAG,
    enterprise,
    audience,
    change,
  })
  const rev = Buffer.alloc(8)
  rev.writeBigUInt64BE(BigInt(expectedRevision))
  return sha256(Buffer.concat([Buffer.from(body, "utf8"), rev]))
}

function signEnterpriseCall(
  org: OrgCredential,
  audience: string,
  requestDigest: Buffer,
  issuedAtMs: number,
  intent: Buffer | null,
): { readonly statement: string; readonly nonce: string } {
  const nonce = randomBytes(16)
  const claimBody = canonical({
    tag: CALLER_TAG,
    channel: org.channelHash.toString("base64url"),
    audience,
    organization: org.organization,
    request: requestDigest.toString("base64url"),
    issuedAtMs,
    nonce: nonce.toString("base64url"),
    intent: intent === null ? null : intent.toString("base64url"),
  })
  const claim = sha256(Buffer.from(claimBody, "utf8"))
  const payload = Buffer.from(
    JSON.stringify({
      v: 1,
      kind: "enterprise-call",
      organization: org.organization,
      signer: org.publicHex,
      issuedAtMs,
      untilMs: issuedAtMs + CALL_STATEMENT_LIFE_MS,
      claim: claim.toString("hex"),
    }),
    "utf8",
  )
  const message = Buffer.concat([ORG_STATEMENT_PREFIX, ENTERPRISE_CALL_KIND, payload])
  const signature = sign(null, message, org.privateKey)
  return {
    statement: `${payload.toString("base64url")}.${signature.toString("base64url")}`,
    nonce: nonce.toString("base64url"),
  }
}

function decodeInviteToken(token: string): {
  readonly invite: string
  readonly tlsRootSha256: string
} {
  const prefix = "NESSA-INVITE-1."
  if (!token.startsWith(prefix)) throw new Error(`unexpected invite token: ${token}`)
  const parsed = JSON.parse(
    Buffer.from(token.slice(prefix.length), "base64url").toString("utf8"),
  ) as Record<string, unknown>
  const authority = field(parsed, "authority")
  return {
    invite: text(parsed, "invite"),
    tlsRootSha256: text(authority, "tlsRootSha256"),
  }
}

function generateOrgKeys(
  organization: string,
  certPem: Buffer,
  keyPem: Buffer,
): OrgCredential {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519")
  const jwk = publicKey.export({ format: "jwk" })
  if (typeof jwk.x !== "string") throw new Error("ed25519 jwk missing x")
  const raw = Buffer.from(jwk.x, "base64url")
  return {
    organization,
    ofOne: `of-one-${organization}`,
    key: raw.toString("base64url"),
    publicHex: raw.toString("hex"),
    privateKey,
    certPem,
    keyPem,
    channelHash: certSpkiSha256(certPem),
  }
}

function writeMtlsBundle(
  directory: string,
  orgNames: readonly string[],
  run: ProcessContext["run"],
  path: string,
): {
  readonly serverDir: string
  readonly caPath: string
  readonly caPem: Buffer
  readonly certs: ReadonlyMap<
    string,
    { readonly certPem: Buffer; readonly keyPem: Buffer }
  >
} {
  mkdirSync(directory, { recursive: true, mode: 0o700 })
  const serverDir = join(directory, "server")
  mkdirSync(serverDir, { recursive: true, mode: 0o700 })
  const env = { PATH: path }
  const openssl = (cwd: string, ...args: string[]) => {
    const result = run(
      "sh",
      ["-c", 'cd "$1" && shift && exec "$@"', "sh", cwd, "openssl", ...args],
      env,
    )
    if (result.status !== 0)
      throw new Error(`openssl ${args[0]} failed: ${result.stderr}`)
  }
  const ec = ["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes"]
  openssl(
    directory,
    "req",
    "-x509",
    ...ec,
    "-keyout",
    "ca.key",
    "-out",
    "ca.pem",
    "-days",
    "30",
    "-subj",
    "/CN=eval enterprise CA",
  )
  const caPath = join(directory, "ca.pem")
  const caKeyPath = join(directory, "ca.key")
  const caPem = readFileSync(caPath)

  openssl(
    serverDir,
    "req",
    ...ec,
    "-keyout",
    "key.pem",
    "-out",
    "leaf.csr",
    "-subj",
    "/CN=127.0.0.1",
  )
  writeFileSync(
    join(serverDir, "leaf.ext"),
    "subjectAltName=IP:127.0.0.1,DNS:localhost\nextendedKeyUsage=serverAuth,clientAuth\nbasicConstraints=CA:FALSE\n",
  )
  openssl(
    serverDir,
    "x509",
    "-req",
    "-in",
    "leaf.csr",
    "-CA",
    caPath,
    "-CAkey",
    caKeyPath,
    "-CAcreateserial",
    "-out",
    "leaf.pem",
    "-days",
    "30",
    "-extfile",
    "leaf.ext",
  )
  const serverLeaf = readFileSync(join(serverDir, "leaf.pem"))
  writeFileSync(join(serverDir, "cert.pem"), Buffer.concat([serverLeaf, caPem]))
  writeFileSync(join(serverDir, "ca.pem"), caPem)

  const certs = new Map<string, { readonly certPem: Buffer; readonly keyPem: Buffer }>()
  for (const name of orgNames) {
    const orgDir = join(directory, name)
    mkdirSync(orgDir, { recursive: true, mode: 0o700 })
    openssl(
      orgDir,
      "req",
      ...ec,
      "-keyout",
      "key.pem",
      "-out",
      "leaf.csr",
      "-subj",
      `/CN=${name}`,
    )
    writeFileSync(
      join(orgDir, "leaf.ext"),
      `subjectAltName=DNS:${name}\nextendedKeyUsage=clientAuth\nbasicConstraints=CA:FALSE\n`,
    )
    openssl(
      orgDir,
      "x509",
      "-req",
      "-in",
      "leaf.csr",
      "-CA",
      caPath,
      "-CAkey",
      caKeyPath,
      "-CAcreateserial",
      "-out",
      "cert.pem",
      "-days",
      "30",
      "-extfile",
      "leaf.ext",
    )
    writeFileSync(join(orgDir, "ca.pem"), caPem)
    certs.set(name, {
      certPem: readFileSync(join(orgDir, "cert.pem")),
      keyPem: readFileSync(join(orgDir, "key.pem")),
    })
  }
  return { serverDir, caPath, caPem, certs }
}

async function control(
  authority: Authority,
  path: string,
  body?: unknown,
): Promise<unknown> {
  const response = await fetch(`${authority.controlUrl}${path}`, {
    method: body === undefined ? "GET" : "POST",
    headers: body === undefined ? {} : { "content-type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
    signal: AbortSignal.timeout(CALL_TIMEOUT_MS),
  })
  if (!response.ok)
    throw new Error(
      `the authority's ${path} answered ${response.status}: ${await response.text()}`,
    )
  return response.json()
}

class FrameRefused extends Error {}

function postMtls(
  port: number,
  ca: Buffer,
  cert: Buffer,
  key: Buffer,
  body: string,
  timeoutMs: number,
): Promise<{
  readonly status: number
  readonly boot: string | null
  readonly body: string
}> {
  return new Promise((resolve, reject) => {
    const req = httpsRequest(
      {
        hostname: "127.0.0.1",
        port,
        path: "/call",
        method: "POST",
        ca,
        cert,
        key,
        rejectUnauthorized: true,
        headers: {
          "content-type": "application/json",
          "content-length": Buffer.byteLength(body),
        },
        timeout: timeoutMs,
      },
      (res) => {
        const chunks: Buffer[] = []
        res.on("data", (chunk: Buffer) => chunks.push(chunk))
        res.on("end", () => {
          const rawBoot = res.headers[BOOT_HEADER]
          const boot =
            typeof rawBoot === "string"
              ? rawBoot
              : Array.isArray(rawBoot)
                ? (rawBoot[0] ?? null)
                : null
          resolve({
            status: res.statusCode ?? 0,
            boot,
            body: Buffer.concat(chunks).toString("utf8"),
          })
        })
        res.on("error", reject)
      },
    )
    req.on("timeout", () => {
      req.destroy(new Error(`mTLS request timed out after ${timeoutMs}ms`))
    })
    req.on("error", reject)
    req.end(body)
  })
}

function orgOf(authority: Authority, organization: string): OrgCredential {
  const org = authority.orgs.get(organization)
  if (org === undefined) throw new Error(`unknown fixture organization ${organization}`)
  return org
}

function buildSignedFrame(
  authority: Authority,
  signerOrg: OrgCredential,
  seq: number,
  method: string,
  params: unknown,
  intent: Buffer | null,
): string {
  const id = String(seq)
  const digest = sha256(Buffer.from(canonical({ id, method, params }), "utf8"))
  const proof = signEnterpriseCall(
    signerOrg,
    authority.origin,
    digest,
    authority.wallNow(),
    intent,
  )
  return JSON.stringify({ id, method, params, proof })
}

async function sendSigned(
  authority: Authority,
  signerOrganization: string,
  transportOrganization: string,
  method: string,
  params: unknown,
  intent: Buffer | null,
  race?: number,
): Promise<Answer> {
  authority.seq += 1
  const seq = authority.seq
  const timeout = authority.paused ? PAUSED_CALL_TIMEOUT_MS : CALL_TIMEOUT_MS
  const lostIn = authority.boot
  const signerOrg = orgOf(authority, signerOrganization)
  const transportOrg = orgOf(authority, transportOrganization)
  const bodyText = buildSignedFrame(authority, signerOrg, seq, method, params, intent)
  let boot: string | null = null
  let answer: Answer
  let failure: unknown
  try {
    const response = await postMtls(
      authority.callPort,
      authority.serverCaPem,
      transportOrg.certPem,
      transportOrg.keyPem,
      bodyText,
      timeout,
    )
    if (response.status < 200 || response.status >= 300)
      throw new FrameRefused(
        `the authority refused the frame (${response.status}): ${response.body}`,
      )
    let frame: unknown
    try {
      frame = JSON.parse(response.body)
    } catch (error) {
      throw new MalformedAnswer(
        `the authority sent a frame that is not JSON: ${String(error)}`,
      )
    }
    answer = readAnswer(frame)
    boot = response.boot
    if (boot === null) throw new MalformedAnswer(`the authority sent no ${BOOT_HEADER}`)
    authority.boot = boot
  } catch (error) {
    failure = error
    answer = {
      kind: "unreachable",
      reason: error instanceof Error ? error.message : String(error),
    }
  }
  authority.answers.push({
    seq,
    boot,
    ...(boot === null ? { lostIn: lostIn ?? null } : {}),
    method,
    ...(race === undefined ? {} : { race }),
    answer,
  })
  if (failure instanceof FrameRefused || failure instanceof MalformedAnswer) throw failure
  return answer
}

function send(
  authority: Authority,
  organization: string,
  method: string,
  params: unknown,
  race?: number,
): Promise<Answer> {
  return sendSigned(authority, organization, organization, method, params, null, race)
}

function sendAdmin(
  authority: Authority,
  via: string,
  expectedRevision: number,
  change: unknown,
  race?: number,
): Promise<Answer> {
  const intent = adminIntentBytes(
    SERVED_ENTERPRISE,
    authority.origin,
    change,
    expectedRevision,
  )
  const session = authority.idp.idToken(FOUNDER_SUBJECT, intent.toString("base64url"))
  return sendSigned(
    authority,
    via,
    via,
    "enterprise.admin",
    { session, expectedRevision, change },
    intent,
    race,
  )
}

async function readHealth(authority: Authority): Promise<Health> {
  const health = await control(authority, "/eval/health")
  const refusals = field(health, "refusals")
  if (!Array.isArray(refusals) || !refusals.every((code) => typeof code === "string"))
    throw new Error("the authority listed no refusal codes")
  const maxAgeMs = field(health, "maxAgeMs")
  if (typeof maxAgeMs !== "number") throw new Error("the authority sent no maxAgeMs")
  return {
    boot: text(health, "boot"),
    enterprise: SERVED_ENTERPRISE,
    founder: authority.founder,
    refusals: refusals as string[],
    maxAgeMs,
    orgs: authority.orgList.map((org) => ({
      organization: org.organization,
      ofOne: org.ofOne,
    })),
  }
}

async function authorityRecords(authority: Authority): Promise<{
  readonly boot: string
  readonly enterprises: readonly EnterpriseRow[]
  readonly authorityAudit: readonly AuthorityAuditRow[]
}> {
  const records = await control(authority, "/eval/records")
  const listed = field(records, "enterprises")
  if (!Array.isArray(listed)) throw new Error("the authority sent no enterprises")
  const audit = field(records, "authorityAudit")
  return {
    boot: text(records, "boot"),
    enterprises: listed as readonly EnterpriseRow[],
    authorityAudit: Array.isArray(audit) ? (audit as readonly AuthorityAuditRow[]) : [],
  }
}

async function authorityRows(authority: Authority): Promise<readonly EnterpriseRow[]> {
  return (await authorityRecords(authority)).enterprises
}

function servedRow(rows: readonly EnterpriseRow[], enterprise: string): EnterpriseRow {
  const row = rows.find((each) => each.enterprise === enterprise)
  if (row === undefined || row.revision === null)
    throw new Error(`the authority does not hold ${enterprise}`)
  return row
}

function committed(answer: Answer, what: string): number {
  if (answer.kind !== "committed" && answer.kind !== "invited")
    throw new Error(`${what}: the authority answered ${JSON.stringify(answer)}`)
  return answer.revision
}

async function joinAll(authority: Authority, health: Health): Promise<void> {
  for (const prepared of authority.initialInvites) {
    const org = orgOf(authority, prepared.organization)
    committed(
      await send(authority, org.organization, "enterprise.join", {
        acceptance: {
          invite: prepared.invite,
          enterprise: health.enterprise,
          organization: org.organization,
          currentEnterprise: org.ofOne,
          keys: [org.key],
          origin: null,
          people: [],
        },
      }),
      `join ${org.organization}`,
    )
    committed(
      await send(authority, org.organization, "enterprise.publish", {
        publication: {
          organization: org.organization,
          revision: 1,
          policy: null,
          members: [health.founder],
          admins: [],
          teams: [],
          teamMembers: [],
          needs: [],
          keys: [org.key],
          origin: null,
        },
      }),
      `publish founder for ${org.organization}`,
    )
  }
}

export function authoritySpec(authority: Authority, build: Build): ProcessSpec {
  return {
    name: AUTHORITY_PROCESS,
    needs: [],
    command: authority.executable,
    args: ["enterprise", "serve"],
    env: authority.baseEnv,
    acknowledges: build === "eval",
    startTimeoutMs: 30_000,
    graceMs: STOP_GRACE_MS,
    async ready(_child, abort) {
      await waitHealthy(`${authority.controlUrl}/eval`, abort)
      if (abort.aborted) return
      authority.paused = false
      const health = await readHealth(authority)
      authority.health = health
      authority.boot = health.boot
      if (authority.joined && !authority.joinedDone) {
        authority.joinedDone = true
        await joinAll(authority, health)
      }
    },
  }
}

function recordSource(authority: Authority): RecordSource {
  return {
    records: [AUTHORITY_RECORDS, ANSWER_RECORDS],
    async rows(record) {
      if (record === ANSWER_RECORDS)
        return authority.answers.map((row) => ({ record, key: [row.seq], value: row }))
      if (record !== AUTHORITY_RECORDS) return []
      const refusals = authority.health?.refusals ?? []
      const { boot, enterprises } = await authorityRecords(authority)
      return enterprises.map((row) => ({
        record,
        key: [row.enterprise],
        value: { ...row, boot, refusals } satisfies AuthorityRow,
      }))
    },
  }
}

function secondOrgHandle(prepared: PreparedHarness): SecondOrg {
  const { url, ownerTokenFile } = prepared.gateway
  return {
    url,
    ownerTokenFile,
    async owner() {
      const { connectWindow } = await loadClient()
      return connectWindow({
        stage: "ci",
        url: `${url.replace(/^http/, "ws")}/connection`,
        role: "surface",
        surface: { kind: "panel", instance: SECOND_ORG_PROCESS },
        client: { id: SECOND_ORG_PROCESS, version: "0.1.0", platform: "node" },
        profile: "product",
        auth: { credential: readFileSync(ownerTokenFile, "utf8").trim() },
      })
    },
  }
}

export function enterprise(options: EnterpriseOptions = {}): HarnessVariant {
  const probe = gateway.local(options.local)
  return {
    name: "local",
    provides: [
      ...probe.provides,
      "enterprise.authority",
      ...(options.linked ? (["enterprise.link"] as const) : []),
    ],
    capabilities: probe.capabilities,
    async prepare(context: ProcessContext) {
      const host = options.host ?? process.env
      const executable = authorityExecutable(host, repoRoot)
      if (!existsSync(executable))
        throw new Error(`no enterprise authority at ${executable} (${AUTHORITY_BUILD})`)
      const linked = options.linked ?? false
      const authorityDir = join(dirname(context.controlDir), AUTHORITY_PROCESS)
      mkdirSync(authorityDir, { recursive: true, mode: 0o700 })
      const tlsDir = join(authorityDir, "tls")
      const orgNames = Array.from(
        { length: Math.max(linked ? 2 : 1, options.orgs ?? 2) },
        (_, index) => `org-${String.fromCharCode(97 + index)}`,
      )
      const bundle = writeMtlsBundle(tlsDir, orgNames, context.run, host.PATH ?? "")
      let wallClock = realWallMs
      let idp: HostedIdentityProvider | undefined
      let prepared: PreparedHarness | undefined
      let second: PreparedHarness | undefined
      try {
        idp = await startHostedOidc({
          provider: "oidc",
          organization: linked,
          timer: {
            ...realTimer(),
            now: () => wallClock(),
            wallNow: () => wallClock(),
          },
        })
        if (linked) {
          idp.member(FOUNDER_SUBJECT, "admin")
          idp.member("admin_a", "admin")
          idp.member("admin_b", "admin")
          idp.person("admin_a", { name: "Ada Acme" })
          idp.person("admin_b", { name: "Gil Globex" })
        }
        const fronts = (await options.fronts?.()) ?? []
        const firstOptions: LocalGatewayOptions = linked
          ? {
              ...options.local,
              native: true,
              skipOwnerProvision: true,
              environment: {
                ...idp.environment(),
                NESSA_ENTERPRISE_IDENTITY_DIR: join(tlsDir, orgNames[0]!),
                ...fronts[0]?.environment(),
                ...options.local?.environment,
              },
            }
          : (options.local ?? {})
        prepared = await gateway.local(firstOptions).prepare(context)
        if (options.secondOrg) {
          const secondOptions: LocalGatewayOptions = linked
            ? {
                instance: SECOND_ORG_PROCESS,
                directory: SECOND_ORG_PROCESS,
                process: SECOND_ORG_PROCESS,
                native: true,
                skipOwnerProvision: true,
                environment: {
                  ...idp.environment(),
                  NESSA_ENTERPRISE_IDENTITY_DIR: join(tlsDir, orgNames[1]!),
                  ...fronts[1]?.environment(),
                },
              }
            : {
                instance: SECOND_ORG_PROCESS,
                directory: SECOND_ORG_PROCESS,
                process: SECOND_ORG_PROCESS,
              }
          second = await gateway.local(secondOptions).prepare(context)
        }
        for (const [at, held] of [prepared, second].entries())
          if (held) fronts[at]?.forward(held.gateway.url)
        const orgList = orgNames.map((name) => {
          const pair = bundle.certs.get(name)
          if (pair === undefined) throw new Error(`missing client cert for ${name}`)
          return generateOrgKeys(name, pair.certPem, pair.keyPem)
        })
        const callPort = await freePort()
        const controlPort = await freePort()
        const origin = `https://127.0.0.1:${callPort}`
        const evalBoot = `boot-${context.worldId}`

        const baseEnv: Record<string, string> = {
          ...signedOutEnvironment(authorityDir, host),
          NESSA_STAGE: "ci",
          NESSA_DATA_DIR: authorityDir,
          NESSA_INSTANCE: AUTHORITY_PROCESS,
          NESSA_ENTERPRISE_IDENTITY_DIR: bundle.serverDir,
          NESSA_ENTERPRISE_LISTEN: `127.0.0.1:${callPort}`,
          NESSA_ENTERPRISE_PUBLIC_ORIGIN: origin,
          NESSA_ENTERPRISE_CLIENT_ROOTS: bundle.caPath,
          NESSA_ENTERPRISE_EVAL_LISTEN: `127.0.0.1:${controlPort}`,
          NESSA_ENTERPRISE_EVAL_BOOT: evalBoot,
          NESSA_EVAL_CONTROL: context.controlDir,
          NESSA_EVAL_PROCESS: AUTHORITY_PROCESS,
          ...(options.maxAgeMs === undefined
            ? {}
            : { NESSA_ENTERPRISE_MAX_AGE_MS: String(options.maxAgeMs) }),
        }

        const foundResult = context.run(
          executable,
          [
            "enterprise",
            "found",
            "--id",
            SERVED_ENTERPRISE,
            "--name",
            "Eval Enterprise",
            "--issuer",
            idp.issuer,
            "--client",
            HOSTED_OIDC_CLIENT,
            "--membership",
            "claim",
            "--founder-subject",
            FOUNDER_SUBJECT,
            ...orgList.flatMap((org) => ["--of-one", `${org.organization}=${org.key}`]),
          ],
          baseEnv,
        )
        if (foundResult.status !== 0)
          throw new Error(`nessa enterprise found failed: ${foundResult.stderr}`)
        const founded = JSON.parse(foundResult.stdout) as Record<string, unknown>
        const founder = text(founded, "founder")

        const joined = options.joined ?? true
        const initialInvites: PreparedInvite[] = []
        const initialAnswers: AnswerRow[] = []
        let seq = 0
        if (joined) {
          const expectedRoot = certSpkiSha256(bundle.caPem).toString("base64url")
          for (const org of orgList) {
            const inviteResult = context.run(
              executable,
              [
                "enterprise",
                "invite",
                "--enterprise",
                SERVED_ENTERPRISE,
                "--organization-name",
                org.organization,
              ],
              baseEnv,
            )
            if (inviteResult.status !== 0)
              throw new Error(
                `nessa enterprise invite ${org.organization} failed: ${inviteResult.stderr}`,
              )
            const invited = JSON.parse(inviteResult.stdout) as Record<string, unknown>
            const revision = field(invited, "revision")
            if (typeof revision !== "number")
              throw new Error(`invite returned no revision: ${inviteResult.stdout}`)
            const inviteRef = text(invited, "invite")
            const token = text(invited, "token")
            const decoded = decodeInviteToken(token)
            if (decoded.tlsRootSha256 !== expectedRoot)
              throw new Error("invite token TLS root hash does not match authority CA")
            initialInvites.push({
              organization: org.organization,
              invite: decoded.invite,
              token,
              revision,
              inviteRef,
            })
            seq += 1
            initialAnswers.push({
              seq,
              boot: evalBoot,
              method: "enterprise.admin",
              answer: { kind: "invited", revision, invite: inviteRef, token },
            })
          }
        }

        const authority: Authority = {
          executable,
          run: context.run,
          baseEnv,
          origin,
          callPort,
          controlUrl: `http://127.0.0.1:${controlPort}`,
          serverCaPem: bundle.caPem,
          orgs: new Map(orgList.map((org) => [org.organization, org])),
          orgList,
          founder,
          idp,
          initialInvites,
          joined,
          answers: initialAnswers,
          secondOrg: second === undefined ? undefined : secondOrgHandle(second),
          wallNow: () => wallClock(),
          bindWallClock: (fn) => {
            wallClock = fn
            authority.wallNow = fn
          },
          health: undefined,
          boot: evalBoot,
          seq,
          races: 0,
          paused: false,
          storeFlagSet: false,
          joinedDone: false,
        }
        authorities.set(context.controlDir, authority)
        const dispose = async () => {
          authorities.delete(context.controlDir)
          await Promise.allSettled([prepared?.dispose(), second?.dispose(), idp?.close()])
        }
        return {
          ...prepared,
          records: mergeRecordSources([prepared.records, recordSource(authority)]),
          processes: [
            ...prepared.processes,
            ...(second?.processes ?? []),
            authoritySpec(authority, context.build),
          ],
          dispose,
        }
      } catch (error) {
        await Promise.allSettled([prepared?.dispose(), second?.dispose(), idp?.close()])
        throw error
      }
    },
  }
}

export type EnterpriseHarness = {
  readonly enterprise: string
  readonly founder: string
  readonly maxAgeMs: number
  readonly orgs: readonly FixtureOrg[]
  readonly secondOrg: SecondOrg | undefined
  readonly idp: HostedIdentityProvider
  call(organization: string, method: string, params: unknown): Promise<Answer>
  replay(
    fromOrganization: string,
    overOrganization: string,
    method: string,
    params: unknown,
  ): Promise<Answer>
  admin(via: string, expectedRevision: number, change: unknown): Promise<Answer>
  view(
    organization: string,
    after?: { readonly revision: number; readonly issuedAtMs: number },
  ): Promise<Answer>
  publish(organization: string, revision: number): Promise<Answer>
  invite(
    organizationName: string,
    register?: {
      readonly organization: string
      readonly key: string
      readonly ofOne?: string
    },
  ): Promise<{
    readonly revision: number
    readonly invite: string
    readonly inviteId: string
    readonly token: string
  }>
  leave(organization: string): Promise<Answer>
  revision(): Promise<number>
  rows(): Promise<readonly EnterpriseRow[]>
  authorityAudit(): Promise<readonly AuthorityAuditRow[]>
  answers(): readonly AnswerRow[]
  authorityDown(): Promise<void>
  authorityUp(): Promise<void>
  restartAuthority(): Promise<void>
  storeUnavailable(on: boolean): Promise<void>
  issueStaleViews(): Promise<void>
  issueFreshViews(): Promise<void>
  rotateSigner(): Promise<RotationResult>
  race(via: string, writers: number, change: () => unknown): Promise<readonly Answer[]>
  calm(): Promise<void>
}

export function enterpriseOf(world: World): EnterpriseHarness {
  const authority = authorities.get(world.controlDir)
  if (authority === undefined || authority.health === undefined)
    throw new Error(
      "the world has no enterprise authority (use enterprise() as its gateway)",
    )
  authority.bindWallClock(() => world.clock.wallNow())
  const current = () => {
    if (authority.health === undefined) throw new Error("the authority has not started")
    return authority.health
  }
  const health = current()
  const harness: EnterpriseHarness = {
    enterprise: health.enterprise,
    founder: health.founder,
    maxAgeMs: health.maxAgeMs,
    orgs: health.orgs.map((org) => ({
      ...org,
      key: authority.orgs.get(org.organization)?.key ?? "",
    })),
    secondOrg: authority.secondOrg,
    idp: authority.idp,
    call: (organization, method, params) => send(authority, organization, method, params),
    replay: (fromOrganization, overOrganization, method, params) =>
      sendSigned(authority, fromOrganization, overOrganization, method, params, null),
    admin: (via, expectedRevision, change) =>
      sendAdmin(authority, via, expectedRevision, change),
    view: (organization, after) =>
      send(
        authority,
        organization,
        "enterprise.view",
        after === undefined
          ? { organization }
          : {
              organization,
              after: {
                enterprise: current().enterprise,
                revision: after.revision,
                issuedAtMs: after.issuedAtMs,
              },
            },
      ),
    publish: (organization, revision) =>
      send(authority, organization, "enterprise.publish", {
        publication: {
          organization,
          revision: revision + 1,
          policy: null,
          members: [current().founder],
          admins: [],
          teams: [],
          teamMembers: [],
          needs: [],
          keys: [orgOf(authority, organization).key],
          origin: null,
        },
      }),
    async invite(organizationName, register) {
      await world.faults.kill(AUTHORITY_PROCESS, "SIGTERM")
      let inviteResult
      try {
        if (register !== undefined) {
          const encodedKey = /^[0-9a-f]{64}$/i.test(register.key)
            ? Buffer.from(register.key, "hex").toString("base64url")
            : register.key
          const registerArgs = [
            "enterprise",
            "register-org",
            "--enterprise",
            current().enterprise,
            "--organization",
            register.organization,
            "--key",
            encodedKey,
            ...(register.ofOne === undefined ? [] : ["--of-one", register.ofOne]),
          ]
          const registerResult = authority.run(
            authority.executable,
            registerArgs,
            authority.baseEnv,
          )
          if (registerResult.status !== 0)
            throw new Error(
              `nessa enterprise register-org ${register.organization} failed: ${registerResult.stderr}`,
            )
        }
        inviteResult = authority.run(
          authority.executable,
          [
            "enterprise",
            "invite",
            "--enterprise",
            current().enterprise,
            "--organization-name",
            organizationName,
          ],
          authority.baseEnv,
        )
      } finally {
        await world.faults.restart(AUTHORITY_PROCESS)
        authority.paused = false
      }
      if (inviteResult.status !== 0)
        throw new Error(
          `nessa enterprise invite ${organizationName} failed: ${inviteResult.stderr}`,
        )
      const invited = JSON.parse(inviteResult.stdout) as Record<string, unknown>
      const revision = field(invited, "revision")
      if (typeof revision !== "number")
        throw new Error(`invite returned no revision: ${inviteResult.stdout}`)
      const inviteRef = text(invited, "invite")
      const token = text(invited, "token")
      const decoded = decodeInviteToken(token)
      const expectedRoot = certSpkiSha256(authority.serverCaPem).toString("base64url")
      if (decoded.tlsRootSha256 !== expectedRoot)
        throw new Error("invite token TLS root hash does not match authority CA")
      authority.seq += 1
      authority.answers.push({
        seq: authority.seq,
        boot: authority.boot ?? null,
        method: "enterprise.admin",
        answer: { kind: "invited", revision, invite: inviteRef, token },
      })
      return { revision, invite: inviteRef, inviteId: decoded.invite, token }
    },
    leave: (organization) =>
      send(authority, organization, "enterprise.leave", { organization }),
    async revision() {
      const row = servedRow(await authorityRows(authority), current().enterprise)
      return row.revision ?? 0
    },
    rows: () => authorityRows(authority),
    async authorityAudit() {
      return (await authorityRecords(authority)).authorityAudit
    },
    answers: () => authority.answers,
    async authorityDown() {
      await world.faults.pause(AUTHORITY_PROCESS)
      authority.paused = true
    },
    async authorityUp() {
      await world.faults.resume(AUTHORITY_PROCESS)
      authority.paused = false
    },
    async restartAuthority() {
      await world.faults.kill(AUTHORITY_PROCESS, "SIGTERM")
      await world.faults.restart(AUTHORITY_PROCESS)
      authority.paused = false
    },
    async storeUnavailable(on) {
      if (on) {
        await world.faults.flags.set([STORE_UNAVAILABLE_FLAG])
        authority.storeFlagSet = true
      } else {
        await world.faults.flags.clear()
        authority.storeFlagSet = false
      }
    },
    async issueStaleViews() {
      await world.clock.warp("wall", current().maxAgeMs + 1_000)
    },
    async issueFreshViews() {},
    async rotateSigner() {
      await world.faults.kill(AUTHORITY_PROCESS, "SIGTERM")
      const result = authority.run(authority.executable, ["enterprise", "rotate-key"], {
        ...authority.baseEnv,
        USER: "eval-operator",
      })
      await world.faults.restart(AUTHORITY_PROCESS)
      authority.paused = false
      if (result.status !== 0)
        throw new Error(`nessa enterprise rotate-key failed: ${result.stderr}`)
      return JSON.parse(result.stdout) as RotationResult
    },
    async race(via, writers, change) {
      const expectedRevision = await harness.revision()
      authority.races += 1
      const race = authority.races
      return Promise.all(
        Array.from({ length: writers }, () =>
          sendAdmin(authority, via, expectedRevision, change(), race),
        ),
      )
    },
    async calm() {
      if (authority.paused) await harness.authorityUp()
      if (authority.storeFlagSet) await harness.storeUnavailable(false)
    },
  }
  return harness
}

function rowsOf<T>(snapshot: RecordSnapshot, record: string): readonly T[] {
  const rows = Object.hasOwn(snapshot, record) ? (snapshot[record] ?? []) : []
  return rows.map((row) => row.value as T)
}

function withRows(
  snapshot: RecordSnapshot,
  record: string,
  rows: readonly RecordRow[],
): RecordSnapshot {
  return { ...snapshot, [record]: rows }
}

export type AnswerTally = {
  readonly committedSeen: number
  readonly refusedSeen: number
  readonly unknown: number
  readonly committedAudit: number
  readonly refusedAudit: number
}

export function tally(snapshot: RecordSnapshot): AnswerTally {
  const enterprises = rowsOf<AuthorityRow>(snapshot, AUTHORITY_RECORDS)
  const boot = enterprises[0]?.boot
  const refusals = new Set(enterprises[0]?.refusals ?? [])
  const audit = enterprises.filter((row) => row.boot === boot).flatMap((row) => row.audit)
  const answers = rowsOf<AnswerRow>(snapshot, ANSWER_RECORDS)
  const answered = answers.filter((row) => row.boot !== null && row.boot === boot)
  return {
    committedSeen: answered.filter(
      (row) => row.answer.kind === "committed" || row.answer.kind === "invited",
    ).length,
    refusedSeen: answered.filter(
      (row) =>
        row.method !== "enterprise.view" &&
        row.answer.kind === "error" &&
        refusals.has(row.answer.code),
    ).length,
    unknown:
      answers.filter(
        (row) =>
          row.boot === null && row.lostIn === boot && row.method !== "enterprise.view",
      ).length + answered.filter((row) => row.answer.kind === "bound").length,
    committedAudit: audit.filter((entry) => entry.outcome === "committed").length,
    refusedAudit: audit.filter((entry) => entry.outcome === "refused").length,
  }
}

const PLANTED_BOOT = "planted"

const plantedAnswer = (seq: number, answer: Answer): RecordRow => ({
  record: ANSWER_RECORDS,
  key: [seq],
  value: { seq, boot: PLANTED_BOOT, method: "planted", answer } satisfies AnswerRow,
})

const plantedEnterprise = (row: AuthorityRow): RecordRow => ({
  record: AUTHORITY_RECORDS,
  key: [row.enterprise],
  value: row,
})

const EMPTY_PLANT: AuthorityRow = {
  enterprise: "ent-planted",
  revision: 1,
  orgs: [],
  audit: [{ outcome: "founded", revision: 1 }],
  boot: PLANTED_BOOT,
  refusals: ["not_allowed"],
}

export const answersMatchAudit: Invariant = {
  name: "answers-match-audit",
  rule: "ENTCHAOS-002",
  records: [AUTHORITY_RECORDS, ANSWER_RECORDS],
  faults: ["restart"],
  control: {
    name: "a commit the authority reported left no audit entry",
    plant: (snapshot) =>
      withRows(
        withRows(snapshot, AUTHORITY_RECORDS, [plantedEnterprise(EMPTY_PLANT)]),
        ANSWER_RECORDS,
        [plantedAnswer(1, { kind: "committed", revision: 2 })],
      ),
  },
  check(snapshot) {
    const seen = tally(snapshot)
    if (seen.committedAudit < seen.committedSeen)
      return {
        holds: false,
        why: `${seen.committedSeen} commits were answered but the audit holds ${seen.committedAudit}`,
      }
    if (seen.committedAudit > seen.committedSeen + seen.unknown)
      return {
        holds: false,
        why: `the audit holds ${seen.committedAudit} commits, more than the ${seen.committedSeen} answered plus ${seen.unknown} unanswered`,
      }
    if (
      seen.refusedAudit < seen.refusedSeen ||
      seen.refusedAudit > seen.refusedSeen + seen.unknown
    )
      return {
        holds: false,
        why: `${seen.refusedSeen} refusals were answered (${seen.unknown} unanswered) but the audit holds ${seen.refusedAudit}`,
      }
    if (
      seen.committedAudit + seen.refusedAudit >
      seen.committedSeen + seen.refusedSeen + seen.unknown
    )
      return {
        holds: false,
        why: `the audit holds ${seen.committedAudit + seen.refusedAudit} outcomes, more than the ${seen.committedSeen + seen.refusedSeen} answered plus ${seen.unknown} unanswered`,
      }
    return { holds: true }
  },
}

export const oneWinnerPerRevision: Invariant = {
  name: "one-winner-per-revision",
  rule: "ENTCHAOS-002",
  records: [ANSWER_RECORDS],
  faults: ["restart"],
  control: {
    name: "two writers racing one revision both committed",
    plant: (snapshot) =>
      withRows(
        snapshot,
        ANSWER_RECORDS,
        [
          { ...plantedAnswer(1, { kind: "committed", revision: 2 }) },
          { ...plantedAnswer(2, { kind: "committed", revision: 2 }) },
        ].map((row) => ({ ...row, value: { ...(row.value as AnswerRow), race: 1 } })),
      ),
  },
  check(snapshot) {
    const winners = new Map<string, number>()
    for (const row of rowsOf<AnswerRow>(snapshot, ANSWER_RECORDS)) {
      if (
        row.race === undefined ||
        (row.answer.kind !== "committed" && row.answer.kind !== "invited")
      )
        continue
      const key = `${row.boot ?? "unanswered"}/${row.race}`
      const count = (winners.get(key) ?? 0) + 1
      if (count > 1)
        return {
          holds: false,
          why: `race ${row.race} had ${count} writers commit one revision`,
        }
      winners.set(key, count)
    }
    return { holds: true }
  },
}

export const revisionIsCommitCount: Invariant = {
  name: "revision-is-commit-count",
  rule: "ENTCHAOS-002",
  records: [AUTHORITY_RECORDS],
  faults: ["restart"],
  control: {
    name: "an enterprise's revision moved without an audit entry",
    plant: (snapshot) =>
      withRows(snapshot, AUTHORITY_RECORDS, [
        plantedEnterprise({ ...EMPTY_PLANT, revision: 3 }),
      ]),
  },
  check(snapshot) {
    for (const row of rowsOf<AuthorityRow>(snapshot, AUTHORITY_RECORDS)) {
      if (row.revision === null) continue
      const committed = row.audit.filter((entry) => entry.outcome === "committed")
      const commits = committed.length
      const skipped = committed.findIndex((entry, index) => entry.revision !== index + 2)
      if (skipped !== -1)
        return {
          holds: false,
          why: `${row.enterprise}'s commit ${skipped + 1} is at revision ${committed[skipped]?.revision}, not ${skipped + 2}`,
        }
      if (row.revision !== 1 + commits)
        return {
          holds: false,
          why: `${row.enterprise} is at revision ${row.revision} with ${commits} commits in its audit`,
        }
    }
    return { holds: true }
  },
}

export const committedRevisionsInAudit: Invariant = {
  name: "committed-revisions-in-audit",
  rule: "ENTCHAOS-002",
  records: [AUTHORITY_RECORDS, ANSWER_RECORDS],
  faults: ["restart"],
  control: {
    name: "the authority answered a commit at a revision its audit never reached",
    plant: (snapshot) =>
      withRows(
        withRows(snapshot, AUTHORITY_RECORDS, [
          plantedEnterprise({
            ...EMPTY_PLANT,
            revision: 2,
            audit: [...EMPTY_PLANT.audit, { outcome: "committed", revision: 2 }],
          }),
        ]),
        ANSWER_RECORDS,
        [plantedAnswer(1, { kind: "committed", revision: 999 })],
      ),
  },
  check(snapshot) {
    const enterprises = rowsOf<AuthorityRow>(snapshot, AUTHORITY_RECORDS)
    const boot = enterprises[0]?.boot
    const audited = new Map<number, number>()
    for (const entry of enterprises
      .filter((row) => row.boot === boot)
      .flatMap((row) => row.audit)) {
      if (entry.outcome !== "committed" || entry.revision === undefined) continue
      audited.set(entry.revision, (audited.get(entry.revision) ?? 0) + 1)
    }
    for (const row of rowsOf<AnswerRow>(snapshot, ANSWER_RECORDS)) {
      if (
        row.boot === null ||
        row.boot !== boot ||
        (row.answer.kind !== "committed" && row.answer.kind !== "invited")
      )
        continue
      const left = audited.get(row.answer.revision) ?? 0
      if (left === 0)
        return {
          holds: false,
          why: `call ${row.seq} was answered committed at revision ${row.answer.revision}, and no audit commit at that revision is left to match it`,
        }
      audited.set(row.answer.revision, left - 1)
    }
    return { holds: true }
  },
}

export const authorityStepInvariants: readonly Invariant[] = [
  answersMatchAudit,
  committedRevisionsInAudit,
  revisionIsCommitCount,
]

export const authorityEndInvariants: readonly Invariant[] = [oneWinnerPerRevision]

const publications = new WeakMap<World, Map<string, number>>()

function nextPublication(world: World, organization: string): number {
  let kept = publications.get(world)
  if (kept === undefined) {
    kept = new Map()
    publications.set(world, kept)
  }
  const next = (kept.get(organization) ?? 0) + 1
  kept.set(organization, next)
  return next
}

type AuthorityFault = (
  harness: EnterpriseHarness,
  world: World,
  random: Random,
) => Promise<void>

async function publishNext(harness: EnterpriseHarness, world: World, random: Random) {
  const organization = random.pick(harness.orgs).organization
  await harness.publish(organization, nextPublication(world, organization))
}

function raceInvites(
  harness: EnterpriseHarness,
  world: World,
  random: Random,
  writers: number,
) {
  const via = random.pick(harness.orgs).organization
  return harness.race(via, writers, () => ({
    kind: "invite",
    organizationName: `race-${random.int(1_000_000)}`,
    expiresAtMs: world.clock.wallNow() + INVITE_LIFETIME_MS,
  }))
}

const AUTHORITY_FAULTS: readonly AuthorityFault[] = [
  async (harness, world, random) => {
    await harness.authorityDown()
    try {
      await publishNext(harness, world, random)
    } finally {
      await harness.authorityUp()
    }
  },
  async (harness, world, random) => {
    await harness.storeUnavailable(true)
    try {
      await raceInvites(harness, world, random, 2)
    } finally {
      await harness.storeUnavailable(false)
    }
  },
  async (harness, world, random) => {
    const org = random.pick(harness.orgs).organization
    const held = await harness.view(org)
    if (held.kind !== "view") return
    const revision = held.view.revision
    const issuedAtMs = held.view.issuedAtMs
    if (typeof revision !== "number" || typeof issuedAtMs !== "number") return
    await world.clock.warp("wall", Math.floor(harness.maxAgeMs / 2) + 1_000)
    const fresh = await harness.view(org, { revision, issuedAtMs })
    if (fresh.kind !== "view")
      throw new Error(
        `expected a fresh view after warping past half max age, got ${JSON.stringify(fresh)}`,
      )
    const nextIssued = fresh.view.issuedAtMs
    if (typeof nextIssued !== "number" || nextIssued <= issuedAtMs)
      throw new Error(
        `fresh view after warp did not advance issuedAtMs (${String(nextIssued)} <= ${issuedAtMs})`,
      )
  },
  async (harness) => {
    await harness.restartAuthority()
  },
]

export const authorityActions: readonly Action[] = [
  {
    name: "enterprise-writers-race",
    async run(context, random) {
      await raceInvites(
        enterpriseOf(context.world),
        context.world,
        random,
        2 + random.int(2),
      )
    },
  },
  {
    name: "enterprise-org-call",
    async run(context, random) {
      const harness = enterpriseOf(context.world)
      if (random.next() < 0.5) await publishNext(harness, context.world, random)
      else await harness.view(random.pick(harness.orgs).organization)
    },
  },
  {
    name: "enterprise-authority-fault",
    async run(context, random) {
      await random.pick(AUTHORITY_FAULTS)(
        enterpriseOf(context.world),
        context.world,
        random,
      )
    },
  },
]

export async function settleAuthority(context: CheckContext): Promise<void> {
  await enterpriseOf(context.world).calm()
}
