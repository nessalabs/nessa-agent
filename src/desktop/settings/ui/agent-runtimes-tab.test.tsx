// @vitest-environment jsdom
import type {
  AgentDescription,
  AgentRuntimeStatus,
  AgentsListDetailsResult,
} from "@nessa/client/internal"
import { act, useContext } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import compiled from "../../../../protocol/defaults/agents-described.json"
import { learnAgents } from "../../../onboarding/model/onboarding"
import { LOCAL_GATEWAY_ID, workspaceActions } from "../../workspace"
import { testStore } from "../../workspace/testing"
import type {
  AgentRuntimesGateway,
  EnableAnswer,
  PinAnswer,
  RecheckAnswer,
} from "../adapters/agent-runtimes-gateway"
import { AgentRuntimesProvider } from "./agent-runtimes-provider"
import { AgentRuntimesContext, type AgentRuntimesSource } from "./agent-runtimes-context"
import { AgentRuntimesTab } from "./agent-runtimes-tab"
import { SettingsHeaderPlace } from "./settings-controls"

let root: Root
let host: HTMLDivElement
let header: HTMLSpanElement
let store: ReturnType<typeof testStore>

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  header = document.createElement("span")
  document.body.append(header, host)
  root = createRoot(host)
  store = testStore()
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  document.body.innerHTML = ""
})

const status = (
  agent: string,
  generation: number,
  rest: Partial<AgentRuntimeStatus> = {},
): AgentRuntimeStatus => ({
  agent,
  state: "ready",
  provisional: false,
  pinned: false,
  generation,
  ...rest,
})

const listed = (gatewayEpoch: string, ...statuses: AgentRuntimeStatus[]) =>
  act(async () => {
    store.dispatch(
      workspaceActions.runtimesListed({
        gatewayId: LOCAL_GATEWAY_ID,
        runtimes: { gatewayEpoch, statuses },
      }),
    )
  })

const idle: AgentRuntimesGateway = {
  recheck: () => new Promise<RecheckAnswer>(() => undefined),
  update: () => new Promise<RecheckAnswer>(() => undefined),
  setPath: () => new Promise<PinAnswer>(() => undefined),
  setEnabled: () => new Promise<EnableAnswer>(() => undefined),
}

function render(
  gateway: AgentRuntimesGateway | undefined,
  pickFile?: () => Promise<string | null>,
) {
  let next = 0
  return act(async () =>
    root.render(
      <Provider store={store}>
        <AgentRuntimesProvider
          gateway={gateway}
          host={{ kind: "local", name: "this Mac" }}
          pickFile={pickFile}
          newId={() => `request-${++next}`}
        >
          <SettingsHeaderPlace.Provider value={header}>
            <AgentRuntimesTab />
          </SettingsHeaderPlace.Provider>
        </AgentRuntimesProvider>
      </Provider>,
    ),
  )
}

const row = (agent: string) =>
  host.querySelector<HTMLButtonElement>(`[data-agent-runtime="${agent}"]`)
const label = (agent: string) => row(agent)?.querySelector(".agent-runtime-words + *")
const dialog = () => document.querySelector<HTMLElement>('[role="dialog"]')
const button = (name: string, within: ParentNode = document) =>
  [...within.querySelectorAll<HTMLButtonElement>("button")].find(
    (each) =>
      each.textContent?.trim() === name || each.getAttribute("aria-label") === name,
  )
const click = (target: HTMLElement | null | undefined) =>
  act(async () => {
    target?.click()
  })

