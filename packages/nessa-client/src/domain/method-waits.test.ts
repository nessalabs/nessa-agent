import { expect, it } from "vitest"
import {
  mcpAppCallTiming,
  mcpServerInspect,
  ProductMethod,
} from "../generated/product.js"
import { productTimeLimits } from "../generated/product-method-rules.js"
import {
  conversationWorkspaceTimeoutMs,
  longestWait,
  ordinaryWaitMs,
} from "./method-waits.js"

const { travelMs } = productTimeLimits

const wait = (method: string, params: unknown = {}) => longestWait(method, params)

it("[CONTRACT-022|test|a-client-waits-longer-than-the-gateway-works] waits longer than the gateway works on each slow method, and names no other", () => {
  const slow = Object.fromEntries(
    Object.values(ProductMethod)
      .map((method) => [method, longestWait(method, {})])
      .filter(([, ms]) => ms !== undefined),
  )
  expect(slow).toEqual({
    "conversation.delete": 243_000 + travelMs,
    "conversation.create": 363_000 + travelMs,
    "conversation.fork": 363_000 + travelMs,
    "conversation.message": 363_000 + travelMs,
    "conversation.stop": 363_000 + travelMs,
    "apps.blockSource": 243_000 + travelMs,
    "apps.uninstall": 243_000 + travelMs,
    "apps.update": 243_000 + travelMs,
    "apps.setPermission": 243_000 + travelMs,
    "apps.stop": 243_000 + travelMs,
    "apps.revokeCredentials": 243_000 + travelMs,
    "conversation.send": 363_000 + travelMs,
    "conversation.steer": 363_000 + travelMs,
    "artifact.save": 363_000 + travelMs,
    "conversation.startFresh": 363_000 + travelMs,
    "conversation.reorder": 363_000 + travelMs,
    "conversation.remove": 363_000 + travelMs,
    "conversation.close": 363_000 + travelMs,
    "conversation.resetSandbox": 363_000 + travelMs,
    "conversation.setApprovalMode": 363_000 + travelMs,
    "conversation.setModel": 363_000 + travelMs,
    "conversation.switchAgent": 363_000 + travelMs,
    "channel.create": 90_000 + travelMs,
    "channel.folderPack": 120_000 + travelMs,
    "channel.folderSeed": 120_000 + travelMs,
    "changes.read": 60_000 + travelMs,
    "changes.file": 60_000 + travelMs,
    "changes.guide.read": 60_000 + travelMs,
    "changes.guide.set": 60_000 + travelMs,
    "attachment.begin": 60_000 + travelMs,
    "attachment.write": 180_000 + travelMs,
    "conversation.subscribe": 45_000,
    "credential.issue": 45_000,
    "conversation.subscribeEvents": 45_000,
    "conversation.peek": 45_000,
    "conversation.recordsHead": 45_000,
    "conversation.recordsPage": 45_000,
    "conversation.catalogueHead": 45_000,
    "conversation.catalogueManifest": 45_000,
    "conversation.catalogueResolve": 45_000,
    "mcp.callTool": mcpAppCallTiming.callDeadlineMs + travelMs,
    "mcp.readResource": mcpAppCallTiming.callDeadlineMs + travelMs,
    "mcp.sendMessage": mcpAppCallTiming.callDeadlineMs + travelMs,
    "mcp.updateModelContext": mcpAppCallTiming.callDeadlineMs + travelMs,
    "mcpServers.inspect": mcpServerInspect.requestDeadlineMs + travelMs,
    "enterprise.join": 120_000 + travelMs,
    "enterprise.repin": 120_000 + travelMs,
    "mcpServers.save": 70_000 + travelMs,
    "mcpServers.remove": 70_000 + travelMs,
    "mcpServers.revoke": 70_000 + travelMs,
    "mcpServers.authorize": 120_000 + travelMs,
    "connector.authorize": 120_000 + travelMs,
    "connector.create": 70_000 + travelMs,
    "connector.remove": 70_000 + travelMs,
    "connector.revoke": 70_000 + travelMs,
    "github.repositories": 120_000 + travelMs,
    "github.feed": 120_000 + travelMs,
    "github.comments": 120_000 + travelMs,
    "github.addComment": 120_000 + travelMs,
    "github.reactComment": 120_000 + travelMs,
    "github.unreactComment": 120_000 + travelMs,
    "issue.readGithub": 120_000 + travelMs,
    "issue.setSource": 90_000 + travelMs,
    "issue.sync": 90_000 + travelMs,
    "issue.slot": 150_000 + travelMs,
    "issue.slotCall": 150_000 + travelMs,
    "providers.probe": 90_000 + travelMs,
    "providers.closeIssue": 90_000 + travelMs,
    "github.status": 150_000 + travelMs,
    "github.liveEvents": 150_000 + travelMs,
    "github.connect": 150_000 + travelMs,
    "github.cancel": 150_000 + travelMs,
    "github.disconnect": 150_000 + travelMs,
    "page.publish": 120_000 + travelMs,
    "page.setAccess": 120_000 + travelMs,
    "page.publishDraft": 120_000 + travelMs,
    "page.copy": 120_000 + travelMs,
    "page.checkOut": 120_000 + travelMs,
    "boat.status": 60_000 + travelMs,
    "boat.save": 240_000 + travelMs,
    "boat.signIn": 60_000 + travelMs,
    "boat.cancelSignIn": 60_000 + travelMs,
    "boat.disconnect": 60_000 + travelMs,
    "agent37.save": 150_000 + travelMs,
    "cloud.choose": 60_000 + travelMs,
    "cloud.aws.begin": 150_000 + travelMs,
    "cloud.aws.gateway": 60_000 + travelMs,
    "cloud.boxes.create": 240_000 + travelMs,
    "cloud.boxes.ensure": 240_000 + travelMs,
    "cloud.boxes.wake": 150_000 + travelMs,
    "cloud.boxes.sleep": 60_000 + travelMs,
    "cloud.boxes.delete": 60_000 + travelMs,
    "cloud.boxes.remove": 60_000 + travelMs,
    "compute.start": 2_700_000 + travelMs,
    "compute.addresses": 2_700_000 + travelMs,
    "compute.accounts": 150_000 + travelMs,
    "compute.connect": 150_000 + travelMs,
    "compute.disconnect": 150_000 + travelMs,
    "compute.offers": 150_000 + travelMs,
    "compute.groups": 150_000 + travelMs,
    "compute.group": 150_000 + travelMs,
    "compute.stop": 150_000 + travelMs,
    "compute.startJob": 150_000 + travelMs,
    "compute.readJob": 150_000 + travelMs,
    "compute.stopJob": 150_000 + travelMs,
    "modelAccount.setKey": 60_000 + travelMs,
    "peer.enroll": 60_000 + travelMs,
    "peer.follow": 40_000 + travelMs,
    "peer.forget": 40_000 + travelMs,
    "peer.relay": 40_000 + travelMs,
    "vault.changePassphrase": 150_000 + travelMs,
    "vault.setup": 150_000 + travelMs,
    "vault.unlock": 150_000 + travelMs,
    "vault.unlockWithRecoveryCode": 150_000 + travelMs,
  })
})

