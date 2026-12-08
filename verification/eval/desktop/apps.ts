import { randomUUID } from "node:crypto"
import { existsSync, readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import type { PersonClient, World } from "../src/api.ts"
import { gateway, mock, nessaClient } from "../src/index.ts"
import { namespaceOf } from "./namespace.ts"

export const AGENT = "claude"

export type AuditRecord = Readonly<Record<string, unknown>>

function records(dir: string): readonly AuditRecord[] {
  return (existsSync(dir) ? readdirSync(dir) : []).map(
    (name) => JSON.parse(readFileSync(join(dir, name), "utf8")) as AuditRecord,
  )
}

export function appsAudit(world: World): readonly AuditRecord[] {
  return records(
    join(namespaceOf(world.server.directory), "conversations", "audit", "apps"),
  )
}

export function sessionJournal(world: World): readonly AuditRecord[] {
  return records(
    join(namespaceOf(world.server.directory), "conversations", "audit", "sessions"),
  )
}

export function audited(
  world: World,
  appId: string,
  kind: string,
  phase: string,
): boolean {
  return appsAudit(world).some(
    (record) => record.kind === kind && record.appId === appId && record.phase === phase,
  )
}

export function journaled(
  world: World,
  principalId: string,
  event: string,
): readonly AuditRecord[] {
  return sessionJournal(world).filter(
    (record) =>
      record.kind === "session" &&
      record.sessionKind === "app" &&
      record.principalId === principalId &&
      record.event === event,
  )
}

export async function install(
  owner: PersonClient,
  appId: string,
  capabilities: readonly string[],
): Promise<{ readonly requestedCapabilities: readonly string[] }> {
  const made = await owner.apps.starter(appId, "1.0.0")
  const manifest = JSON.parse(Buffer.from(made.package.manifest, "base64").toString())
  manifest.requestedCapabilities = capabilities
  const pkg = {
    ...made.package,
    manifest: Buffer.from(JSON.stringify(manifest)).toString("base64"),
  }
  const review = await owner.apps.review(pkg)
  await owner.apps.install(pkg, review.digest, randomUUID())
  return review
}

export async function connectApp(
  world: World,
  credential: string,
): Promise<PersonClient> {
  const gateway = world.gateway
  if (gateway === undefined) throw new Error("an app connects to the world's gateway")
  const { NessaClient } = await nessaClient()
  const instance = `app-${randomUUID()}`
  return NessaClient.connect({
    stage: "ci",
    url: gateway.url.replace(/^http/, "ws"),
    role: "surface",
    surface: { kind: "panel", instance },
    client: { id: instance, version: "0.1.0", platform: "node" },
    profile: "product",
    auth: { credential },
  })
}

export const FULL = ["send", "stop", "list", "read", "create"] as const

export async function installedApp(
  world: World,
  owner: PersonClient,
  appId: string,
  capabilities: readonly string[] = FULL,
): Promise<{
  readonly app: PersonClient
  readonly credential: string
  readonly principal: string
}> {
  await install(owner, appId, capabilities)
  const issued = await owner.apps.issueCredential(appId, randomUUID())
  const app = await connectApp(world, issued.credential)
  return { app, credential: issued.credential, principal: app.productSession.principalId }
}

export function appWorld() {
  return {
    gateway: gateway.local(),
    agents: { [AGENT]: mock.claude() },
  }
}

export const LONG_TURN = { steps: [{ do: "wait-cancel" }] }

export async function activity(owner: PersonClient, appId: string) {
  return (await owner.apps.installed()).find((each) => each.appId === appId)
}
