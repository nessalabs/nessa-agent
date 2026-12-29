// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { learnAgents } from "../../../onboarding/model/onboarding"
import { ClockProvider } from "../../../clock"
import { changeFeatures } from "../../app-mode"
import { desktopEventBus } from "../../adapters/desktop-event-bus"
import {
  ActiveWorkspaceProvider,
  LOCAL_GATEWAY_ID,
  createActiveWorkspaceController,
  memoryActiveWorkspaceStore,
  type ActiveWorkspaceRegistry,
  type GatewaySnapshot,
} from "../../workspace"
import { testStore } from "../../workspace/testing"
import type { AgentRuntimesGateway } from "../adapters/agent-runtimes-gateway"
import type { EnterpriseAdmin } from "../enterprise/adapters/enterprise-admin"
import type { EnterpriseGateway } from "../enterprise/adapters/enterprise-gateway"
import type { Membership } from "../model/belonging"
import type { TeamsGateway } from "../adapters/teams-gateway"
import type { UsageGateway } from "../adapters/usage-gateway"
import { NessaRpcError } from "@nessa/client/internal"
import { useAgentRuntimesSource } from "./agent-runtimes-provider"
import { PeopleTab } from "./people-tab"
import { SettingsHost } from "./settings-view"
import { TeamsProvider } from "./teams-context"
import { SettingsHeaderPlace } from "./settings-controls"
import { TeamsTab } from "./teams-tab"
import { useLimits } from "./use-limits"

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  Object.assign(globalThis, {
    ResizeObserver: class {
      observe() {}
      disconnect() {}
    },
  })
  Element.prototype.scrollTo ??= () => {}
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia
  Object.defineProperty(window, "innerWidth", { value: 1440, configurable: true })
  localStorage.removeItem("nessa.desktop.app-mode")
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  localStorage.removeItem("nessa.desktop.app-mode")
})

const flush = async () => {
  for (let i = 0; i < 8; i++) await act(async () => Promise.resolve())
}

const localGateway: GatewaySnapshot = {
  gatewayId: LOCAL_GATEWAY_ID,
  label: "This Mac",
  url: "ws://127.0.0.1:4200",
  isLocal: true,
  status: "connected",
  updatedAtMs: 1000,
}

const acmeGateway: GatewaySnapshot = {
  gatewayId: "org:acme",
  label: "Acme",
  url: "wss://acme.nessa.example",
  isLocal: false,
  status: "connected",
  updatedAtMs: 1000,
}

function makeRegistry(gateways: readonly GatewaySnapshot[]): ActiveWorkspaceRegistry {
  const listeners = new Set<(gateways: readonly GatewaySnapshot[]) => void>()
  let current = [...gateways]
  return {
    list: () => current,
    organizations: () => current.filter((g) => !g.isLocal),
    subscribe: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    reconnect: () => {},
    remove: async (gatewayId) => {
      current = current.filter((g) => g.gatewayId !== gatewayId)
      for (const listener of listeners) listener(current)
    },
  }
}

function makeTeamsGateway(
  orgName: string,
  membership: () => Membership = () => "gateway",
): TeamsGateway {
  return {
    membership: vi.fn(async () => membership()),
    list: vi.fn(async () => ({
      revision: 1,
      teams: [
        { groupId: "org", parentId: null, name: orgName, memberCount: 2 },
        { groupId: "eng", parentId: "org", name: "Engineering", memberCount: 1 },
      ],
    })),
    people: vi.fn(async () => [
      {
        principalId: "p_1",
        membershipId: "m_1",
        name: "Alice",
        revision: 1,
        admin: true,
        you: true,
      },
      { principalId: "p_2", membershipId: "m_2", name: "Bob", revision: 1 },
    ]),
    profiles: vi.fn(async () => ({ revision: 1, profiles: [], models: [] })),
    modelKeys: vi.fn(async () => ({
      revision: 1,
      keys: [],
      fallsBackToOrganization: false,
    })),
    invited: vi.fn(async () => ({
      managed: true as const,
      invites: [],
      whole: true as const,
    })),
    sendInvite: vi.fn(async () => {}),
    create: vi.fn(async (revision: number) => ({
      id: "new-team",
      revision: revision + 1,
    })),
  } as unknown as TeamsGateway
}

