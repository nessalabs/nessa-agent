import { createHash } from "node:crypto"
import { existsSync, readFileSync } from "node:fs"
import type {
  Action,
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
import { NotReachedError } from "./api.ts"
import { repoRoot } from "./capabilities.ts"
import {
  AUTHORITY_BUILD,
  authorityExecutable,
  freePort,
  type HostEnvironment,
  STOP_GRACE_MS,
} from "./gateway-env.ts"
import { waitHealthy } from "./gateway-health.ts"
import { gateway, type LocalGatewayOptions } from "./gateway.ts"
import { loadClient } from "./person.ts"
import { mergeRecordSources } from "./records.ts"
import { realTimer } from "./time.ts"

export const AUTHORITY_PROCESS = "enterprise-authority"
export const SECOND_ORG_PROCESS = "second-org"
export const AUTHORITY_RECORDS = "enterprise.authority"
export const ANSWER_RECORDS = "enterprise.answers"
export const EVAL_ISSUER = "https://sign-in.eval.example"
export const EVAL_CLIENT = "nessa-eval"
export const SERVED_ENTERPRISE = "ent-eval"
export const CALL_TIMEOUT_MS = 5_000
export const PAUSED_CALL_TIMEOUT_MS = 400
export const INVITE_LIFETIME_MS = 86_400_000

const ACTOR_HEADER = "x-nessa-eval-actor"
const STAND_IN_PROOF = {
  statement: "stand-in",
  nonce: Buffer.alloc(16).toString("base64url"),
}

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
  readonly refusal?: string
  readonly invite?: string | null
}

export type EnterpriseRow = {
  readonly enterprise: string
  readonly revision: number | null
  readonly orgs: readonly { readonly organization: string; readonly state: string }[]
  readonly audit: readonly AuditRow[]
}

