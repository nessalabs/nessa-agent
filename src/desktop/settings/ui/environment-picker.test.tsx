// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { AgentDescription, AgentsListDetailsResult } from "@nessa/client/internal"
import compiled from "../../../../protocol/defaults/agents-described.json"
import { learnAgents } from "../../../onboarding/model/onboarding"
import { ClockProvider } from "../../../clock"
import { changeFeatures } from "../../app-mode"
import { ActiveWorkspaceProvider } from "../../workspace"
import { testStore } from "../../workspace/testing"
import {
  environmentsFixture,
  type EnvironmentsFixture,
} from "../fixture/environments-fixture"
import type { SettingsTabId } from "../model/settings-catalogue"
import { EnvironmentsProvider } from "./environments-provider"
import { SettingsHost } from "./settings-view"
import { GatewayRegistryProvider } from "./settings-wiring"

let root: Root
let host: HTMLDivElement
const onClose = vi.fn()

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  Object.assign(globalThis, {
    ResizeObserver: class {
      observe() {}
      disconnect() {}
    },
  })
  Element.prototype.scrollTo ??= () => {}
  Element.prototype.scrollIntoView ??= () => {}
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia
  Object.defineProperty(window, "innerWidth", { value: 1440, configurable: true })
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
  onClose.mockClear()
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const flush = async () => {
  for (let turn = 0; turn < 8; turn++) await act(async () => Promise.resolve())
}

async function open(fixture: EnvironmentsFixture, tab: SettingsTabId) {
  await act(async () =>
    root.render(
      <Provider store={testStore()}>
        <ClockProvider now={() => 1000} elapsed={() => 1000}>
          <GatewayRegistryProvider registry={fixture.registry}>
            <ActiveWorkspaceProvider controller={fixture.workspace}>
              <EnvironmentsProvider
                source={fixture.source}
                decisions={undefined}
                host={{ kind: "local", name: "This Mac" }}
                newId={() => "id"}
              >
                <SettingsHost
                  hostKind="browser"
                  browserSurface
                  open
                  tab={tab}
                  onClose={onClose}
                />
              </EnvironmentsProvider>
            </ActiveWorkspaceProvider>
          </GatewayRegistryProvider>
        </ClockProvider>
      </Provider>,
    ),
  )
  await flush()
}

const picker = () => document.querySelector<HTMLElement>("[data-settings-environment]")
const row = (id: string) => document.querySelector<HTMLElement>(`[data-setting="${id}"]`)

async function choose(trigger: HTMLElement | null | undefined, label: string) {
  await act(async () => {
    trigger?.focus()
    trigger?.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
    )
  })
  const option = [
    ...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]'),
  ].find((each) => each.textContent === label)
  if (!option) throw new Error(`No ${label} in the menu`)
  await act(async () => option.click())
  await flush()
}

const page = (label: string) =>
  act(async () =>
    [...document.querySelectorAll<HTMLButtonElement>("#settings-sidebar button")]
      .find((each) => each.textContent === label)
      ?.click(),
  )

const autoPick = () => row("auto-pick")
const level = () =>
  autoPick()?.querySelector<HTMLButtonElement>("[data-auto-pick-choice]")

