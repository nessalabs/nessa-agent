import { describe, expect, it } from "vitest"
import { chatRoutes, knownAs, runsOn, type ChatPlace } from "./chat-place"
import { LOCAL_GATEWAY_ID, qualifyEntityId } from "./gateway-id"

const boxes = new Map([["box-1", "gw-box"]])
const THERE = qualifyEntityId("gw-box", "c1")

const place = (work: ChatPlace["work"]): ChatPlace => ({
  sessionId: "c1",
  work,
  boxId: work === "here" ? null : "box-1",
  trouble: null,
  told: null,
})

describe("CHATMOVE-009: a chat keeps its id wherever it runs", () => {
  it.each([
    ["here", LOCAL_GATEWAY_ID],
    ["going", LOCAL_GATEWAY_ID],
    ["there", "gw-box"],
    ["returning", "gw-box"],
  ] as const)("a chat that is %s runs on %s", (work, gatewayId) => {
    const routes = chatRoutes([place(work)], boxes)
    expect(runsOn(routes, "c1")).toEqual({ gatewayId, rawId: "c1" })
    expect(knownAs(routes, "gw-box", "c1")).toBe("c1")
    expect(knownAs(routes, LOCAL_GATEWAY_ID, "c1")).toBe("c1")
  })

  it("a chat on a box this window does not reach is asked at home", () => {
    const routes = chatRoutes([place("there")], new Map())
    expect(runsOn(routes, "c1").gatewayId).toBe(LOCAL_GATEWAY_ID)
  })

  it("leaves a chat that began on a box, or on another computer, alone", () => {
    const routes = chatRoutes([place("there")], boxes)
    expect(knownAs(routes, "gw-box", "c2")).toBe(qualifyEntityId("gw-box", "c2"))
    expect(knownAs(routes, "gw-team", "c1")).toBe(qualifyEntityId("gw-team", "c1"))
    expect(runsOn(routes, THERE)).toEqual({ gatewayId: "gw-box", rawId: "c1" })
  })
})
