import type {
  AgentsApi,
  AttachmentApi,
  AuthApi,
  BudgetApi,
  CredentialApi,
  GithubApi,
  GroupApi,
  McpAppsApi,
  McpServersApi,
  PairingApi,
  PeopleApi,
  TeamApi,
  VoiceApi,
} from "@nessa/client"
import { NessaRpcError } from "@nessa/client"
import * as React from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { ClockProvider, monotonicElapsed } from "../../../../src/clock"
import { createDesktopDependencies } from "../../../../src/desktop/dependencies"
import type {
  BudgetScopeRef,
  UsageSummaryParams,
  UsageSummaryResult,
  WireUsageRow as UsageRow,
} from "../../../../src/desktop/settings/adapters/usage-gateway"
import { GatewayRegistryProvider } from "../../../../src/desktop/settings"
import { TeamsProvider } from "../../../../src/desktop/settings/ui/teams-context"
import { makeDesktopStore } from "../../../../src/desktop/store"
import { DesktopIconFamilyProvider } from "../../../../src/desktop/ui/icons"
import { DesktopWindow } from "../../../../src/desktop/ui/desktop-window"
import { WidgetRegistryProvider } from "../../../../src/desktop/widgets"
import { followWorkspace, loadWorkspace } from "../../../../src/desktop/workspace"
import { fakeGateway } from "../../../../src/desktop/workspace/adapters/gateway/fake-gateway"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../../../src/desktop/styles.css"

const state = new URLSearchParams(location.search).get("state") ?? "admin"
localStorage.setItem(
  "nessa.desktop.app-mode",
  JSON.stringify({ mode: "advanced", picks: {} }),
)

type BudgetPeriod = Parameters<BudgetApi["set"]>[3]
type BudgetLimitView = Awaited<ReturnType<BudgetApi["list"]>>["limits"][number]

const dayMs = 86_400_000
const now = Date.UTC(2026, 11, 6, 9, 30)
const today = "2026-12-06"
const micros = (dollars: number) => Math.round(dollars * 1_000_000)

const groups = [
  { id: "org", parentId: null, name: "Nessa Labs", memberCount: 9 },
  { id: "design", parentId: "org", name: "Design", memberCount: 4 },
  { id: "platform", parentId: "org", name: "Platform", memberCount: 3 },
  { id: "gateway", parentId: "platform", name: "Gateway", memberCount: 3 },
  { id: "growth", parentId: "org", name: "Growth", memberCount: 2 },
]

type Spent = readonly [cost: number, chats: number, created: number, closed: number]

const spending: readonly {
  readonly id: string
  readonly name: string
  readonly inTeams: Readonly<Record<string, Spent>>
}[] = [
  {
    id: "saurav",
    name: "Saurav",
    inTeams: { design: [58.4, 9, 6, 5], platform: [121.15, 14, 8, 7] },
  },
  {
    id: "arjun",
    name: "Arjun",
    inTeams: { platform: [204.62, 22, 11, 9], gateway: [96.3, 8, 4, 2] },
  },
  { id: "mira", name: "Mira", inTeams: { design: [88.75, 17, 9, 6] } },
  { id: "lena", name: "Lena", inTeams: { design: [41.2, 11, 5, 5] } },
  {
    id: "jonas",
    name: "Jonas",
    inTeams: { design: [24.05, 6, 3, 2], growth: [61.17, 10, 7, 4] },
  },
  { id: "noor", name: "Noor", inTeams: { gateway: [262.9, 25, 12, 10] } },
  { id: "kai", name: "Kai", inTeams: { gateway: [143.48, 16, 9, 8] } },
  { id: "ines", name: "Ines", inTeams: { platform: [90.33, 12, 6, 4] } },
  { id: "theo", name: "Theo", inTeams: { growth: [88.83, 13, 10, 6] } },
]

function weights(count: number, seed: number): readonly number[] {
  let at = seed
  const drawn = Array.from({ length: count }, () => {
    at = (at * 9301 + 49297) % 233280
    return 0.35 + at / 233280
  })
  const all = drawn.reduce((sum, each) => sum + each, 0)
  return drawn.map((each) => each / all)
}

const december = weights(6, 38)
const november = weights(30, 66)

function dayShare(day: string): number {
  const date = Number(day.slice(8))
  if (day.startsWith("2026-12")) return december[date - 1] ?? 0
  if (day.startsWith("2026-11")) return 1.5 * (november[date - 1] ?? 0)
  return 0
}

