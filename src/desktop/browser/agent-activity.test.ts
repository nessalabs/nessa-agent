import { afterEach, expect, it } from "vitest"
import {
  agentTabActive,
  applyAgentSignal,
  clearAgentTabs,
  followAgentTabs,
  holdAgentTab,
} from "./agent-activity"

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
  applyAgentSignal({ tab: "web:2", active: true })
  expect(agentTabActive("web:2")).toBe(true)
  applyAgentSignal({ tab: "web:2", active: false })
  expect(agentTabActive("web:2")).toBe(false)
  applyAgentSignal({ tab: "web:3", active: true })
  applyAgentSignal({ tab: "", active: false, reset: true })
  expect(agentTabActive("web:3")).toBe(false)
  applyAgentSignal({ tab: "web:3", active: true })
  expect(agentTabActive("web:3")).toBe(true)
})

it("a replaced client and a stopped follow release the tint", () => {
  let handler:
    ((signal: { tab: string; active: boolean; reset?: boolean }) => void) | undefined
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
  handler?.({ tab: "web:4", active: true })
  expect(agentTabActive("web:4")).toBe(true)
  stop()
  expect(agentTabActive("web:4")).toBe(false)
})

it("a reconnect clears a tint before the next socket replays one", () => {
  let state: ((next: { status: string }) => void) | undefined
  let handler:
    | ((signal: {
        tab: string
        active: boolean
        reset?: boolean
        tabs?: string[]
      }) => void)
    | undefined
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
  handler?.({ tab: "web:1", active: true })
  expect(agentTabActive("web:1")).toBe(true)
  state?.({ status: "reconnecting" })
  expect(agentTabActive("web:1")).toBe(false)
  handler?.({ tab: "", active: false, reset: true, tabs: ["web:2"] })
  expect(agentTabActive("web:1")).toBe(false)
  expect(agentTabActive("web:2")).toBe(true)
  stop()
  expect(agentTabActive("web:2")).toBe(false)
})