describe("the environment picker", () => {
  it("starts on all environments, and a setting that differs says so instead of a value", async () => {
    await open(environmentsFixture(), "decisions")
    expect(picker()?.textContent).toBe("All environments")
    expect(level()?.textContent).toBe("Mixed")
    expect(autoPick()?.textContent).toContain("Different on Cloud box.")
  })

  it("[SETENV-004|test|offline-is-named] saves everywhere it can, names the offline one, and keeps focus on the choice", async () => {
    const fixture = environmentsFixture()
    await open(fixture, "decisions")
    await choose(level(), "Wait for me")
    expect(fixture.decisions.kept("local")?.easyChoices).toBe("you")
    expect(fixture.decisions.kept("box")?.easyChoices).toBe("you")
    expect(fixture.decisions.kept("org:acme")?.easyChoices).toBe("wait")
    expect(level()?.textContent).toBe("Wait for me")
    expect(autoPick()?.textContent).toContain("Acme missed this change.")
    expect(document.activeElement).toBe(level())
  })

  it("[SETENV-004|test|failed-save-is-named] names the environment that refused the change", async () => {
    const fixture = environmentsFixture()
    await open(fixture, "decisions")
    fixture.decisions.fault("box", "refused")
    await choose(level(), "Wait for me")
    expect(autoPick()?.textContent).toContain("Cloud box and Acme missed this change.")
    expect(document.body.textContent).toContain("Couldn’t read this on Cloud box.")
  })

  it("[SETENV-004|test|back-with-the-value-clears] stops naming one that comes back holding the value", async () => {
    const fixture = environmentsFixture()
    await open(fixture, "decisions")
    await choose(level(), "Pick after a wait")
    expect(autoPick()?.textContent).toContain("Acme missed this change.")
    await act(async () => fixture.setOnline("org:acme", true))
    await flush()
    expect(autoPick()?.textContent).not.toContain("missed")
    expect(level()?.textContent).toBe("Pick after a wait")
  })

  it("one environment shows and changes only its own values", async () => {
    const fixture = environmentsFixture()
    await open(fixture, "decisions")
    await choose(picker(), "Cloud box")
    expect(picker()?.textContent).toBe("Cloud box")
    expect(level()?.textContent).toBe("Wait for me")
    expect(autoPick()?.textContent).toContain("Only on Cloud box.")
    await choose(level(), "Pick after a wait")
    expect(fixture.decisions.kept("box")?.easyChoices).toBe("wait")
    expect(fixture.decisions.kept("local")?.easyChoices).toBe("wait")
    await choose(picker(), "Acme (offline)")
    expect(level()?.disabled).toBe(true)
  })

  it("[SETENV-004|test|offline-is-named] still names a missed change after leaving the page and coming back", async () => {
    await open(environmentsFixture(), "decisions")
    await choose(level(), "Wait for me")
    const nav = (label: string) =>
      [...document.querySelectorAll<HTMLButtonElement>(".settings-nav-item")].find(
        (each) => each.textContent === label,
      )
    await act(async () => nav("Appearance")?.click())
    expect(autoPick()).toBeNull()
    await act(async () => nav("Chat")?.click())
    await flush()
    expect(autoPick()?.textContent).toContain("Acme missed this change.")
  })

  it("keeps focus in place when an environment comes back with another value", async () => {
    const fixture = environmentsFixture()
    await open(fixture, "decisions")
    await choose(level(), "Wait for me")
    expect(document.activeElement).toBe(level())
    await act(async () => fixture.setOnline("org:acme", true))
    await flush()
    expect(level()?.textContent).toBe("Mixed")
    expect(document.activeElement).toBe(level())
  })

  it("refuses a cleared wait when its unit changes", async () => {
    const fixture = environmentsFixture()
    await open(fixture, "decisions")
    await choose(level(), "Pick after a wait")
    const amount = row("auto-pick-after")?.querySelector("input")
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
        amount,
        "",
      )
      amount?.dispatchEvent(new Event("input", { bubbles: true }))
    })
    await choose(
      row("auto-pick-after")?.querySelector<HTMLElement>("[data-auto-pick-unit]"),
      "hours",
    )
    expect(fixture.decisions.kept("local")?.easyAfterSeconds).toBe(300)
    expect(document.querySelector('[role="alert"]')?.textContent).toBe("1 to 24 hours.")
  })

  it("a pick keeps focus, and a search for something only This Mac has opens it there", async () => {
    await open(environmentsFixture(), "accounts")
    await choose(picker(), "Cloud box")
    expect(document.activeElement).toBe(picker())
    const search = (words: string) =>
      act(async () => {
        const input = document.querySelector<HTMLInputElement>(
          'input[aria-label="Search settings"]',
        )
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
          input,
          words,
        )
        input?.dispatchEvent(new Event("input", { bubbles: true }))
      })
    await search("voice")
    await act(async () =>
      document.querySelector<HTMLButtonElement>("#settings-results button")?.click(),
    )
    await flush()
    expect(picker()?.textContent).toBe("This Mac")
    expect(row("voice")).not.toBeNull()
    await search("")
    await page("Chat")
    expect(picker()?.textContent).toBe("Cloud box")
    await search("voice")
    await act(async () =>
      document.querySelector<HTMLButtonElement>("#settings-results button")?.click(),
    )
    await search("")
    await page("Agents")
    expect(picker()?.textContent).toBe("Cloud box")
  })

  it("[SETENV-005|test|one-page-follows-pick] an Accounts page starts on the workspace and reads the environment picked", async () => {
    const read = vi.fn(async (_id: string) => ({ state: "disconnected" as const }))
    const fixture = environmentsFixture((id) => ({
      nessaCloud: {
        pollMs: 2000,
        read: () => read(id),
        signIn: () => read(id),
        cancelSignIn: () => read(id),
        disconnect: () => read(id),
        open: () => {},
      },
    }))
    await open(fixture, "accounts")
    expect(picker()?.textContent).toBe("This Mac")
    expect(row("voice")).not.toBeNull()
    await choose(picker(), "Cloud box")
    expect(document.querySelector("#settings-heading")?.textContent).toBe("Accounts")
    expect(read).toHaveBeenCalledWith("box")
    expect(row("voice")).toBeNull()
  })

  it("Installed agents lists and enables the picked environment's own agents, not this Mac's", async () => {
    const answer = compiled as AgentsListDetailsResult
    const quokka = (enabled: boolean, mark: string): AgentDescription => ({
      ...(answer.items[0] as AgentDescription),
      name: "quokka",
      displayName: "Quokka",
      kind: "standard-acp",
      enabled,
      launch: { program: "quokka", arguments: ["acp"], launchDigest: mark.repeat(64) },
    })
    learnAgents({ ...answer, items: [...answer.items, quokka(false, "a")] })
    const setEnabled = vi.fn(async (_id: string, _agent: string, _digest?: string) => ({
      ok: true as const,
      enabled: true,
      gatewayEpoch: "box",
      snapshotId: 2,
    }))
    const fixture = environmentsFixture((id) => ({
      agentRuntimes: {
        recheck: async () => ({ ok: false, problem: { kind: "unanswered" } }),
        update: async () => ({ ok: false, problem: { kind: "unanswered" } }),
        setPath: async () => ({ ok: false, problem: { kind: "unanswered" } }),
        setEnabled: (agent, digest) => setEnabled(id, agent, digest),
      },
    }))
    const boxSays = (snapshotId: number, agent: AgentDescription) =>
      act(async () =>
        fixture
          .descriptionsOf("box")
          .learn({ gatewayEpoch: "box", snapshotId, items: [agent] }),
      )
    await boxSays(1, quokka(false, "b"))
    await open(fixture, "agents")
    await choose(picker(), "Cloud box")
    const quokkaRow = () =>
      document.querySelector<HTMLButtonElement>('[data-agent-runtime="quokka"]')
    expect(quokkaRow()?.textContent).toContain("Not enabled")
    await act(async () => quokkaRow()?.click())
    await act(async () =>
      [...document.querySelectorAll<HTMLButtonElement>('[role="dialog"] button')]
        .find((each) => each.textContent === "Enable")
        ?.click(),
    )
    await flush()
    expect(setEnabled).toHaveBeenCalledWith("box", "quokka", "b".repeat(64))
    expect(document.querySelector('[role="dialog"]')?.textContent).toContain("Enabling…")
    await boxSays(2, quokka(true, "b"))
    expect(quokkaRow()).toBeNull()
  })

  it("[SETENV-005|test|workspace-unchanged] picking an environment leaves the window's workspace as it was", async () => {
    const fixture = environmentsFixture()
    const before = fixture.workspace.snapshot().activeWorkspaceId
    await open(fixture, "accounts")
    await choose(picker(), "Cloud box")
    expect(fixture.workspace.snapshot().activeWorkspaceId).toBe(before)
  })

  it("is not on a page about this window", async () => {
    await open(environmentsFixture(), "light-or-dark")
    expect(picker()).toBeNull()
  })

  it("[SETENV-006|test|sidebar-hidden-closes] offers Close settings in the bar only while the sidebar is hidden", async () => {
    await open(environmentsFixture(), "decisions")
    const close = () =>
      document.querySelector<HTMLButtonElement>('[aria-label="Close settings"]')
    expect(close()).toBeNull()
    await act(async () =>
      document
        .querySelector<HTMLButtonElement>('[aria-controls="settings-sidebar"]')
        ?.click(),
    )
    await act(async () => close()?.click())
    expect(onClose).toHaveBeenCalledTimes(1)
  })
})