function share(from: string, to: string): number {
  let sum = 0
  const end = Date.parse(`${to}T00:00:00Z`)
  for (let at = Date.parse(`${from}T00:00:00Z`); at < end; at += dayMs)
    sum += dayShare(new Date(at).toISOString().slice(0, 10))
  return sum
}

function spentBy(subject: BudgetScopeRef, teamId?: string): readonly Spent[] {
  return spending.flatMap((each) => {
    if (subject.kind === "person" && each.id !== subject.id) return []
    const team = subject.kind === "team" ? subject.id : teamId
    if (team === undefined) return Object.values(each.inTeams)
    const spent = each.inTeams[team]
    return spent ? [spent] : []
  })
}

function row(subject: BudgetScopeRef, scale: number, teamId?: string): UsageRow {
  const spent = spentBy(subject, teamId)
  const sum = (at: 0 | 1 | 2 | 3) => spent.reduce((total, each) => total + each[at], 0)
  return {
    subject,
    costMicros: micros(sum(0) * scale),
    requests: 0,
    turns: 0,
    chatsActive: 0,
    chatsCreated: Math.round(sum(1) * scale),
    issuesCreated: Math.round(sum(2) * scale),
    issuesClosed: Math.round(sum(3) * scale),
  }
}

function refuseMember(): void {
  if (state === "member") throw new NessaRpcError("forbidden", "admins only")
}

const noTeamMicros = micros(3.1)

const usage = {
  summary: async (params: UsageSummaryParams): Promise<UsageSummaryResult> => {
    refuseMember()
    const scale = share(params.from, params.to)
    const counted = row(
      params.teamId === undefined
        ? { kind: "organization" }
        : { kind: "team", id: params.teamId },
      scale,
    )
    const noTeam = params.teamId === undefined ? Math.round(noTeamMicros * scale) : 0
    const total = { ...counted, costMicros: counted.costMicros + noTeam }
    const subjects: BudgetScopeRef[] =
      params.by === "organization"
        ? [{ kind: "organization" }]
        : params.by === "team"
          ? groups
              .filter((each) => each.parentId !== null)
              .map((each) => ({ kind: "team", id: each.id }))
          : spending
              .filter(
                (each) => params.teamId === undefined || each.inTeams[params.teamId],
              )
              .map((each) => ({ kind: "person", id: each.id }))
    return {
      from: params.from,
      to: params.to,
      asOfMs: 1,
      reconciledThrough: null,
      ...(noTeam > 0 && params.by !== "organization"
        ? { unattributedMicros: noTeam }
        : {}),
      rows: subjects.map((subject) => row(subject, scale, params.teamId)),
      total,
    }
  },
}

interface Held {
  readonly scope: BudgetScopeRef
  readonly period: BudgetPeriod
  readonly limitMicros: number
}

const sameLimit = (a: Held, scope: BudgetScopeRef, period: BudgetPeriod) =>
  a.period === period && a.scope.kind === scope.kind && a.scope.id === scope.id

let revision = 7
let held: readonly Held[] = [
  { scope: { kind: "organization" }, period: "month", limitMicros: micros(2000) },
  { scope: { kind: "team", id: "design" }, period: "month", limitMicros: micros(400) },
  { scope: { kind: "team", id: "gateway" }, period: "month", limitMicros: micros(600) },
  { scope: { kind: "team", id: "growth" }, period: "month", limitMicros: micros(150) },
  { scope: { kind: "person", id: "noor" }, period: "month", limitMicros: micros(300) },
  { scope: { kind: "person", id: "arjun" }, period: "day", limitMicros: micros(60) },
]

function limitView(each: Held): BudgetLimitView {
  const scale =
    each.period === "day" ? dayShare(today) : share("2026-12-01", "2027-01-01")
  return {
    ...each,
    spentMicros:
      row(each.scope, scale).costMicros +
      (each.scope.kind === "organization" ? Math.round(noTeamMicros * scale) : 0),
    reservedMicros: 0,
    periodEndMs: each.period === "day" ? Date.UTC(2026, 11, 7) : Date.UTC(2027, 0, 1),
    revision,
  }
}

