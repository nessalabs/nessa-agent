// @vitest-environment jsdom
/**
 * Settings › Advanced › Mock agents: the rows rest without a gateway, show
 * the stored choice beside what this run started from, and send a change.
 */
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type {
  LaunchSourceRow,
  LaunchSourcesGateway,
} from "../adapters/launch-sources-gateway"
import { LaunchSourceRows } from "./launch-source-rows"
import { LaunchSourcesProvider } from "./settings-wiring"

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const row = (id: string) => host.querySelector(`[data-setting="${id}"]`)
const toggle = (id: string) =>
  row(id)?.querySelector<HTMLButtonElement>('[role="switch"]')

function render(gateway: LaunchSourcesGateway | undefined) {
  return act(async () =>
    root.render(
      <LaunchSourcesProvider gateway={gateway}>
        <LaunchSourceRows />
      </LaunchSourcesProvider>,
    ),
  )
}

it("rests when this window has no gateway", async () => {
  await render(undefined)
  expect(row("mock-agents")?.textContent).toContain("Not available in this window.")
  expect(row("claude-launch-source")).toBeNull()
})

it("stores a choice, says it waits for a restart and offers Restart Nessa", async () => {
  let rows: LaunchSourceRow[] = [
    { agent: "claude", name: "Claude", stored: "default", started: "default" },
    { agent: "codex", name: "Codex", stored: "mock", started: "mock" },
    { agent: "kiro", name: "Kiro", stored: "mock", started: "mockMissing" },
  ]
  const sent: unknown[] = []
  const gateway: LaunchSourcesGateway = {
    read: () => Promise.resolve({ ok: true, rows: [...rows] }),
    set: (agent, source) => {
      sent.push({ agent, source })
      rows = rows.map((each) =>
        each.agent === agent ? { ...each, stored: source } : each,
      )
      return Promise.resolve({ ok: true, applied: true })
    },
    onReconnected: () => () => {},
    apply: () => Promise.resolve({ ok: true, restarting: false }),
  }
  await render(gateway)
  await act(async () => {})
  expect(toggle("claude-launch-source")?.getAttribute("aria-checked")).toBe("false")
  expect(row("codex-launch-source")?.textContent).toContain("Running the mock")
  expect(row("kiro-launch-source")?.textContent).toContain("Mock not found")
  expect(row("launch-source-restart")).toBeNull()
  await act(async () => toggle("claude-launch-source")?.click())
  await act(async () => {})
  expect(sent).toEqual([{ agent: "claude", source: "mock" }])
  expect(toggle("claude-launch-source")?.getAttribute("aria-checked")).toBe("true")
  expect(row("claude-launch-source")?.textContent).toContain("Mock after restart")
  expect(row("launch-source-restart")).not.toBeNull()
})

it("shows what the gateway stored when a change is refused", async () => {
  const gateway: LaunchSourcesGateway = {
    read: () =>
      Promise.resolve({
        ok: true,
        rows: [
          { agent: "claude", name: "Claude", stored: "default", started: "default" },
        ],
      }),
    set: () => Promise.resolve({ ok: false }),
    onReconnected: () => () => {},
    apply: () => Promise.resolve({ ok: false }),
  }
  await render(gateway)
  await act(async () => {})
  await act(async () => toggle("claude-launch-source")?.click())
  await act(async () => {})
  expect(toggle("claude-launch-source")?.getAttribute("aria-checked")).toBe("false")
  expect(row("claude-launch-source")?.textContent).toContain("Couldn’t change this")
})

it("keeps a confirmed change when the read after it fails", async () => {
  let reads = 0
  const gateway: LaunchSourcesGateway = {
    read: () =>
      ++reads === 1
        ? Promise.resolve({
            ok: true,
            rows: [
              { agent: "claude", name: "Claude", stored: "default", started: "default" },
            ],
          })
        : Promise.resolve({ ok: false }),
    set: () => Promise.resolve({ ok: true, applied: true }),
    onReconnected: () => () => {},
    apply: () => Promise.resolve({ ok: false }),
  }
  await render(gateway)
  await act(async () => {})
  await act(async () => toggle("claude-launch-source")?.click())
  await act(async () => {})
  expect(toggle("claude-launch-source")?.getAttribute("aria-checked")).toBe("true")
  expect(row("claude-launch-source")?.textContent).toContain("Mock after restart")
  expect(row("launch-source-restart")).not.toBeNull()
})

it("asks the gateway to restart and reads it again until the agent runs its choice", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout"] })
  try {
    let started: "default" | "mock" = "default"
    const applied: string[] = []
    const gateway: LaunchSourcesGateway = {
      read: () =>
        Promise.resolve({
          ok: true,
          rows: [{ agent: "claude", name: "Claude", stored: "mock", started }],
        }),
      set: () => Promise.resolve({ ok: true, applied: true }),
      onReconnected: () => () => {},
      apply: (requestId) => {
        applied.push(requestId)
        return Promise.resolve({ ok: true, restarting: true })
      },
    }
    await render(gateway)
    await act(async () => {})
    const button = () =>
      host.querySelector<HTMLButtonElement>('[data-action="apply-launch-sources"]')
    await act(async () => button()?.click())
    expect(applied).toHaveLength(1)
    expect(row("launch-source-restart")?.textContent).toContain("Restarting")
    expect(button()?.disabled).toBe(true)
    started = "mock"
    await act(async () => vi.advanceTimersByTimeAsync(1_000))
    expect(row("claude-launch-source")?.textContent).toContain("Running the mock")
    expect(row("launch-source-restart")).toBeNull()
  } finally {
    vi.useRealTimers()
  }
})

it("reads the rows again when the gateway connection comes back", async () => {
  let rows: LaunchSourceRow[] = [
    { agent: "codex", name: "Codex", stored: "mock", started: "default" },
  ]
  const listeners = new Set<() => void>()
  const gateway: LaunchSourcesGateway = {
    read: () => Promise.resolve({ ok: true, rows }),
    set: () => Promise.resolve({ ok: true, applied: true }),
    onReconnected: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    apply: () => Promise.resolve({ ok: true, restarting: true }),
  }
  await render(gateway)
  expect(row("codex-launch-source")?.textContent).toContain("Mock after restart")
  rows = [{ agent: "codex", name: "Codex", stored: "mock", started: "mock" }]
  await act(async () => {
    for (const listener of listeners) listener()
  })
  expect(row("codex-launch-source")?.textContent).toContain("Running the mock")
  await act(async () => root.unmount())
  expect(listeners.size).toBe(0)
  root = createRoot(host)
})
