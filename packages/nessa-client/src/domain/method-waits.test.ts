import { expect, it } from "vitest"
import {
  mcpAppCallTiming,
  mcpServerInspect,
  ProductMethod,
} from "../generated/product.js"
import {
  conversationDeleteTimeoutMs,
  conversationWorkspaceTimeoutMs,
} from "./agent-budgets.js"
import { longestWait } from "./method-waits.js"

const wait = (method: string, params: unknown = {}) => longestWait(method, params)

it("[GROUPS-004|test|same-as-before] gives each slow method the time it had, and no other", () => {
  const slow = Object.fromEntries(
    Object.values(ProductMethod)
      .map((method) => [method, longestWait(method, {})])
      .filter(([, ms]) => ms !== undefined),
  )
  expect(slow).toEqual({
    "conversation.delete": conversationDeleteTimeoutMs,
    "agents.subscribe": 45_000,
    "artifact.subscribe": 45_000,
    "issue.subscribe": 45_000,
    "conversation.subscribe": 45_000,
    "conversation.subscribeList": 45_000,
    "conversation.subscribeEvents": 45_000,
    "conversation.peek": 45_000,
    "conversation.recordsHead": 45_000,
    "conversation.recordsPage": 45_000,
    "conversation.catalogueHead": 45_000,
    "conversation.catalogueManifest": 45_000,
    "conversation.catalogueResolve": 45_000,
    "mcp.callTool": mcpAppCallTiming.callDeadlineMs,
    "mcp.readResource": mcpAppCallTiming.callDeadlineMs,
    "mcp.sendMessage": mcpAppCallTiming.callDeadlineMs,
    "mcp.updateModelContext": mcpAppCallTiming.callDeadlineMs,
    "mcpServers.inspect": mcpServerInspect.requestDeadlineMs,
    "page.publish": 120_000,
    "page.setAccess": 120_000,
    "page.publishDraft": 120_000,
    "page.copy": 120_000,
    "page.checkOut": 120_000,
    "cloud.boxes.create": 240_000,
    "cloud.boxes.ensure": 240_000,
    "cloud.boxes.wake": 150_000,
    "cloud.boxes.sleep": 60_000,
    "cloud.boxes.delete": 60_000,
    "compute.start": 2_700_000,
    "compute.addresses": 2_700_000,
    "compute.accounts": 150_000,
    "compute.connect": 150_000,
    "compute.disconnect": 150_000,
    "compute.offers": 150_000,
    "compute.groups": 150_000,
    "compute.group": 150_000,
    "compute.stop": 150_000,
    "compute.startJob": 150_000,
    "compute.readJob": 150_000,
    "compute.stopJob": 150_000,
  })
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