describe("the Tools page", () => {
  const way = (tool: string) =>
    document.querySelector(`[data-tool="${tool}"] [data-choice-trigger]`)?.textContent

  it("[PROJTOOLS-008|test|simple-mode-has-none] is not there in Simple mode", async () => {
    await open(environmentsFixture(), "agents")
    const pages = [...document.querySelectorAll(".settings-nav-item")]
    expect(pages.length).toBeGreaterThan(0)
    expect(pages.some((each) => each.textContent === "Tools")).toBe(false)
  })

  it("[PROJTOOLS-008|test|the-page] has each tool's usual way in every environment, and the switch", async () => {
    changeFeatures({ kind: "mode", mode: "advanced" })
    try {
      const fixture = environmentsFixture(undefined, "none")
      await open(fixture, "tools")
      await flush()
      expect([way("services"), way("keys"), way("database"), way("api")]).toEqual([
        "When it helps",
        "When it helps",
        "Mixed",
        "When it helps",
      ])
      const suggests = () =>
        document.querySelector<HTMLButtonElement>(
          '[data-setting="suggest-tools"] [role="switch"]',
        )
      expect(suggests()?.getAttribute("aria-checked")).toBe("true")
      await act(async () => suggests()?.click())
      await flush()
      expect(suggests()?.getAttribute("aria-checked")).toBe("false")
      for (const id of ["local", "box"])
        expect(await fixture.toolsOf[id]?.read({ gatewayId: id })).toMatchObject({
          suggestions: false,
        })
    } finally {
      changeFeatures({ kind: "mode", mode: "simple" })
    }
  })
})