describe("Settings › Connections › Agents", () => {
  it("rests without a gateway", async () => {
    await render(undefined)
    expect(host.textContent).toContain("Connect a gateway to view agents.")
  })

  it("RUNUPD-020: gives every status one presentation", async () => {
    await render(idle)
    const words: Record<string, [Partial<AgentRuntimeStatus>, string]> = {
      claude: [{ state: "resolving" }, "Looking"],
      codex: [{ state: "ready", version: "1.0.0", path: "/usr/bin/codex" }, "Ready"],
      opencode: [{ state: "missing" }, "Not installed"],
      kiro: [{ state: "unresolved" }, "Can't check"],
      antigravity: [
        { state: "outdated", version: "1.0.0", required: "2.0.0" },
        "Needs update",
      ],
      a6: [{ state: "blocked" }, "Not supported"],
      a7: [{ state: "shadowed", newerPath: "/opt/new" }, "Older copy"],
      a8: [{ state: "invalid", invalidReason: "unsupported_shim" }, "Can't use"],
      a9: [{ state: "managed" }, "Provided"],
      a10: [{ state: "ready", provisional: true }, "Almost ready"],
    }
    await listed(
      "a",
      ...Object.entries(words).map(([agent, [rest]]) => status(agent, 1, rest)),
    )
    for (const [agent, [, word]] of Object.entries(words))
      expect(label(agent)?.textContent, agent).toBe(word)
  })

  it("HOSTRT-027/030: marks a row with notes and lists each note as one line", async () => {
    await render(idle)
    await listed(
      "a",
      status("claude", 1, {
        notes: [
          { kind: "anthropic_model_in_settings", names: ["ANTHROPIC_MODEL"] },
          { kind: "provider_credentials_in_shell", names: ["AWS_ACCESS_KEY_ID"] },
        ],
      }),
      status("codex", 1),
    )
    expect(row("claude")?.querySelector('[aria-label="Has notes"]')).not.toBeNull()
    expect(row("codex")?.querySelector('[aria-label="Has notes"]')).toBeNull()
    await click(row("claude"))
    const lines = [...(dialog()?.querySelectorAll('[aria-label="Notes"] li') ?? [])].map(
      (each) => each.textContent,
    )
    expect(lines).toEqual([
      "ANTHROPIC_MODEL in settings is ignored. Use modelOverrides.",
      "AWS_ACCESS_KEY_ID set only in your shell isn't passed on.",
    ])
  })

  it("RUNUPD-021: checks until a status at or after the answered generation, never going back", async () => {
    let answer: (value: RecheckAnswer) => void = () => undefined
    const recheck = vi.fn(
      () => new Promise<RecheckAnswer>((resolve) => (answer = resolve)),
    )
    await render({ ...idle, recheck })
    await listed("a", status("claude", 2, { state: "outdated", version: "1.0.0" }))
    await click(row("claude"))
    await click(button("Check again", dialog() ?? document))
    expect(recheck).toHaveBeenCalledWith("claude", "request-1")
    expect(label("claude")?.textContent).toBe("Checking")
    await act(async () =>
      answer({
        ok: true,
        gatewayEpoch: "a",
        generations: [{ agent: "claude", generation: 4 }],
      }),
    )
    expect(label("claude")?.textContent).toBe("Checking")
    await listed("a", status("claude", 3, { state: "outdated" }))
    expect(label("claude")?.textContent).toBe("Checking")
    await listed("a", status("claude", 4, { state: "ready", version: "2.0.0" }))
    expect(label("claude")?.textContent).toBe("Ready")
    await listed("a", status("claude", 3, { state: "outdated" }))
    expect(label("claude")?.textContent).toBe("Ready")
  })

  it("RUNUPD-021: waits for the restarted gateway that answered, then for its status", async () => {
    let answer: (value: RecheckAnswer) => void = () => undefined
    await render({
      ...idle,
      recheck: () => new Promise<RecheckAnswer>((resolve) => (answer = resolve)),
    })
    await listed("a", status("claude", 9, { state: "outdated" }))
    await click(button("Refresh", header))
    await act(async () =>
      answer({
        ok: true,
        gatewayEpoch: "b",
        generations: [{ agent: "claude", generation: 2 }],
      }),
    )
    expect(label("claude")?.textContent).toBe("Checking")
    await listed("b", status("claude", 1, { state: "resolving" }))
    expect(label("claude")?.textContent).toBe("Checking")
    await listed("b", status("claude", 2, { state: "ready" }))
    expect(label("claude")?.textContent).toBe("Ready")
  })

  it("says why a Re-check was refused and stops checking", async () => {
    await render({
      ...idle,
      recheck: async () => ({
        ok: false,
        problem: { kind: "rate-limited", retryAfterMs: 4200 },
      }),
    })
    await listed("a", status("claude", 1, { state: "missing" }))
    await click(button("Refresh", header))
    expect(host.textContent).toContain("Try again in 5 seconds.")
    expect(label("claude")?.textContent).toBe("Not installed")
  })

  it("RUNUPD-022: copies the command of an update Nessa can't run and runs nothing", async () => {
    const writeText = vi.fn(async () => undefined)
    Object.defineProperty(navigator, "clipboard", {
      value: { writeText },
      configurable: true,
    })
    const gateway = {
      ...idle,
      recheck: vi.fn(idle.recheck),
      update: vi.fn(idle.update),
      setPath: vi.fn(idle.setPath),
    }
    await render(gateway)
    await listed(
      "a",
      status("claude", 1, {
        state: "outdated",
        version: "1.0.0",
        required: "2.0.0",
        path: "/usr/local/bin/claude",
        updateCommand: "claude update",
      }),
    )
    await click(row("claude"))
    expect(dialog()?.textContent).toContain("claude update")
    await click(button("Copy command", dialog() ?? document))
    expect(writeText).toHaveBeenCalledWith("claude update")
    expect(gateway.recheck).not.toHaveBeenCalled()
    expect(gateway.update).not.toHaveBeenCalled()
    expect(button("Update", dialog() ?? document)).toBeUndefined()
    expect(gateway.setPath).not.toHaveBeenCalled()
  })

  const old = (generation: number, rest: Partial<AgentRuntimeStatus> = {}) =>
    status("kiro", generation, {
      state: "outdated",
      version: "2.36.0",
      required: "3.8.0",
      path: "/usr/bin/kiro-cli",
      updateCommand: "kiro-cli update",
      update: "possible",
      ...rest,
    })

  it("RUNUPD-026: Update updates every agent and says Updating until each has ended", async () => {
    let answer: (value: RecheckAnswer) => void = () => undefined
    const update = vi.fn(
      () => new Promise<RecheckAnswer>((resolve) => (answer = resolve)),
    )
    await render({ ...idle, update })
    await listed("a", status("claude", 1, { update: "possible" }), old(1))
    await click(button("Update", header))
    expect(update).toHaveBeenCalledWith(undefined, "request-1")
    expect(label("claude")?.textContent).toBe("Updating")
    expect(label("kiro")?.textContent).toBe("Updating")
    expect(button("Updating…", header)?.disabled).toBe(true)
    await act(async () =>
      answer({
        ok: true,
        gatewayEpoch: "a",
        generations: [{ agent: "kiro", generation: 2 }],
      }),
    )
    expect(label("claude")?.textContent).toBe("Ready")
    expect(label("kiro")?.textContent).toBe("Updating")
    await listed("a", old(2, { update: "running" }))
    expect(label("kiro")?.textContent).toBe("Updating")
    await listed("a", status("kiro", 3, { state: "resolving", update: "running" }))
    expect(label("kiro")?.textContent).toBe("Updating")
    await listed("a", old(4, { state: "ready", version: "3.14.0" }))
    expect(label("kiro")?.textContent).toBe("Ready")
    expect(button("Update", header)?.disabled).toBe(false)
    expect(update).toHaveBeenCalledTimes(1)
  })

  it("RUNUPD-026: an agent's dialog updates that agent alone and hides the command", async () => {
    const update = vi.fn(idle.update)
    await render({ ...idle, update })
    await listed("a", status("claude", 1, { update: "possible" }), old(1))
    await click(row("kiro"))
    expect(dialog()?.textContent).not.toContain("kiro-cli update")
    await click(button("Update", dialog() ?? document))
    expect(update).toHaveBeenCalledWith("kiro", "request-1")
    expect(label("claude")?.textContent).toBe("Ready")
    expect(button("Updating…", dialog() ?? document)?.disabled).toBe(true)
  })

  it("RUNUPD-026: a failed update says why, shows the command and can be tried again", async () => {
    await render(idle)
    await listed("a", old(3, { updateTrouble: "not_enough" }))
    expect(row("kiro")?.textContent).toContain("Update failed")
    await click(row("kiro"))
    expect(dialog()?.textContent).toContain("Still not ready after updating.")
    expect(dialog()?.textContent).toContain("kiro-cli update")
    expect(button("Update", dialog() ?? document)?.disabled).toBe(false)
  })

  it("RUNUPD-026: an update that left no program says that it failed", async () => {
    await render(idle)
    await listed("a", status("kiro", 3, { state: "missing", updateTrouble: "timed_out" }))
    expect(row("kiro")?.textContent).toContain("Update failed")
    expect(button("Update", header)?.disabled).toBe(true)
    await click(row("kiro"))
    expect(dialog()?.textContent).toContain("The update took too long.")
    expect(button("Update", dialog() ?? document)).toBeUndefined()
  })

  it("RUNUPD-026: a refused update stops saying Updating and says why", async () => {
    await render({
      ...idle,
      update: async () => ({ ok: false, problem: { kind: "not-updated" } }),
    })
    await listed("a", old(1))
    await click(button("Update", header))
    expect(host.textContent).toContain("Couldn't update. Try again.")
    expect(label("kiro")?.textContent).toBe("Needs update")
  })

  it("RUNUPD-026: a version newer than Nessa supports asks for no update", async () => {
    await render(idle)
    await listed(
      "a",
      status("opencode", 1, { state: "blocked", version: "1.19.4", required: "1.18.31" }),
    )
    expect(button("Update", header)?.disabled).toBe(true)
    await click(row("opencode"))
    expect(dialog()?.textContent).toContain("Nessa doesn't support this version yet.")
    expect(dialog()?.textContent).not.toContain("or newer")
    expect(button("Update", dialog() ?? document)).toBeUndefined()
  })

  it("pins the newer copy and waits for the status it started", async () => {
    let answer: (value: PinAnswer) => void = () => undefined
    const setPath = vi.fn(() => new Promise<PinAnswer>((resolve) => (answer = resolve)))
    await render({ ...idle, setPath })
    await listed(
      "a",
      status("kiro", 3, {
        state: "shadowed",
        path: "/usr/bin/kiro",
        newerPath: "/opt/kiro",
      }),
    )
    await click(row("kiro"))
    await click(button("Use newer copy", dialog() ?? document))
    expect(setPath).toHaveBeenCalledWith("kiro", "/opt/kiro", "request-1")
    await act(async () =>
      answer({
        ok: true,
        gatewayEpoch: "a",
        status: status("kiro", 4, { state: "ready", pinned: true, path: "/opt/kiro" }),
      }),
    )
    expect(label("kiro")?.textContent).toBe("Checking")
    await listed(
      "a",
      status("kiro", 4, { state: "ready", pinned: true, path: "/opt/kiro" }),
    )
    expect(label("kiro")?.textContent).toBe("Ready")
  })

  it("shows the gateway's reason when a chosen file is refused", async () => {
    await render(
      {
        ...idle,
        setPath: async () => ({
          ok: false,
          problem: { kind: "invalid", reason: "temporary_folder" },
        }),
      },
      async () => "/tmp/claude",
    )
    await listed("a", status("claude", 1, { state: "missing" }))
    await click(row("claude"))
    await click(button("Installed elsewhere? Choose the file", dialog() ?? document))
    expect(dialog()?.textContent).toContain("temporary folder")
    expect(label("claude")?.textContent).toBe("Not installed")
  })

  it("asks for a typed path where no picker exists", async () => {
    await render(idle)
    await listed("a", status("claude", 1, { state: "missing" }))
    await click(row("claude"))
    await click(button("Installed elsewhere? Type its path", dialog() ?? document))
    expect(dialog()?.querySelector("input")).not.toBeNull()
  })

  it("says it is looking until the gateway's first listing is held", async () => {
    await render(idle)
    expect(
      host.querySelector('[aria-label="Looking for agents on this Mac"]'),
    ).not.toBeNull()
    expect(button("Refresh", header)?.disabled).toBe(true)
    await listed("a", status("claude", 1))
    expect(host.querySelector("[data-agent-runtimes-skeleton]")).toBeNull()
  })

  it("RUNUPD-021: keeps one command per agent in flight", async () => {
    const recheck = vi.fn(() => new Promise<RecheckAnswer>(() => undefined))
    const setPath = vi.fn(() => new Promise<PinAnswer>(() => undefined))
    await render({ ...idle, recheck, setPath })
    await listed("a", status("claude", 1, { state: "ready", pinned: true, path: "/a" }))
    await click(row("claude"))
    await click(button("Check again", dialog() ?? document))
    expect(button("Find it automatically instead", dialog() ?? document)?.disabled).toBe(
      true,
    )
    expect(button("Type another path", dialog() ?? document)?.disabled).toBe(true)
    await click(button("Refresh", header))
    expect(recheck).toHaveBeenCalledTimes(1)
    expect(setPath).not.toHaveBeenCalled()
  })

  it("opens the typed path when the system's picker fails", async () => {
    await render(idle, () => Promise.reject(new Error("no picker")))
    await listed("a", status("claude", 1, { state: "missing" }))
    await click(row("claude"))
    await click(button("Installed elsewhere? Choose the file", dialog() ?? document))
    expect(dialog()?.querySelector("input")).not.toBeNull()
  })

  it("shows copied only once the clipboard took the command", async () => {
    const writeText = vi.fn(() => Promise.reject(new Error("denied")))
    Object.defineProperty(navigator, "clipboard", {
      value: { writeText },
      configurable: true,
    })
    await render(idle)
    await listed(
      "a",
      status("claude", 1, { state: "missing", installCommand: "install" }),
    )
    await click(row("claude"))
    await click(button("Copy command", dialog() ?? document))
    expect(writeText).toHaveBeenCalledWith("install")
    expect(button("Copied", dialog() ?? document)).toBeUndefined()
  })

  it("RUNUPD-021: the window refuses a second command while an agent is checking", async () => {
    const recheck = vi.fn(() => new Promise<RecheckAnswer>(() => undefined))
    const setPath = vi.fn(() => new Promise<PinAnswer>(() => undefined))
    let source: AgentRuntimesSource | undefined
    function Grab() {
      source = useContext(AgentRuntimesContext)
      return null
    }
    await act(async () =>
      root.render(
        <Provider store={store}>
          <AgentRuntimesProvider
            gateway={{ ...idle, recheck, setPath }}
            host={{ kind: "local", name: "this Mac" }}
            newId={() => "request"}
          >
            <Grab />
          </AgentRuntimesProvider>
        </Provider>,
      ),
    )
    await listed("a", status("claude", 1))
    const grabbed = source
    let second: unknown
    await act(async () => {
      void grabbed?.recheck("claude")
      second = await grabbed?.choosePath("claude", "/opt/claude")
    })
    expect(second).toEqual({ kind: "in-progress" })
    expect(recheck).toHaveBeenCalledTimes(1)
    expect(setPath).not.toHaveBeenCalled()
  })

  it("stops checking when the gateway port itself fails", async () => {
    await render({ ...idle, recheck: () => Promise.reject(new Error("broken")) })
    await listed("a", status("claude", 1))
    await click(button("Refresh", header))
    expect(label("claude")?.textContent).toBe("Ready")
    expect(host.textContent).toContain("Couldn't reach the gateway")
  })
})

