// @vitest-environment jsdom
import type { AgentRuntimeStatus } from "@nessa/client"
import { act, useContext } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { LOCAL_GATEWAY_ID, workspaceActions } from "../../workspace"
import { testStore } from "../../workspace/testing"
import type {
  AgentRuntimesGateway,
  PinAnswer,
  RecheckAnswer,
} from "../adapters/agent-runtimes-gateway"
import { AgentRuntimesProvider } from "./agent-runtimes-provider"
import {
  AgentRuntimesContext,
  AgentRuntimesTab,
  type AgentRuntimesSource,
} from "./agent-runtimes-tab"

let root: Root
let host: HTMLDivElement
let store: ReturnType<typeof testStore>

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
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
  setPath: () => new Promise<PinAnswer>(() => undefined),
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
          <AgentRuntimesTab />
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
    expect(host.textContent).toContain("No gateway is connected")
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
    await listed(
      "a",
      status("codex", 2, { state: "ready", pinned: true, version: "1.0.0" }),
    )
    expect(row("codex")?.textContent).toContain("the copy you chose")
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
      "Keys set only in your shell aren't passed on. Use an AWS profile.",
    ])
    expect(dialog()?.textContent).not.toContain("AWS_ACCESS_KEY_ID")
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
    await click(host.querySelector<HTMLButtonElement>('[aria-label="Check all again"]'))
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
    await click(host.querySelector<HTMLButtonElement>('[aria-label="Check all again"]'))
    expect(host.textContent).toContain("Try again in 5 seconds.")
    expect(label("claude")?.textContent).toBe("Not installed")
  })

  it("RUNUPD-022: copies the catalog's command and runs nothing", async () => {
    const writeText = vi.fn(async () => undefined)
    Object.defineProperty(navigator, "clipboard", {
      value: { writeText },
      configurable: true,
    })
    const gateway = { recheck: vi.fn(idle.recheck), setPath: vi.fn(idle.setPath) }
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
    expect(gateway.setPath).not.toHaveBeenCalled()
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
    await click(button("Installed somewhere else? Choose the file", dialog() ?? document))
    expect(dialog()?.textContent).toContain("temporary folder")
    expect(label("claude")?.textContent).toBe("Not installed")
  })

  it("asks for a typed path where no picker exists", async () => {
    await render(idle)
    await listed("a", status("claude", 1, { state: "missing" }))
    await click(row("claude"))
    await click(button("Installed somewhere else? Type its path", dialog() ?? document))
    expect(dialog()?.querySelector("input")).not.toBeNull()
  })

  it("says it is looking until the gateway's first listing is held", async () => {
    await render(idle)
    expect(
      host.querySelector('[aria-label="Looking for agents on this Mac"]'),
    ).not.toBeNull()
    expect(button("Check all again", host)?.disabled).toBe(true)
    await listed("a", status("claude", 1))
    expect(host.querySelector("[data-agent-runtimes-skeleton]")).toBeNull()
  })

  it("RUNUPD-021: keeps one command per agent in flight", async () => {
    const recheck = vi.fn(() => new Promise<RecheckAnswer>(() => undefined))
    const setPath = vi.fn(() => new Promise<PinAnswer>(() => undefined))
    await render({ recheck, setPath })
    await listed("a", status("claude", 1, { state: "ready", pinned: true, path: "/a" }))
    await click(row("claude"))
    await click(button("Check again", dialog() ?? document))
    expect(button("Find it automatically instead", dialog() ?? document)?.disabled).toBe(
      true,
    )
    expect(button("Type another path", dialog() ?? document)?.disabled).toBe(true)
    await click(button("Check all again", host))
    expect(recheck).toHaveBeenCalledTimes(1)
    expect(setPath).not.toHaveBeenCalled()
  })

  it("opens the typed path when the system's picker fails", async () => {
    await render(idle, () => Promise.reject(new Error("no picker")))
    await listed("a", status("claude", 1, { state: "missing" }))
    await click(row("claude"))
    await click(button("Installed somewhere else? Choose the file", dialog() ?? document))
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
            gateway={{ recheck, setPath }}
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
    await click(button("Check all again", host))
    expect(label("claude")?.textContent).toBe("Ready")
    expect(host.textContent).toContain("couldn't reach the gateway")
  })
})
