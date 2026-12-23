import { afterEach, expect, it } from "vitest"
import type { BrowserAgentChanged } from "@nessa/client/internal"
import {
  agentTabActive,
  applyAgentSignal,
  clearAgentTabs,
  followAgentTabs,
  holdAgentTab,
} from "./agent-activity"

const one = (tab: string, active: boolean): BrowserAgentChanged => ({
  tab,
  active,
  reset: false,
  tabs: [],
})

afterEach(() => {
  clearAgentTabs()
})

it("holds a tab until the last release and a reset clears it", () => {
  const first = holdAgentTab("web:1")
  const second = holdAgentTab("web:1")
  expect(agentTabActive("web:1")).toBe(true)
  first()
  expect(agentTabActive("web:1")).toBe(true)
  second()
  expect(agentTabActive("web:1")).toBe(false)
  applyAgentSignal(one("web:2", true))
  expect(agentTabActive("web:2")).toBe(true)
  applyAgentSignal(one("web:2", false))
  expect(agentTabActive("web:2")).toBe(false)
  applyAgentSignal(one("web:3", true))
  applyAgentSignal({ tab: "", active: false, reset: true, tabs: [] })
  expect(agentTabActive("web:3")).toBe(false)
  applyAgentSignal(one("web:3", true))
  expect(agentTabActive("web:3")).toBe(true)
})

it("a replaced client and a stopped follow release the tint", () => {
  let handler: ((signal: BrowserAgentChanged) => void) | undefined
  const stop = followAgentTabs(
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
  expect(agentTabActive("web:4")).toBe(true)
  stop()
  expect(agentTabActive("web:4")).toBe(false)
})

it("a reconnect clears a tint before the next socket replays one", () => {
  let state: ((next: { status: string }) => void) | undefined
  let handler: ((signal: BrowserAgentChanged) => void) | undefined
  const stop = followAgentTabs(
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
  expect(agentTabActive("web:1")).toBe(true)
  state?.({ status: "reconnecting" })
  expect(agentTabActive("web:1")).toBe(false)
  handler?.({ tab: "", active: false, reset: true, tabs: ["web:2"] })
  expect(agentTabActive("web:1")).toBe(false)
  expect(agentTabActive("web:2")).toBe(true)
  stop()
  expect(agentTabActive("web:2")).toBe(false)
})
