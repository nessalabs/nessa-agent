// @vitest-environment jsdom
/**
 * The agents this run starts from their mocks are read again when the
 * gateway's connection comes back, as it does after a restart.
 */
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import type {
  LaunchSourceRow,
  LaunchSourcesGateway,
} from "../adapters/launch-sources-gateway"
import { LaunchSourcesProvider } from "./settings-wiring"
import { useMockedAgents } from "./use-mocked-agents"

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

function Mocked() {
  return <output>{[...useMockedAgents()].join(",")}</output>
}

it("reads again when the connection comes back after a restart", async () => {
  let rows: LaunchSourceRow[] = [
    { agent: "claude", name: "Claude", stored: "mock", started: "default" },
  ]
  const listeners = new Set<() => void>()
  const gateway: LaunchSourcesGateway = {
    read: () => Promise.resolve({ ok: true, rows }),
    set: () => Promise.resolve({ ok: true, applied: true }),
    apply: () => Promise.resolve({ ok: true, restarting: true }),
    onReconnected: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
  }
  await act(async () =>
    root.render(
      <LaunchSourcesProvider gateway={gateway}>
        <Mocked />
      </LaunchSourcesProvider>,
    ),
  )
  expect(host.textContent).toBe("")
  rows = [{ agent: "claude", name: "Claude", stored: "mock", started: "mock" }]
  await act(async () => {
    for (const listener of listeners) listener()
  })
  expect(host.textContent).toBe("claude")
  await act(async () => root.unmount())
  expect(listeners.size).toBe(0)
  root = createRoot(host)
})
