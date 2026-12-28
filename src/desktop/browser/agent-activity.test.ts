import { expect, it } from "vitest"
import type { BrowserAgentChanged } from "@nessa/client/internal"
import { createAgentTabs } from "./agent-activity"

const one = (tab: string, active: boolean): BrowserAgentChanged => ({
  tab,
  active,
  reset: false,
  tabs: [],
})

it("holds a tab until the last release and a reset clears it", () => {
  const agentTabs = createAgentTabs()
  const first = agentTabs.hold("web:1")
  const second = agentTabs.hold("web:1")
  expect(agentTabs.active("web:1")).toBe(true)
  first()
  expect(agentTabs.active("web:1")).toBe(true)
  second()
  expect(agentTabs.active("web:1")).toBe(false)
  agentTabs.applySignal(one("web:2", true))
  expect(agentTabs.active("web:2")).toBe(true)
  agentTabs.applySignal(one("web:2", false))
  expect(agentTabs.active("web:2")).toBe(false)
  agentTabs.applySignal(one("web:3", true))
  agentTabs.applySignal({ tab: "", active: false, reset: true, tabs: [] })
  expect(agentTabs.active("web:3")).toBe(false)
  agentTabs.applySignal(one("web:3", true))
  expect(agentTabs.active("web:3")).toBe(true)
})

it("a replaced client and a stopped follow release the tint", () => {
  const agentTabs = createAgentTabs()
  let handler: ((signal: BrowserAgentChanged) => void) | undefined
  const stop = agentTabs.follow(
    (listener) => {
      listener(undefined)
      return () => {}
    },
    (_client, next) => {
      handler = next
      return () => {
        handler = undefined
      }
    },
    () => () => {},
  )
  handler?.(one("web:4", true))
  expect(agentTabs.active("web:4")).toBe(true)
  stop()
  expect(agentTabs.active("web:4")).toBe(false)
})

it("a reconnect clears a tint before the next socket replays one", () => {
  const agentTabs = createAgentTabs()
  let state: ((next: { status: string }) => void) | undefined
  let handler: ((signal: BrowserAgentChanged) => void) | undefined
  const stop = agentTabs.follow(
    (listener) => {
      listener(undefined)
      return () => {}
    },
    (_client, next) => {
      handler = next
      return () => {
        handler = undefined
      }
    },
    (_client, next) => {
      state = next
      return () => {
        state = undefined
      }
    },
  )
  handler?.(one("web:1", true))
  expect(agentTabs.active("web:1")).toBe(true)
  state?.({ status: "reconnecting" })
  expect(agentTabs.active("web:1")).toBe(false)
  handler?.({ tab: "", active: false, reset: true, tabs: ["web:2"] })
  expect(agentTabs.active("web:1")).toBe(false)
  expect(agentTabs.active("web:2")).toBe(true)
  stop()
  expect(agentTabs.active("web:2")).toBe(false)
})
