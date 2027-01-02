import { createHash, randomUUID } from "node:crypto"
import type { Page } from "playwright"
import type { PersonClient, World } from "../src/api.ts"
import { gateway, mock, waitFor } from "../src/index.ts"
import { connectPerson } from "../src/person.ts"
import {
  APPS_AUDIT,
  auditRecords,
  SESSION_JOURNAL,
  type AuditRecord,
} from "./records/audit.ts"
import { reloadSettled } from "./pages/reload.ts"
import { openedPackage, sendText, sentPackage } from "../src/client-steps.ts"

export const AGENT = "claude"

export async function audited(
  world: World,
  appId: string,
  kind: string,
  phase: string,
): Promise<boolean> {
  return (await world.records.read<AuditRecord>(APPS_AUDIT)).some(
    ({ value }) => value.kind === kind && value.appId === appId && value.phase === phase,
  )
}

export async function journaled(
  world: World,
  principalId: string,
  event: string,
): Promise<readonly AuditRecord[]> {
  return (await world.records.read<AuditRecord>(SESSION_JOURNAL))
    .map(({ value }) => value)
    .filter(
      (value) =>
        value.kind === "session" &&
        value.sessionKind === "app" &&
        value.principalId === principalId &&
        value.event === event,
    )
}

export async function install(
  owner: PersonClient,
  appId: string,
  capabilities: readonly string[],
): Promise<{ readonly requestedCapabilities: readonly string[] }> {
  return installPackage(owner, appId, (manifest) => ({
    ...manifest,
    requestedCapabilities: capabilities,
  }))
}

export async function installPackage(
  owner: PersonClient,
  appId: string,
  change: (manifest: Record<string, unknown>) => Record<string, unknown>,
  runtime?: "node",
): Promise<{ readonly requestedCapabilities: readonly string[] }> {
  const { package: pkg, review } = await changedStarter(
    owner,
    appId,
    "1.0.0",
    change,
    runtime,
  )
  await owner.plugins.install(
    {
      transfer: await sentPackage(owner, pkg),
      reviewedDigest: review.digest,
      turnedOff: [],
    },
    { requestId: randomUUID() },
  )
  return review
}

export async function changedStarter(
  owner: PersonClient,
  appId: string,
  version: string,
  change: (manifest: Record<string, unknown>) => Record<string, unknown>,
  runtime?: "node",
) {
  const made =
    runtime === undefined
      ? await openedPackage(
          owner,
          owner.plugins.createStarter({ pluginId: appId, packageVersion: version }),
        )
      : await openedPackage(
          owner,
          owner.plugins.createStarter({
            pluginId: appId,
            packageVersion: version,
            server: runtime,
          }),
        )
  const manifest = change(
    JSON.parse(Buffer.from(made.package.manifest, "base64").toString()),
  )
  const pkg = {
    ...made.package,
    manifest: Buffer.from(JSON.stringify(manifest)).toString("base64"),
  }
  return {
    package: pkg,
    review: await owner.plugins.review({ transfer: await sentPackage(owner, pkg) }),
  }
}

export async function connectApp(
  world: World,
  credential: string,
  reconnect?: { readonly maxAttempts?: number },
): Promise<PersonClient> {
  const gateway = world.gateway
  if (gateway === undefined) throw new Error("an app connects to the world's gateway")
  return connectPerson(gateway, `app-${randomUUID()}`, credential, "panel", reconnect)
}

export const FULL = ["sessions.change", "sessions.read"] as const

export async function installedApp(
  world: World,
  owner: PersonClient,
  appId: string,
  capabilities: readonly string[] = FULL,
  reconnect?: { readonly maxAttempts?: number },
): Promise<{
  readonly app: PersonClient
  readonly credential: string
  readonly principal: string
}> {
  await install(owner, appId, capabilities)
  const issued = await owner.plugins.issueCredential(
    { pluginId: appId },
    { requestId: randomUUID() },
  )
  const app = await connectApp(world, issued.credential, reconnect)
  return { app, credential: issued.credential, principal: app.productSession.principalId }
}

export async function openPagePlugin(
  owner: PersonClient,
  page: Page,
  plugin: {
    readonly appId: string
    readonly title: string
    readonly html: string
    readonly rights: readonly string[]
    readonly views?: readonly object[]
  },
) {
  const { appId, title, html, rights, views = [] } = plugin
  const manifest = {
    schemaVersion: 1,
    appId,
    packageVersion: "1.0.0",
    entrypoint: "index.html",
    icon: null,
    requestedCapabilities: rights,
    views: [{ id: "home", title, places: ["sidebar"] }, ...views],
    assets: [
      {
        path: "index.html",
        sizeBytes: Buffer.byteLength(html),
        sha256: createHash("sha256").update(html).digest("hex"),
      },
    ],
  }
  const pkg = {
    manifest: Buffer.from(JSON.stringify(manifest)).toString("base64"),
    assets: [{ path: "index.html", bytes: Buffer.from(html).toString("base64") }],
  }
  const review = await owner.plugins.review({
    transfer: await sentPackage(owner, pkg),
  })
  await owner.plugins.install(
    {
      transfer: await sentPackage(owner, pkg),
      reviewedDigest: review.digest,
      turnedOff: [],
    },
    { requestId: randomUUID() },
  )
  await owner.plugins.setPinned(
    { pluginId: appId, sidebar: true },
    { requestId: randomUUID() },
  )
  await reloadSettled(page)
  await page.locator(".sidebar-mounted-app").filter({ hasText: title }).click()
  return page
    .frameLocator(`iframe[data-mounted-app-frame="${appId}"]`)
    .frameLocator("iframe")
}

export function appWorld() {
  return {
    gateway: gateway.local(),
    agents: { [AGENT]: mock.claude() },
    records: [auditRecords],
  }
}

export const LONG_TURN = { steps: [{ do: "wait-cancel" }] }

export function promptTexts(frame: unknown): readonly string[] {
  const prompt = (frame as { params?: { prompt?: unknown } }).params?.prompt
  return Array.isArray(prompt)
    ? prompt.flatMap((block: { type?: unknown; text?: unknown }) =>
        block.type === "text" && typeof block.text === "string" ? [block.text] : [],
      )
    : []
}

export async function startLongTurn(
  world: World,
  client: PersonClient,
  conversationId: string,
  text: string,
  abort: AbortSignal,
): Promise<void> {
  const agent = world.agent(AGENT)
  const from = (await agent.frames()).length
  await agent.queueTurn(LONG_TURN)
  await sendText(client, conversationId, text)
  await waitFor(
    () => agent.frames(),
    (frames) =>
      frames
        .slice(from)
        .some(
          ({ direction, frame }) =>
            direction === "received" &&
            (frame as { method?: unknown }).method === "session/prompt" &&
            promptTexts(frame).includes(text),
        ),
    abort,
    `the mock agent to take the long turn ${JSON.stringify(text)}`,
  )
}

export async function activity(owner: PersonClient, appId: string) {
  return (await owner.plugins.list()).items.find((each) => each.pluginId === appId)
}