export type AuthorityRow = EnterpriseRow & {
  readonly boot: string
  readonly refusals: readonly string[]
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

export type EnterpriseOptions = {
  readonly orgs?: number
  readonly joined?: boolean
  readonly secondOrg?: boolean
  readonly maxAgeMs?: number
  readonly local?: LocalGatewayOptions
  readonly host?: HostEnvironment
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
  readonly callUrl: string
  readonly controlUrl: string
  readonly keys: ReadonlyMap<string, string>
  readonly joined: boolean
  readonly answers: AnswerRow[]
  readonly secondOrg: SecondOrg | undefined
  health: Health | undefined
  boot: string | undefined
  seq: number
  races: number
  paused: boolean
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

function wallMs(): number {
  const wallNow = realTimer().wallNow
  if (wallNow === undefined) throw new Error("the real timer has no wall clock")
  return wallNow()
}

function keyOf(index: number): string {
  return Buffer.alloc(32, index + 1).toString("base64url")
}

function seedOf(worldId: string): number {
  return createHash("sha256").update(worldId).digest().readUInt32BE(0)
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

const BOOT_HEADER = "x-nessa-eval-boot"

class FrameRefused extends Error {}

async function send(
  authority: Authority,
  organization: string,
  method: string,
  params: unknown,
  race?: number,
): Promise<Answer> {
  authority.seq += 1
  const seq = authority.seq
  const timeout = authority.paused ? PAUSED_CALL_TIMEOUT_MS : CALL_TIMEOUT_MS
  const lostIn = authority.boot
  let boot: string | null = null
  let answer: Answer
  let failure: unknown
  try {
    const response = await fetch(`${authority.callUrl}/call`, {
      method: "POST",
      headers: {
        "content-type": "application/json",
        [ACTOR_HEADER]: `organization:${organization}`,
      },
      body: JSON.stringify({ id: String(seq), method, params, proof: STAND_IN_PROOF }),
      signal: AbortSignal.timeout(timeout),
    })
    const body = await response.text()
    if (!response.ok)
      throw new FrameRefused(
        `the authority refused the frame (${response.status}): ${body}`,
      )
    let frame: unknown
    try {
      frame = JSON.parse(body)
    } catch (error) {
      throw new MalformedAnswer(
        `the authority sent a frame that is not JSON: ${String(error)}`,
      )
    }
    answer = readAnswer(frame)
    boot = response.headers.get(BOOT_HEADER)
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

async function readHealth(authority: Authority): Promise<Health> {
  const health = await control(authority, "/eval/health")
  const orgs = field(health, "orgs")
  if (!Array.isArray(orgs)) throw new Error("the authority listed no organizations")
  const refusals = field(health, "refusals")
  if (!Array.isArray(refusals) || !refusals.every((code) => typeof code === "string"))
    throw new Error("the authority listed no refusal codes")
  const maxAgeMs = field(health, "maxAgeMs")
  if (typeof maxAgeMs !== "number") throw new Error("the authority sent no maxAgeMs")
  return {
    boot: text(health, "boot"),
    enterprise: text(health, "enterprise"),
    founder: text(health, "founder"),
    refusals: refusals as string[],
    maxAgeMs,
    orgs: orgs.map((org: unknown) => ({
      organization: text(org, "organization"),
      ofOne: text(org, "ofOne"),
    })),
  }
}

async function authorityRecords(
  authority: Authority,
): Promise<{ readonly boot: string; readonly enterprises: readonly EnterpriseRow[] }> {
  const records = await control(authority, "/eval/records")
  const listed = field(records, "enterprises")
  if (!Array.isArray(listed)) throw new Error("the authority sent no enterprises")
  return { boot: text(records, "boot"), enterprises: listed as readonly EnterpriseRow[] }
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

function inviteAt(row: EnterpriseRow, revision: number): string {
  const invite = row.audit.find(
    (entry) => entry.outcome === "committed" && entry.revision === revision,
  )?.invite
  if (typeof invite !== "string")
    throw new Error(`the invite committed at revision ${revision} left no audit entry`)
  return invite
}

function committed(answer: Answer, what: string): number {
  if (answer.kind !== "committed" && answer.kind !== "invited")
    throw new Error(`${what}: the authority answered ${JSON.stringify(answer)}`)
  return answer.revision
}

async function invite(authority: Authority, health: Health, via: string, name: string) {
  const row = servedRow(await authorityRows(authority), health.enterprise)
  const revision = committed(
    await send(authority, via, "enterprise.admin", {
      session: health.founder,
      expectedRevision: row.revision,
      change: {
        kind: "invite",
        organizationName: name,
        expiresAtMs: wallMs() + INVITE_LIFETIME_MS,
      },
    }),
    `invite ${name}`,
  )
  return inviteAt(servedRow(await authorityRows(authority), health.enterprise), revision)
}

async function joinAll(authority: Authority, health: Health): Promise<void> {
  for (const org of health.orgs) {
    const id = await invite(authority, health, org.organization, org.organization)
    committed(
      await send(authority, org.organization, "enterprise.join", {
        acceptance: {
          invite: id,
          enterprise: health.enterprise,
          organization: org.organization,
          currentEnterprise: org.ofOne,
          keys: [authority.keys.get(org.organization)],
          origin: null,
          people: [],
        },
      }),
      `join ${org.organization}`,
    )
  }
}

function authoritySpec(
  authority: Authority,
  executable: string,
  args: readonly string[],
): ProcessSpec {
  return {
    name: AUTHORITY_PROCESS,
    needs: [],
    command: executable,
    args,
    env: {},
    startTimeoutMs: 30_000,
    graceMs: STOP_GRACE_MS,
    async ready(_child, abort) {
      await waitHealthy(`${authority.controlUrl}/eval`, abort)
      if (abort.aborted) return
      authority.paused = false
      const health = await readHealth(authority)
      authority.health = health
      authority.boot = health.boot
      if (authority.joined) await joinAll(authority, health)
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
      const { NessaClient } = await loadClient()
      return NessaClient.connect({
        stage: "ci",
        url: `${url.replace(/^http/, "ws")}/session`,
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
  const first = gateway.local(options.local)
  return {
    name: "local",
    provides: [...first.provides, "enterprise.authority"],
    capabilities: first.capabilities,
    async prepare(context: ProcessContext) {
      const host = options.host ?? process.env
      const executable = authorityExecutable(host, repoRoot)
      if (!existsSync(executable))
        throw new Error(`no enterprise authority at ${executable} (${AUTHORITY_BUILD})`)
      const prepared = await first.prepare(context)
      let second: PreparedHarness | undefined
      try {
        if (options.secondOrg)
          second = await gateway
            .local({
              instance: SECOND_ORG_PROCESS,
              directory: SECOND_ORG_PROCESS,
              process: SECOND_ORG_PROCESS,
            })
            .prepare({ ...context, agents: [] })
        const callPort = await freePort()
        const controlPort = await freePort()
        const orgs = Array.from({ length: options.orgs ?? 2 }, (_, index) => ({
          organization: `org-${String.fromCharCode(97 + index)}`,
          key: keyOf(index),
        }))
        const authority: Authority = {
          callUrl: `http://127.0.0.1:${callPort}`,
          controlUrl: `http://127.0.0.1:${controlPort}`,
          keys: new Map(orgs.map((org) => [org.organization, org.key])),
          joined: options.joined ?? true,
          answers: [],
          secondOrg: second === undefined ? undefined : secondOrgHandle(second),
          health: undefined,
          boot: undefined,
          seq: 0,
          races: 0,
          paused: false,
        }
        const args = [
          "--call-port",
          String(callPort),
          "--control-port",
          String(controlPort),
          "--seed",
          String(seedOf(context.worldId)),
          "--enterprise",
          SERVED_ENTERPRISE,
          "--founder-subject",
          "founder",
          "--issuer",
          EVAL_ISSUER,
          "--client",
          EVAL_CLIENT,
          ...(options.maxAgeMs === undefined
            ? []
            : ["--max-age-ms", String(options.maxAgeMs)]),
          ...orgs.flatMap((org) => ["--org", `${org.organization}=${org.key}`]),
        ]
        authorities.set(context.controlDir, authority)
        const dispose = async () => {
          authorities.delete(context.controlDir)
          await Promise.allSettled([prepared.dispose(), second?.dispose()])
        }
        return {
          ...prepared,
          records: mergeRecordSources([prepared.records, recordSource(authority)]),
          processes: [
            ...prepared.processes,
            ...(second?.processes ?? []),
            authoritySpec(authority, executable, args),
          ],
          dispose,
        }
      } catch (error) {
        await Promise.allSettled([prepared.dispose(), second?.dispose()])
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
  call(organization: string, method: string, params: unknown): Promise<Answer>
  admin(via: string, expectedRevision: number, change: unknown): Promise<Answer>
  view(organization: string): Promise<Answer>
  publish(organization: string, revision: number): Promise<Answer>
  revision(): Promise<number>
  rows(): Promise<readonly EnterpriseRow[]>
  answers(): readonly AnswerRow[]
  authorityDown(): Promise<void>
  authorityUp(): Promise<void>
  storeUnavailable(on: boolean): Promise<void>
  issueStaleViews(): Promise<void>
  issueFreshViews(): Promise<void>
  rotateSigner(): Promise<never>
  race(via: string, writers: number, change: () => unknown): Promise<readonly Answer[]>
  calm(): Promise<void>
}

export function enterpriseOf(world: World): EnterpriseHarness {
  const authority = authorities.get(world.controlDir)
  if (authority === undefined || authority.health === undefined)
    throw new Error(
      "the world has no enterprise authority (use enterprise() as its gateway)",
    )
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
      key: authority.keys.get(org.organization) ?? "",
    })),
    secondOrg: authority.secondOrg,
    call: (organization, method, params) => send(authority, organization, method, params),
    admin: (via, expectedRevision, change) =>
      send(authority, via, "enterprise.admin", {
        session: current().founder,
        expectedRevision,
        change,
      }),
    view: (organization) =>
      send(authority, organization, "enterprise.view", { organization }),
    publish: (organization, revision) =>
      send(authority, organization, "enterprise.publish", {
        publication: {
          organization,
          revision,
          policy: null,
          members: [],
          admins: [],
          teams: [],
          teamMembers: [],
          needs: [],
          keys: [authority.keys.get(organization)],
          origin: null,
        },
      }),
    async revision() {
      const row = servedRow(await authorityRows(authority), current().enterprise)
      return row.revision ?? 0
    },
    rows: () => authorityRows(authority),
    answers: () => authority.answers,
    async authorityDown() {
      await world.faults.pause(AUTHORITY_PROCESS)
      authority.paused = true
    },
    async authorityUp() {
      await world.faults.resume(AUTHORITY_PROCESS)
      authority.paused = false
    },
    async storeUnavailable(on) {
      await control(authority, "/eval/faults", { unavailable: on })
    },
    async issueStaleViews() {
      await control(authority, "/eval/faults", { viewAgeMs: current().maxAgeMs + 1_000 })
    },
    async issueFreshViews() {
      await control(authority, "/eval/faults", { viewAgeMs: 0 })
    },
    async rotateSigner() {
      throw new NotReachedError(
        ["enterprise.signer"],
        "the stand-in authority signs nothing until E1's EnterpriseSigner",
      )
    },
    async race(via, writers, change) {
      const expectedRevision = await harness.revision()
      authority.races += 1
      const race = authority.races
      return Promise.all(
        Array.from({ length: writers }, () =>
          send(
            authority,
            via,
            "enterprise.admin",
            { session: current().founder, expectedRevision, change: change() },
            race,
          ),
        ),
      )
    },
    async calm() {
      if (authority.paused) await harness.authorityUp()
      await control(authority, "/eval/faults", { unavailable: false, viewAgeMs: 0 })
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
  refusals: ["forbidden"],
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

function raceInvites(harness: EnterpriseHarness, random: Random, writers: number) {
  const via = random.pick(harness.orgs).organization
  return harness.race(via, writers, () => ({
    kind: "invite",
    organizationName: `race-${random.int(1_000_000)}`,
    expiresAtMs: wallMs() + INVITE_LIFETIME_MS,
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
  async (harness, _world, random) => {
    await harness.storeUnavailable(true)
    try {
      await raceInvites(harness, random, 2)
    } finally {
      await harness.storeUnavailable(false)
    }
  },
  async (harness, _world, random) => {
    await harness.issueStaleViews()
    try {
      const answer = await harness.view(random.pick(harness.orgs).organization)
      const issued = answer.kind === "view" ? answer.view.issuedAtMs : undefined
      if (typeof issued !== "number")
        throw new Error(
          `a stale view was asked for but the authority answered ${JSON.stringify(answer)}`,
        )
      if (wallMs() - issued <= harness.maxAgeMs)
        throw new Error(`a stale view was issued only ${wallMs() - issued} ms ago`)
    } finally {
      await harness.issueFreshViews()
    }
  },
]

export const authorityActions: readonly Action[] = [
  {
    name: "enterprise-writers-race",
    async run(context, random) {
      await raceInvites(enterpriseOf(context.world), random, 2 + random.int(2))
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