function change(at: number, next: (was: readonly Held[]) => readonly Held[]) {
  refuseMember()
  if (at !== revision)
    throw new NessaRpcError("revision_conflict", "limits changed", { revision })
  held = next(held)
  revision += 1
  return { revision }
}

let limitsDown = state === "limits-down"
document.addEventListener(
  "click",
  (event) => {
    if (event.target instanceof HTMLElement && event.target.textContent === "Try again")
      limitsDown = false
  },
  true,
)

const budgets: Pick<BudgetApi, "list" | "set" | "remove"> = {
  list: async () => {
    refuseMember()
    if (limitsDown) {
      throw new NessaRpcError("budget_store_unavailable", "store unavailable")
    }
    return { revision, limits: held.map(limitView) }
  },
  set: async (_requestId, at, scope, period, limitMicros) =>
    change(at, (was) => [
      ...was.filter((each) => !sameLimit(each, scope, period)),
      { scope, period, limitMicros },
    ]),
  remove: async (_requestId, at, scope, period) =>
    change(at, (was) => was.filter((each) => !sameLimit(each, scope, period))),
}

const members = (teamId: string) =>
  spending
    .filter((each) => teamId === "org" || each.inTeams[teamId])
    .map((each) => ({
      principalId: each.id,
      membershipId: `membership-${each.id}`,
      displayName: each.name,
    }))

const local = fakeGateway()
const client = Object.assign(local.client, {
  productSession: { gatewayId: "gw-mac", buildVersion: "0.2.2" },
  channels: {
    ...local.client.channels,
    ownerPeople: async () => ({
      people: [{ principalId: "saurav", you: true, displayName: "Saurav" }],
      complete: true,
    }),
  },
  groups: {
    list: async () => ({ revision: 3, groups }),
    members: async (groupId: string) => ({
      revision: 3,
      groupId,
      members: members(groupId),
    }),
  } as unknown as GroupApi,
  team: {
    profiles: async () => ({ revision: 1, profiles: [] }),
  } as unknown as TeamApi,
  modelAccounts: {
    get: async (groupId: string) => ({
      groupId,
      revision: 2,
      keys: groupId === "design" ? ["openai"] : ["anthropic"],
      fallsBackToOrganization: groupId === "design",
    }),
    setKey: async () => ({ requestId: "set", applied: true, revision: 3 }),
    clearKey: async () => ({ requestId: "clear", applied: true, revision: 3 }),
  } as unknown as import("@nessa/client").ModelAccountApi,
  budgets: budgets as BudgetApi,
  usage,
  people: {} as PeopleApi,
  remote: {} as import("@nessa/client").RemoteApi,
  mcpApps: {} as McpAppsApi,
  mcpServers: {} as McpServersApi,
  pairing: {} as PairingApi,
  credentials: {} as CredentialApi,
  auth: {} as AuthApi,
  github: {} as GithubApi,
  voice: {} as VoiceApi,
  vault: {} as import("@nessa/client").VaultApi,
  devices: {} as import("@nessa/client").DevicesApi,
  shares: {} as import("@nessa/client").ShareApi,
  org: {} as import("@nessa/client").OrgApi,
  issues: {} as import("@nessa/client").IssueApi,
  agents: {} as AgentsApi,
  attachments: {} as AttachmentApi,
})

const dependencies = createDesktopDependencies({
  gateway: () => Promise.resolve(client),
  apps: { sandbox: undefined, platform: "web" },
  now: () => now,
})
const store = makeDesktopStore(dependencies)
store.dispatch(followWorkspace())
void store.dispatch(loadWorkspace())

const rootElement = document.getElementById("root")
if (!rootElement) throw new Error("missing #root")
createRoot(rootElement).render(
  <React.StrictMode>
    <Provider store={store}>
      <WidgetRegistryProvider registry={dependencies.widgets}>
        <ClockProvider now={dependencies.now} elapsed={monotonicElapsed()}>
          <DesktopIconFamilyProvider>
            <GatewayRegistryProvider
              registry={dependencies.gatewayRegistry}
              sshHosts={dependencies.sshHosts}
            >
              <TeamsProvider gateway={dependencies.teams} usage={dependencies.usage}>
                <DesktopWindow hostKind="browser" browserSurface inspectable={false} />
              </TeamsProvider>
            </GatewayRegistryProvider>
          </DesktopIconFamilyProvider>
        </ClockProvider>
      </WidgetRegistryProvider>
    </Provider>
  </React.StrictMode>,
)