function makeUsageGateway(): UsageGateway {
  return {
    limits: vi.fn(async () => ({ revision: 1, limits: [] })),
    change: vi.fn(async (revision: number) => revision + 1),
    summary: vi.fn(async () => ({
      total: { costMicros: 0, chats: 0, created: 0, closed: 0 },
      rows: [],
      complete: true,
    })),
    days: vi.fn(async (days: readonly string[]) =>
      days.map((day) => ({ day, costMicros: 0 })),
    ),
  }
}

const organizationScope = () =>
  document.querySelector<HTMLButtonElement>('.settings-scope[data-scope="teams"]')

describe("Settings This device vs Workspace split", () => {
  it("[WORKSP-004|test|settings-device-vs-workspace-split] reloads Workspace settings on switch while preserving Device settings", async () => {
    const controller = createActiveWorkspaceController({
      registry: makeRegistry([localGateway, acmeGateway]),
      store: memoryActiveWorkspaceStore({ activeWorkspaceId: "org:acme" }),
    })
    const teamsGateway = makeTeamsGateway("Acme", () =>
      controller.snapshot().activeWorkspaceId === LOCAL_GATEWAY_ID ? "nobody" : "gateway",
    )
    const usageGateway = makeUsageGateway()

    await act(async () =>
      root.render(
        <Provider store={testStore()}>
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <ActiveWorkspaceProvider controller={controller}>
              <TeamsProvider gateway={teamsGateway} usage={usageGateway}>
                <SettingsHost hostKind="browser" browserSurface open onClose={() => {}} />
              </TeamsProvider>
            </ActiveWorkspaceProvider>
          </ClockProvider>
        </Provider>,
      ),
    )
    await flush()

    expect(document.querySelector("#settings-heading")?.textContent).toBe("Appearance")
    const appearancePanelBefore = document.querySelector(".settings-page")
    expect(appearancePanelBefore?.getAttribute("data-settings-kind")).toBe("device")

    await act(async () => controller.switchWorkspace(LOCAL_GATEWAY_ID))
    await flush()
    expect(document.querySelector(".settings-page")).toBe(appearancePanelBefore)

    await act(async () => controller.switchWorkspace("org:acme"))
    await flush()
    const teamsScope = organizationScope()
    expect(teamsScope?.textContent).toBe("Team")
    await act(async () => teamsScope?.click())
    await flush()

    expect(document.querySelector("#settings-heading")?.textContent).toBe("People")
    const peoplePageBefore = document.querySelector("#settings-panel")
    expect(
      document.querySelector(".settings-page")?.getAttribute("data-settings-kind"),
    ).toBe("workspace")
    expect(usageGateway.limits).toHaveBeenCalled()

    const limitsCallsBeforeSwitch = (usageGateway.limits as ReturnType<typeof vi.fn>).mock
      .calls.length
    await act(async () => controller.switchWorkspace(LOCAL_GATEWAY_ID))
    await flush()

    expect(document.querySelector("#settings-heading")?.textContent).toBe("Teams")
    expect(document.querySelector("#settings-panel")).not.toBe(peoplePageBefore)
    expect(
      (usageGateway.limits as ReturnType<typeof vi.fn>).mock.calls.length,
    ).toBeGreaterThanOrEqual(limitsCallsBeforeSwitch)
  })

  const scopeNames = () =>
    [...document.querySelectorAll(".settings-scope")].map((each) =>
      each.textContent?.trim(),
    )
  const pageNames = () =>
    [...document.querySelectorAll(".settings-nav-item:not(.settings-result)")].map(
      (each) => each.textContent?.trim(),
    )
  const openPage = async (name: string) => {
    const item = [
      ...document.querySelectorAll<HTMLButtonElement>(".settings-nav-item"),
    ].find((each) => each.textContent?.trim() === name)
    if (!item) throw new Error(`no page ${name}`)
    await act(async () => item.click())
    await flush()
  }
  const search = async (query: string) => {
    const field = document.querySelector<HTMLInputElement>(".settings input")
    const setter = Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value",
    )?.set
    await act(async () => {
      setter?.call(field, query)
      field?.dispatchEvent(new Event("input", { bubbles: true }))
    })
    return [...document.querySelectorAll(".settings-result")].map((each) =>
      each.textContent?.trim(),
    )
  }
  const showSettings = async (
    activeWorkspaceId: string,
    membership: Membership,
    status: () => Promise<{ ofOne: boolean }>,
    openedOn?: "people" | "teams" | "organization" | "enterprise",
    enterpriseAdmin?: EnterpriseAdmin,
  ) => {
    const controller = createActiveWorkspaceController({
      registry: makeRegistry([localGateway, acmeGateway]),
      store: memoryActiveWorkspaceStore({ activeWorkspaceId }),
    })
    const enterprise = {
      status,
    } as unknown as EnterpriseGateway
    const people = [
      { principalId: "p_1", membershipId: "m_1", name: "Alice", revision: 1, you: true },
    ]
    await act(async () =>
      root.render(
        <Provider store={testStore()}>
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <ActiveWorkspaceProvider controller={controller}>
              <TeamsProvider
                gateway={{
                  ...makeTeamsGateway("Acme", () => membership),
                  people: async () => people,
                }}
                usage={makeUsageGateway()}
                enterprise={enterprise}
                enterpriseAdmin={enterpriseAdmin}
              >
                <SettingsHost
                  hostKind="browser"
                  browserSurface
                  open
                  {...(openedOn ? { tab: openedOn } : {})}
                  onClose={() => {}}
                />
              </TeamsProvider>
            </ActiveWorkspaceProvider>
          </ClockProvider>
        </Provider>,
      ),
    )
    await flush()
  }

  it("[WORKSP-005|test|alone-sees-teams-and-usage-in-general] shows someone alone their own space and one way in, and no Team tab", async () => {
    const joinListener = vi.fn()
    const stopJoin = desktopEventBus.on("join-organization", joinListener)
    try {
      await showSettings(LOCAL_GATEWAY_ID, "nobody", async () => ({ ofOne: true }))
      expect(scopeNames()).toEqual(["General", "Agents"])
      expect(pageNames()).toEqual(expect.arrayContaining(["Teams", "Usage and limits"]))
      expect(pageNames()).not.toContain("People")

      await openPage("Teams")
      expect(
        [...document.querySelectorAll("[data-space]")].map((each) => each.textContent),
      ).toEqual(["PersonalThis device", "AAcmeConnected"])
      const buttons = document.querySelectorAll<HTMLButtonElement>(
        ".settings-masthead [data-join-organization]",
      )
      expect(buttons).toHaveLength(1)
      act(() => buttons[0]?.click())
      expect(joinListener).toHaveBeenCalledTimes(1)

      await openPage("Usage and limits")
      expect(document.querySelector("[data-usage-total]")).not.toBeNull()
      expect(document.querySelector("[data-usage-grouping]")).toBeNull()

      expect(await search("teams")).toEqual(["Teams"])
      expect(await search("enterprise")).toEqual([])
    } finally {
      stopJoin()
    }
  })

  it.each([
    { ofOne: true, pages: ["People", "Groups", "Usage and limits", "Details"] },
    {
      ofOne: false,
      pages: ["People", "Groups", "Usage and limits", "Details", "Company"],
    },
  ])(
    "[WORKSP-005|test|enterprise-only-in-an-enterprise] lists $pages in a team whose company is of one: $ofOne",
    async ({ ofOne, pages }) => {
      await showSettings("org:acme", "gateway", async () => ({ ofOne }))
      expect(scopeNames()).toEqual(["General", "Agents", "Team"])
      expect(pageNames()).not.toContain("People")
      await openTeamsScope()
      expect(pageNames()).toEqual(pages)
      expect(await search("enterprise")).toEqual(ofOne ? [] : ["Company"])
    },
  )

  const openTeamsScope = async () => {
    await act(async () => organizationScope()?.click())
    await flush()
  }

  it("[WORKSP-005|test|leaving-takes-the-page-away] stops listing Company once the page itself reads that it is over", async () => {
    let ofOne = false
    await showSettings("org:acme", "gateway", async () => ({
      name: "Acme Group",
      organizations: [],
      role: null,
      complete: true,
      view: { revision: 1, ageMs: 0, fresh: true },
      ofOne,
    }))
    await openTeamsScope()
    expect(pageNames()).toContain("Company")
    ofOne = true
    await openPage("Company")
    expect(pageNames()).toEqual(["People", "Groups", "Usage and limits", "Details"])
    expect(document.querySelector("#settings-heading")?.textContent).toBe("People")
  })

  const joins = () =>
    [...document.querySelectorAll<HTMLButtonElement>(".settings-masthead button")].filter(
      (each) => each.textContent?.trim() === "Join a company…",
    )

  it("[ENTORG-029|test|join-from-the-organization-page] an admin joins from the Details page, and Company is listed once joined", async () => {
    let ofOne = true
    const status = async () => ({
      name: "Acme",
      organizations: [],
      role: "admin",
      complete: true,
      view: { revision: 1, ageMs: 0, fresh: true },
      ofOne,
    })
    const invite = {
      enterpriseName: "Acme Group",
      organizationName: "Acme",
      expiresAtMs: 1,
      authorityOrigin: "https://group.example",
      fingerprint: "AAAA",
    }
    const join = vi.fn(async () => {
      ofOne = false
    })
    const admin = {
      inspectInvite: async () => invite,
      waitingInvite: async () => null,
      join,
    }
    await showSettings(
      "org:acme",
      "gateway",
      status,
      "organization",
      admin as unknown as EnterpriseAdmin,
    )
    expect(joins()).toHaveLength(1)
    await act(async () => joins()[0]?.click())
    const input = document.querySelector<HTMLInputElement>(".enterprise-dialog input")
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    await act(async () => {
      set?.call(input, "token")
      input?.dispatchEvent(new Event("input", { bubbles: true }))
    })
    const press = async (label: string) => {
      const found = [...document.querySelectorAll(".enterprise-dialog button")].find(
        (each) => each.textContent?.trim() === label,
      )
      await act(async () => (found as HTMLButtonElement).click())
      await flush()
    }
    await press("Next")
    await press("Join")
    expect(join).toHaveBeenCalledWith("token")
    expect(joins()).toHaveLength(0)
    expect(pageNames()).toContain("Company")
  })

  it("[ENTORG-029|test|join-is-for-admins] a member is not offered to join a company", async () => {
    await showSettings(
      "org:acme",
      "gateway",
      async () => ({ ofOne: true, role: "member" }),
      "organization",
      {} as EnterpriseAdmin,
    )
    expect(joins()).toHaveLength(0)
  })

  it("[WORKSP-005|test|member-is-not-alone] keeps the team's pages for a member the gateway does not tell who keeps the people", async () => {
    await showSettings(LOCAL_GATEWAY_ID, "withheld", async () => ({ ofOne: true }))
    expect(scopeNames()).toEqual(["General", "Agents", "Team"])
    await openTeamsScope()
    expect(pageNames()).toEqual(["People", "Groups", "Usage and limits", "Details"])
  })

  it.each([
    { error: new NessaRpcError("unavailable", "no view"), listed: true },
    { error: new Error("closed"), listed: false },
  ])("lists Company after $error: $listed", async ({ error, listed }) => {
    await showSettings("org:acme", "gateway", () => Promise.reject(error))
    await openTeamsScope()
    expect(pageNames().includes("Company")).toBe(listed)
  })

  const showSpaces = async (
    gateways: readonly GatewaySnapshot[],
    activeWorkspaceId: string,
    tab: "spaces" | "people",
  ) => {
    const controller = createActiveWorkspaceController({
      registry: makeRegistry(gateways),
      store: memoryActiveWorkspaceStore({ activeWorkspaceId }),
    })
    const teams = makeTeamsGateway("Acme", () =>
      controller.snapshot().activeWorkspaceId === LOCAL_GATEWAY_ID ? "nobody" : "gateway",
    )
    await act(async () =>
      root.render(
        <Provider store={testStore()}>
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <ActiveWorkspaceProvider controller={controller}>
              <TeamsProvider gateway={teams}>
                <SettingsHost
                  hostKind="browser"
                  browserSurface
                  open
                  tab={tab}
                  onClose={() => {}}
                />
              </TeamsProvider>
            </ActiveWorkspaceProvider>
          </ClockProvider>
        </Provider>,
      ),
    )
    await flush()
    return controller
  }
  const spaces = () =>
    [...document.querySelectorAll<HTMLButtonElement>("[data-space]")].map((each) => ({
      id: each.dataset.space,
      here: each.getAttribute("aria-current") === "true",
      checked: each.querySelector(":scope > svg:last-child") !== null,
    }))

  it("[WORKSP-005|test|teams-page-lists-spaces] lists Personal and each team, and a click switches to it", async () => {
    const controller = await showSpaces(
      [localGateway, acmeGateway],
      LOCAL_GATEWAY_ID,
      "spaces",
    )
    expect(spaces()).toEqual([
      { id: LOCAL_GATEWAY_ID, here: true, checked: true },
      { id: "org:acme", here: false, checked: false },
    ])
    await act(async () =>
      document.querySelector<HTMLButtonElement>('[data-space="org:acme"]')?.click(),
    )
    await flush()
    expect(controller.snapshot().activeWorkspaceId).toBe("org:acme")
    expect(spaces().map((each) => each.here)).toEqual([false, true])
    expect(document.querySelector("#settings-heading")?.textContent).toBe("Teams")
  })

  it("[WORKSP-005|test|team-tab-names-the-team] names the one team, and offers a menu once there are several", async () => {
    await showSpaces([localGateway, acmeGateway], "org:acme", "people")
    const named = document.querySelector("[data-settings-team]")
    expect(named?.tagName).toBe("DIV")
    expect(named?.textContent).toContain("Acme")
    await act(async () => root.render(null))

    const orbit = { ...acmeGateway, gatewayId: "org:orbit", label: "Orbit" }
    const controller = await showSpaces(
      [localGateway, acmeGateway, orbit],
      "org:acme",
      "people",
    )
    const picker = document.querySelector<HTMLButtonElement>("button[data-settings-team]")
    picker?.focus()
    await act(async () => {
      picker?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
    })
    const options = [
      ...document.querySelectorAll<HTMLElement>("[data-workspace-option]"),
    ].map((each) => each.dataset.workspaceOption)
    expect(options).toEqual(["org:acme", "org:orbit"])
    await act(async () =>
      document.querySelector<HTMLElement>('[data-workspace-option="org:orbit"]')?.click(),
    )
    await flush()
    expect(controller.snapshot().activeWorkspaceId).toBe("org:orbit")
    expect(document.querySelector("#settings-heading")?.textContent).toBe("People")
  })

  it("[WORKSP-005|test|team-tab-stays-while-switching] stays in the Team tab when the next team's usage is not read yet", async () => {
    const orbit = { ...acmeGateway, gatewayId: "org:orbit", label: "Orbit" }
    changeFeatures({ kind: "mode", mode: "simple" })
    const controller = createActiveWorkspaceController({
      registry: makeRegistry([localGateway, acmeGateway, orbit]),
      store: memoryActiveWorkspaceStore({ activeWorkspaceId: "org:acme" }),
    })
    const waiting: (() => void)[] = []
    const usage: UsageGateway = {
      ...makeUsageGateway(),
      limits: () =>
        controller.snapshot().activeWorkspaceId === "org:acme"
          ? Promise.resolve({ revision: 1, limits: [] })
          : new Promise((resolve) =>
              waiting.push(() => resolve({ revision: 1, limits: [] })),
            ),
    }
    await act(async () =>
      root.render(
        <Provider store={testStore()}>
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <ActiveWorkspaceProvider controller={controller}>
              <TeamsProvider gateway={makeTeamsGateway("Acme")} usage={usage}>
                <SettingsHost hostKind="browser" browserSurface open onClose={() => {}} />
              </TeamsProvider>
            </ActiveWorkspaceProvider>
          </ClockProvider>
        </Provider>,
      ),
    )
    await flush()
    await openTeamsScope()
    await openPage("Usage and limits")
    await act(async () => controller.switchWorkspace("org:orbit"))
    await flush()
    expect(organizationScope()?.getAttribute("aria-selected")).toBe("true")
    expect(document.querySelector("[data-settings-team]")?.textContent).toContain("Orbit")
    await act(async () => waiting.forEach((answer) => answer()))
    await flush()
    expect(document.querySelector("#settings-heading")?.textContent).toBe(
      "Usage and limits",
    )
  })

  it.each(["people", "teams", "organization", "enterprise"] as const)(
    "opens Teams for someone alone when asked for %s",
    async (openedOn) => {
      await showSettings(
        LOCAL_GATEWAY_ID,
        "nobody",
        async () => ({ ofOne: true }),
        openedOn,
      )
      expect(document.querySelector("#settings-heading")?.textContent).toBe("Teams")
    },
  )

  it("[WORKSP-004|test|hosted-org-people-and-teams] shows the members and invite action in People and the groups in Groups", async () => {
    const controller = createActiveWorkspaceController({
      registry: makeRegistry([localGateway, acmeGateway]),
      store: memoryActiveWorkspaceStore({ activeWorkspaceId: "org:acme" }),
    })
    const teamsGateway = makeTeamsGateway("Acme")
    const header = document.createElement("div")

    await act(async () =>
      root.render(
        <Provider store={testStore()}>
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <ActiveWorkspaceProvider controller={controller}>
              <TeamsProvider gateway={teamsGateway}>
                <SettingsHeaderPlace.Provider value={header}>
                  <PeopleTab />
                </SettingsHeaderPlace.Provider>
              </TeamsProvider>
            </ActiveWorkspaceProvider>
          </ClockProvider>
        </Provider>,
      ),
    )
    await flush()

    expect(document.body.textContent).toContain("Alice")
    expect(document.body.textContent).toContain("Bob")
    expect(header.textContent).toBe("Invite…")
    expect(host.textContent).not.toContain("Invite…")

    await act(async () =>
      root.render(
        <Provider store={testStore()}>
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <ActiveWorkspaceProvider controller={controller}>
              <TeamsProvider gateway={teamsGateway}>
                <SettingsHeaderPlace.Provider value={header}>
                  <TeamsTab />
                </SettingsHeaderPlace.Provider>
              </TeamsProvider>
            </ActiveWorkspaceProvider>
          </ClockProvider>
        </Provider>,
      ),
    )
    await flush()

    expect(document.body.textContent).not.toContain("Acme")
    expect(document.body.textContent).toContain("Engineering")
    expect(header.textContent).toBe("New group…")
    expect(host.textContent).not.toContain("New group…")

    const team = [...host.querySelectorAll<HTMLButtonElement>(".teams-row-main")].find(
      (row) => row.textContent?.includes("Engineering"),
    )
    await act(async () => team?.click())
    await flush()
    expect(header.textContent).toBe("")
  })

  it("ignores stale useLimits change() completion after switching workspaces", async () => {
    let resolveChange!: (revision: number) => void
    const usageGateway: UsageGateway = {
      limits: vi.fn(async () => ({ revision: 1, limits: [] })),
      change: vi.fn(
        () =>
          new Promise<number>((resolve) => {
            resolveChange = resolve
          }),
      ),
      summary: vi.fn(async () => ({
        total: { costMicros: 0, chats: 0, created: 0, closed: 0 },
        rows: [],
        complete: true,
      })),
      days: vi.fn(async () => []),
    }
    let latestLimits!: ReturnType<typeof useLimits>
    function Probe({ workspaceId }: { workspaceId: string }) {
      latestLimits = useLimits(usageGateway, workspaceId)
      return null
    }

    await act(async () => root.render(<Probe workspaceId="org:acme" />))
    await flush()
    expect(usageGateway.limits).toHaveBeenCalledTimes(1)

    const pendingChange = latestLimits.change({
      kind: "remove",
      scope: { kind: "organization" },
      period: "month",
    })

    await act(async () => root.render(<Probe workspaceId={LOCAL_GATEWAY_ID} />))
    await flush()
    const limitsCallsAfterSwitch = (usageGateway.limits as ReturnType<typeof vi.fn>).mock
      .calls.length

    await act(async () => {
      resolveChange(99)
      await pendingChange
    })
    await flush()

    expect(usageGateway.limits).toHaveBeenCalledTimes(limitsCallsAfterSwitch)
  })

  it("resets enabling state and ignores stale setEnabled() completion after switching workspaces", async () => {
    const controller = createActiveWorkspaceController({
      registry: makeRegistry([localGateway, acmeGateway]),
      store: memoryActiveWorkspaceStore({ activeWorkspaceId: "org:acme" }),
    })
    let resolveSetEnabled!: (value: {
      ok: true
      enabled: boolean
      gatewayEpoch: string
      snapshotId: number
    }) => void
    const runtimeGateway: AgentRuntimesGateway = {
      recheck: vi.fn(async () => ({
        ok: true as const,
        gatewayEpoch: "ep-1",
        generations: [],
      })),
      update: vi.fn(async () => ({
        ok: true as const,
        gatewayEpoch: "ep-1",
        generations: [],
      })),
      setPath: vi.fn(async () => ({
        ok: false as const,
        problem: { kind: "unanswered" as const },
      })),
      setEnabled: vi.fn(
        () =>
          new Promise<{
            ok: true
            enabled: boolean
            gatewayEpoch: string
            snapshotId: number
          }>((resolve) => {
            resolveSetEnabled = resolve
          }),
      ),
    }

    let source: ReturnType<typeof useAgentRuntimesSource>
    function Probe() {
      source = useAgentRuntimesSource({
        gateway: runtimeGateway,
        host: { kind: "local", name: "This Mac" },
        newId: () => "req-1",
      })
      return null
    }

    await act(async () =>
      root.render(
        <Provider store={testStore()}>
          <ActiveWorkspaceProvider controller={controller}>
            <Probe />
          </ActiveWorkspaceProvider>
        </Provider>,
      ),
    )
    await flush()

    const setEnabled = source?.setEnabled
    expect(setEnabled).toBeDefined()
    let pendingEnable!: Promise<unknown>
    act(() => {
      pendingEnable = setEnabled
        ? setEnabled("claude", true, "sha256:abc")
        : Promise.resolve()
    })
    await flush()
    expect(source?.isEnabling?.("claude")).toBe(true)

    await act(async () => controller.switchWorkspace(LOCAL_GATEWAY_ID))
    await flush()
    expect(source?.isEnabling?.("claude")).toBe(false)

    await act(async () => {
      resolveSetEnabled({
        ok: true,
        enabled: true,
        gatewayEpoch: "ep-1",
        snapshotId: 1,
      })
      await pendingEnable
    })
    await flush()
    expect(source?.isEnabling?.("claude")).toBe(false)
  })

  it("isolates A->B->A stale-generation refusals so an older workspace-A refusal does not clear a newer flow in A", async () => {
    const controller = createActiveWorkspaceController({
      registry: makeRegistry([localGateway, acmeGateway]),
      store: memoryActiveWorkspaceStore({ activeWorkspaceId: "org:acme" }),
    })
    type SetEnabledResult =
      | { ok: true; enabled: boolean; gatewayEpoch: string; snapshotId: number }
      | { ok: false; problem: { kind: "unanswered" } }
    const resolvers: Array<(value: SetEnabledResult) => void> = []
    const runtimeGateway: AgentRuntimesGateway = {
      recheck: vi.fn(async () => ({
        ok: true as const,
        gatewayEpoch: "ep-1",
        generations: [],
      })),
      update: vi.fn(async () => ({
        ok: true as const,
        gatewayEpoch: "ep-1",
        generations: [],
      })),
      setPath: vi.fn(async () => ({
        ok: false as const,
        problem: { kind: "unanswered" as const },
      })),
      setEnabled: vi.fn(
        () =>
          new Promise<SetEnabledResult>((resolve) => {
            resolvers.push(resolve)
          }),
      ),
    }

    let source: ReturnType<typeof useAgentRuntimesSource>
    function Probe() {
      source = useAgentRuntimesSource({
        gateway: runtimeGateway,
        host: { kind: "local", name: "This Mac" },
        newId: () => `req-${resolvers.length + 1}`,
      })
      return null
    }

    await act(async () =>
      root.render(
        <Provider store={testStore()}>
          <ActiveWorkspaceProvider controller={controller}>
            <Probe />
          </ActiveWorkspaceProvider>
        </Provider>,
      ),
    )
    await flush()

    let staleOp!: Promise<unknown>
    act(() => {
      staleOp = source?.setEnabled?.("claude", true, "sha256:old") ?? Promise.resolve()
    })
    await flush()
    expect(resolvers).toHaveLength(1)
    expect(source?.isEnabling?.("claude")).toBe(true)

    await act(async () => controller.switchWorkspace(LOCAL_GATEWAY_ID))
    await flush()
    await act(async () => controller.switchWorkspace("org:acme"))
    await flush()
    expect(source?.isEnabling?.("claude")).toBe(false)

    let freshOp!: Promise<unknown>
    act(() => {
      freshOp = source?.setEnabled?.("claude", true, "sha256:new") ?? Promise.resolve()
    })
    await flush()
    expect(resolvers).toHaveLength(2)
    expect(source?.isEnabling?.("claude")).toBe(true)

    await act(async () => {
      resolvers[0]?.({ ok: false, problem: { kind: "unanswered" } })
      await staleOp
    })
    await flush()
    expect(source?.isEnabling?.("claude")).toBe(true)

    await act(async () => {
      resolvers[1]?.({
        ok: true,
        enabled: true,
        gatewayEpoch: "ep-org",
        snapshotId: 7,
      })
    })
    await flush()
    expect(source?.isEnabling?.("claude")).toBe(true)
    await act(async () => {
      learnAgents({ gatewayEpoch: "ep-org", snapshotId: 7, items: [] })
      await freshOp
    })
    await flush()
    expect(source?.isEnabling?.("claude")).toBe(false)
  })

  it("shows device-scoped Voice key row in Accounts only when This Mac is active", async () => {
    const controller = createActiveWorkspaceController({
      registry: makeRegistry([localGateway, acmeGateway]),
      store: memoryActiveWorkspaceStore({ activeWorkspaceId: "org:acme" }),
    })

    await act(async () =>
      root.render(
        <Provider store={testStore()}>
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <ActiveWorkspaceProvider controller={controller}>
              <SettingsHost
                hostKind="browser"
                browserSurface
                open
                tab="accounts"
                onClose={() => {}}
              />
            </ActiveWorkspaceProvider>
          </ClockProvider>
        </Provider>,
      ),
    )
    await flush()

    expect(document.querySelector("#settings-heading")?.textContent).toBe("Accounts")
    expect(document.querySelector('[data-setting="voice"]')).toBeNull()

    await act(async () => controller.switchWorkspace(LOCAL_GATEWAY_ID))
    await flush()

    expect(document.querySelector("#settings-heading")?.textContent).toBe("Accounts")
    expect(document.querySelector('[data-setting="voice"]')).not.toBeNull()
  })
})