it("keeps the usual wait at half a minute", () => {
  expect(ordinaryWaitMs).toBe(30_000)
  expect(conversationWorkspaceTimeoutMs).toBe(368_000)
})

it("reads the parameters where they decide the wait", () => {
  expect(wait("compute.run", { seconds: 60 })).toBe(210_000 + travelMs)
  expect(wait("issue.create", { startLead: {} })).toBe(conversationWorkspaceTimeoutMs)
  expect(wait("issue.create")).toBeUndefined()
  expect(wait("issue.handOff", { startLead: {} })).toBe(conversationWorkspaceTimeoutMs)
  expect(wait("issue.handOff", { threadId: null })).toBeUndefined()
  expect(wait("issue.readGithub")).toBe(120_000 + travelMs)
  expect(wait("conversation.webhook.cursor", { includeSourceHead: true })).toBe(45_000)
  expect(wait("conversation.webhook.cursor")).toBeUndefined()
  expect(
    wait("conversation.webhook.cursor", { includeSourceHead: false }),
  ).toBeUndefined()
})

it("has nothing to say about other methods or parameters it cannot read", () => {
  expect(wait("server.health")).toBeUndefined()
  expect(wait("toString")).toBeUndefined()
  expect(longestWait("compute.run", null)).toBeUndefined()
  expect(longestWait("compute.run", undefined)).toBeUndefined()
  expect(wait("compute.run", { seconds: "x" })).toBeUndefined()
})