describe("AGENT-042: enabling a catalog agent from Settings", () => {
  const digest = (mark: string) => mark.repeat(64)
  const quokka = (enabled: boolean, mark = "a"): AgentDescription => ({
    ...(compiled.items[0] as AgentDescription),
    name: "quokka",
    displayName: "Quokka",
    kind: "standard-acp",
    enabled,
    launch: { program: "quokka", arguments: ["acp"], launchDigest: digest(mark) },
  })
  const describe = (gatewayEpoch: string, snapshotId: number, agent: AgentDescription) =>
    act(async () =>
      learnAgents({
        ...(compiled as AgentsListDetailsResult),
        gatewayEpoch,
        snapshotId,
        items: [...(compiled as AgentsListDetailsResult).items, agent],
      }),
    )
  const offered = () => {
    const shown = row("quokka")
    return shown?.textContent?.includes("Not enabled") ? shown : null
  }

  it("enables the launch it showed and says Enabling… until the window sees it", async () => {
    let answer: (value: EnableAnswer) => void = () => undefined
    const setEnabled = vi.fn(
      () => new Promise<EnableAnswer>((resolve) => (answer = resolve)),
    )
    await render({ ...idle, setEnabled })
    await describe("enable-a", 1, quokka(false))
    await listed("enable-a", status("quokka", 1, { state: "ready", path: "/q" }))
    expect(offered()).not.toBeNull()
    await click(offered())
    expect(dialog()?.textContent).toContain("quokka acp")
    await click(button("Enable", dialog() ?? document))
    expect(setEnabled).toHaveBeenCalledWith("quokka", digest("a"), "request-1")
    await act(async () =>
      answer({ ok: true, enabled: true, gatewayEpoch: "enable-a", snapshotId: 2 }),
    )
    expect(button("Enabling…", dialog() ?? document)?.disabled).toBe(true)
    await describe("enable-a", 1, quokka(false))
    expect(button("Enabling…", dialog() ?? document)).toBeDefined()
    await describe("enable-a", 2, quokka(true))
    expect(dialog()).toBeNull()
    expect(row("quokka")).not.toBeNull()
    expect(offered()).toBeNull()
  })

  it("says the command changed and shows the new one", async () => {
    const setEnabled = vi.fn(async (): Promise<EnableAnswer> => ({
      ok: false,
      problem: { kind: "launch-changed" },
    }))
    await render({ ...idle, setEnabled })
    await describe("enable-b", 1, quokka(false))
    await click(offered())
    await click(button("Enable", dialog() ?? document))
    expect(dialog()?.textContent).toContain("Its command changed. Enable it again.")
    await describe("enable-b", 2, {
      ...quokka(false, "b"),
      launch: { program: "quokka", arguments: ["serve"], launchDigest: digest("b") },
    })
    expect(dialog()?.textContent).toContain("quokka serve")
    await click(button("Enable", dialog() ?? document))
    expect(setEnabled).toHaveBeenLastCalledWith("quokka", digest("b"), "request-2")
  })

  it("turns into the member view when the gateway refuses a member", async () => {
    const setEnabled = vi.fn(async (): Promise<EnableAnswer> => ({
      ok: false,
      problem: { kind: "not_allowed" },
    }))
    await render({ ...idle, setEnabled })
    await describe("enable-c", 1, quokka(false))
    await click(offered())
    await click(button("Enable", dialog() ?? document))
    expect(dialog()?.textContent).toContain("Only an admin can enable it.")
    expect(button("Enable", dialog() ?? document)).toBeUndefined()
  })

  it("turns an enabled catalog agent off", async () => {
    const setEnabled = vi.fn(async (): Promise<EnableAnswer> => ({
      ok: true,
      enabled: false,
      gatewayEpoch: "enable-d",
      snapshotId: 1,
    }))
    await render({ ...idle, setEnabled })
    await describe("enable-d", 1, quokka(true))
    await listed("enable-d", status("quokka", 1, { state: "ready", path: "/q" }))
    expect(row("quokka")?.textContent).toContain("From the catalog")
    await click(row("quokka"))
    await click(button("Turn off Quokka on this Mac", dialog() ?? document))
    expect(setEnabled).toHaveBeenCalledWith("quokka", undefined, "request-1")
    await describe("enable-d", 2, quokka(false))
    expect(dialog()).toBeNull()
    expect(offered()).not.toBeNull()
  })

  it("leaves another dialog open and says a refusal that lands after closing", async () => {
    let answer: (value: EnableAnswer) => void = () => undefined
    const setEnabled = vi.fn(
      () => new Promise<EnableAnswer>((resolve) => (answer = resolve)),
    )
    await render({ ...idle, setEnabled })
    await describe("enable-e", 1, quokka(false))
    await listed("enable-e", status("claude", 1, { state: "ready", path: "/c" }))
    await click(offered())
    await click(button("Enable", dialog() ?? document))
    await click(button("Not now", dialog() ?? document))
    await click(row("claude"))
    await act(async () => answer({ ok: false, problem: { kind: "not-saved" } }))
    expect(dialog()?.textContent).toContain("Claude")
    expect(host.textContent).toContain("Couldn't save. Try again.")
  })

  it("says a refusal on the tab when the same agent's dialog was opened again", async () => {
    let answer: (value: EnableAnswer) => void = () => undefined
    const setEnabled = vi.fn(
      () => new Promise<EnableAnswer>((resolve) => (answer = resolve)),
    )
    await render({ ...idle, setEnabled })
    await describe("enable-f", 1, quokka(false))
    await click(offered())
    await click(button("Enable", dialog() ?? document))
    await click(button("Not now", dialog() ?? document))
    await click(offered())
    await act(async () => answer({ ok: false, problem: { kind: "not-saved" } }))
    expect(host.textContent).toContain("Couldn't save. Try again.")
  })

  it("says a Turn off refusal on the tab once its dialog has closed", async () => {
    let answer: (value: EnableAnswer) => void = () => undefined
    const setEnabled = vi.fn(
      () => new Promise<EnableAnswer>((resolve) => (answer = resolve)),
    )
    await render({ ...idle, setEnabled })
    await describe("enable-g", 1, quokka(true))
    await listed("enable-g", status("quokka", 1, { state: "ready", path: "/q" }))
    await click(row("quokka"))
    await click(button("Turn off Quokka on this Mac", dialog() ?? document))
    await click(
      button("Done", dialog() ?? document) ?? button("Close", dialog() ?? document),
    )
    await act(async () => answer({ ok: false, problem: { kind: "not_allowed" } }))
    expect(dialog()).toBeNull()
    expect(host.textContent).toContain("Only an admin can change this.")
  })
})
