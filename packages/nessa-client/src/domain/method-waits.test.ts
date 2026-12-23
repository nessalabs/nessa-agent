import { expect, it } from "vitest"
import { mcpAppCallTiming, mcpServerInspect } from "../generated/product.js"
import {
  conversationDeleteTimeoutMs,
  conversationWorkspaceTimeoutMs,
} from "./agent-budgets.js"
import { longestWait } from "./method-waits.js"

const wait = (method: string, params: unknown = {}) => longestWait(method, params)

it("[GROUPS-004|test|same-as-before] gives each slow method the time it had", () => {
  const all = (methods: string[]) => new Set(methods.map((method) => wait(method)))
  expect(wait("conversation.delete")).toBe(conversationDeleteTimeoutMs)
  expect(
    all([
      "conversation.peek",
      "conversation.recordsHead",
      "conversation.recordsPage",
      "conversation.catalogueHead",
      "conversation.catalogueManifest",
      "conversation.catalogueResolve",
    ]),
  ).toEqual(new Set([45_000]))
  expect(
    all([
      "mcp.callTool",
      "mcp.readResource",
      "mcp.sendMessage",
      "mcp.updateModelContext",
    ]),
  ).toEqual(new Set([mcpAppCallTiming.callDeadlineMs]))
  expect(wait("mcpServers.inspect")).toBe(mcpServerInspect.requestDeadlineMs)
  expect(
    all([
      "page.publish",
      "page.setAccess",
      "page.publishDraft",
      "page.copy",
      "page.checkOut",
    ]),
  ).toEqual(new Set([120_000]))
  expect(all(["cloud.boxes.create", "cloud.boxes.ensure"])).toEqual(new Set([240_000]))
  expect(wait("cloud.boxes.wake")).toBe(150_000)
  expect(all(["cloud.boxes.sleep", "cloud.boxes.delete"])).toEqual(new Set([60_000]))
  expect(all(["compute.start", "compute.addresses"])).toEqual(new Set([2_700_000]))
  expect(all(["compute.accounts", "compute.stop", "compute.readJob"])).toEqual(
    new Set([150_000]),
  )
})

it("reads the parameters where they decide the wait", () => {
  expect(wait("compute.run", { seconds: 60 })).toBe(210_000)
  expect(wait("conversation.create", { channelId: "c" })).toBe(
    conversationWorkspaceTimeoutMs,
  )
  expect(wait("conversation.create", { environment: "boat:thread" })).toBe(
    conversationWorkspaceTimeoutMs,
  )
  expect(wait("conversation.create", { environment: "local" })).toBeUndefined()
  expect(wait("conversation.webhook.cursor", { includeSourceHead: true })).toBe(45_000)
  expect(wait("conversation.webhook.cursor")).toBeUndefined()
})

it("has nothing to say about other methods or parameters it cannot read", () => {
  expect(wait("server.health")).toBeUndefined()
  expect(wait("toString")).toBeUndefined()
  expect(longestWait("compute.run", null)).toBeUndefined()
  expect(longestWait("compute.run", undefined)).toBeUndefined()
  expect(wait("compute.run", { seconds: "x" })).toBeUndefined()
})
