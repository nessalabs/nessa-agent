import {
  mcpAppCallTiming,
  mcpServerInspect,
  passiveReadTiming,
} from "../generated/product.js"
import type { ProductMethods } from "../generated/product-methods.js"
import {
  conversationDeleteTimeoutMs,
  conversationWorkspaceTimeoutMs,
} from "./agent-budgets.js"

type Waits = {
  readonly [M in keyof ProductMethods]?:
    number | ((params: ProductMethods[M]["params"]) => number | undefined)
}

const passiveReadMs = passiveReadTiming.minRequestTimeoutMs
const appCallMs = mcpAppCallTiming.callDeadlineMs
const pageFilesMs = 120_000
const boxCreateMs = 240_000
const boxWakeMs = 150_000
const boxChangeMs = 60_000
const computeMs = 150_000
const computeStartMs = 45 * 60_000

const waits: Waits = {
  "conversation.create": ({ channelId, environment }) =>
    channelId !== undefined || environment === "boat:thread"
      ? conversationWorkspaceTimeoutMs
      : undefined,
  "agents.subscribe": passiveReadMs,
  "artifact.subscribe": passiveReadMs,
  "issue.subscribe": passiveReadMs,
  "conversation.subscribe": passiveReadMs,
  "conversation.subscribeList": passiveReadMs,
  "conversation.subscribeEvents": passiveReadMs,
  "conversation.delete": conversationDeleteTimeoutMs,
  "conversation.peek": passiveReadMs,
  "conversation.recordsHead": passiveReadMs,
  "conversation.recordsPage": passiveReadMs,
  "conversation.catalogueHead": passiveReadMs,
  "conversation.catalogueManifest": passiveReadMs,
  "conversation.catalogueResolve": passiveReadMs,
  "conversation.webhook.cursor": ({ includeSourceHead }) =>
    includeSourceHead ? passiveReadMs : undefined,
  "mcp.callTool": appCallMs,
  "mcp.readResource": appCallMs,
  "mcp.sendMessage": appCallMs,
  "mcp.updateModelContext": appCallMs,
  "mcpServers.inspect": mcpServerInspect.requestDeadlineMs,
  "page.publish": pageFilesMs,
  "page.setAccess": pageFilesMs,
  "page.publishDraft": pageFilesMs,
  "page.copy": pageFilesMs,
  "page.checkOut": pageFilesMs,
  "cloud.boxes.create": boxCreateMs,
  "cloud.boxes.ensure": boxCreateMs,
  "cloud.boxes.wake": boxWakeMs,
  "cloud.boxes.sleep": boxChangeMs,
  "cloud.boxes.delete": boxChangeMs,
  "compute.accounts": computeMs,
  "compute.connect": computeMs,
  "compute.disconnect": computeMs,
  "compute.offers": computeMs,
  "compute.groups": computeMs,
  "compute.group": computeMs,
  "compute.start": computeStartMs,
  "compute.stop": computeMs,
  "compute.addresses": computeStartMs,
  "compute.run": ({ seconds }) => seconds * 1000 + computeMs,
  "compute.startJob": computeMs,
  "compute.readJob": computeMs,
  "compute.stopJob": computeMs,
}

export function longestWait(method: string, params: unknown): number | undefined {
  const wait = Object.hasOwn(waits, method) ? waits[method as keyof Waits] : undefined
  const ms =
    typeof wait === "function"
      ? (wait as (params: unknown) => number | undefined)(params ?? {})
      : wait
  return Number.isFinite(ms) ? ms : undefined
}
