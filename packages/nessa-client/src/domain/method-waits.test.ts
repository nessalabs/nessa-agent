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
    "sessions.delete": 243_000 + travelMs,
    "sessions.create": 363_000 + travelMs,
    "worktrees.getContents": 120_000 + travelMs,
    "worktrees.remove": 240_000 + travelMs,
    "worktrees.restore": 240_000 + travelMs,
    "sessions.fork": 363_000 + travelMs,
    "sessions.addNote": 363_000 + travelMs,
    "turns.stop": 363_000 + travelMs,
    "plugins.setSourceBlocked": 243_000 + travelMs,
    "plugins.uninstall": 243_000 + travelMs,
    "plugins.update": 243_000 + travelMs,
    "plugins.setPermission": 243_000 + travelMs,
    "plugins.stopSessions": 243_000 + travelMs,
    "plugins.revokeCredentials": 243_000 + travelMs,
    "sessions.send": 363_000 + travelMs,
    "sessions.steer": 363_000 + travelMs,
    "artifacts.create": 363_000 + travelMs,
    "sessions.startFresh": 363_000 + travelMs,
    "sessions.addWork": 120_000 + travelMs,
    "sessions.undoWork": 120_000 + travelMs,
    "sessions.reorderTurns": 363_000 + travelMs,
    "reviews.retry": 363_000 + travelMs,
    "turns.remove": 363_000 + travelMs,
    "sessions.close": 363_000 + travelMs,
    "sessions.resetSandbox": 363_000 + travelMs,
    "sessions.setApprovalMode": 363_000 + travelMs,
    "sessions.setModel": 363_000 + travelMs,
    "sessions.setAgent": 363_000 + travelMs,
    "projects.create": 90_000 + travelMs,
    "projects.packFolder": 120_000 + travelMs,
    "projects.writeFolderPack": 120_000 + travelMs,
    "localPages.request": 40_000 + travelMs,
    "changes.list": 60_000 + travelMs,
    "changes.listTurns": 60_000 + travelMs,
    "changes.readFile": 60_000 + travelMs,
    "changes.getGuide": 60_000 + travelMs,
    "pullGuides.get": 60_000 + travelMs,
    "changes.setGuide": 60_000 + travelMs,
    "folderCalls.take": 60_000 + travelMs,
    "sessionCopies.add": 125_000,
    "sessionCopies.close": 125_000,
    "sessionCopies.delete": 125_000,
    "sessionCopies.pack": 125_000,
    "sessionPlaces.move": 125_000,
    "handovers.listAsks": 125_000,
    "handovers.start": 125_000,
    "handovers.accept": 125_000,
    "handovers.decline": 125_000,
    "handovers.end": 125_000,
    "attachments.beginUpload": 60_000 + travelMs,
    "attachments.writeUpload": 180_000 + travelMs,
    "databases.list": 40_000 + travelMs,
    "databases.listTables": 40_000 + travelMs,
    "databases.listRows": 40_000 + travelMs,
    "databases.setBack": 60_000 + travelMs,
    "credentials.issue": 45_000,
    "sessions.getActiveTurn": 45_000,
    "sessions.getRecordsHead": 45_000,
    "sessions.listRecords": 45_000,
    "sessions.getCatalogHead": 45_000,
    "sessions.listCatalog": 45_000,
    "sessions.getCatalogEntry": 45_000,
    "mcpApps.callTool": mcpAppCallTiming.callDeadlineMs + travelMs,
    "mcpApps.getResource": mcpAppCallTiming.callDeadlineMs + travelMs,
    "mcpApps.sendMessage": mcpAppCallTiming.callDeadlineMs + travelMs,
    "mcpApps.setModelContext": mcpAppCallTiming.callDeadlineMs + travelMs,
    "mcpServers.check": mcpServerInspect.requestDeadlineMs + travelMs,
    "enterprise.join": 120_000 + travelMs,
    "enterprise.renewLink": 120_000 + travelMs,
    "mcpServers.save": 70_000 + travelMs,
    "mcpServers.delete": 70_000 + travelMs,
    "mcpServers.revoke": 70_000 + travelMs,
    "mcpServers.authorize": 120_000 + travelMs,
    "connectors.authorize": 120_000 + travelMs,
    "connectors.create": 70_000 + travelMs,
    "connectors.delete": 70_000 + travelMs,
    "connectors.revoke": 70_000 + travelMs,
    "github.listRepositories": 120_000 + travelMs,
    "github.getFeed": 120_000 + travelMs,
    "github.listIssues": 120_000 + travelMs,
    "github.getDescription": 120_000 + travelMs,
    "github.findPull": 120_000 + travelMs,
    "github.getPull": 120_000 + travelMs,
    "github.listPullFiles": 120_000 + travelMs,
    "github.mergePull": 120_000 + travelMs,
    "github.createIssue": 120_000 + travelMs,
    "github.listComments": 120_000 + travelMs,
    "github.addComment": 120_000 + travelMs,
    "github.addReaction": 120_000 + travelMs,
    "github.removeReaction": 120_000 + travelMs,
    "issues.getGithub": 120_000 + travelMs,
    "issues.setSource": 90_000 + travelMs,
    "issues.syncSource": 90_000 + travelMs,
    "issues.openSlot": 150_000 + travelMs,
    "issues.callSlot": 150_000 + travelMs,
    "issueProviders.check": 90_000 + travelMs,
    "issueProviders.closeIssue": 90_000 + travelMs,
    "github.getStatus": 150_000 + travelMs,
    "github.setLiveEvents": 150_000 + travelMs,
    "github.connect": 150_000 + travelMs,
    "github.cancelConnect": 150_000 + travelMs,
    "github.disconnect": 150_000 + travelMs,
    "pages.publish": 120_000 + travelMs,
    "pages.setAccess": 120_000 + travelMs,
    "pages.publishDraft": 120_000 + travelMs,
    "pages.copy": 120_000 + travelMs,
    "pages.createArtifact": 120_000 + travelMs,
    "boat.getStatus": 60_000 + travelMs,
    "boat.connect": 240_000 + travelMs,
    "boat.signIn": 60_000 + travelMs,
    "boat.cancelSignIn": 60_000 + travelMs,
    "boat.disconnect": 60_000 + travelMs,
    "agent37.connect": 150_000 + travelMs,
    "boxes.setProvider": 60_000 + travelMs,
    "awsSetup.begin": 150_000 + travelMs,
    "awsSetup.getGateway": 60_000 + travelMs,
    "boxes.create": 240_000 + travelMs,
    "boxes.ensure": 240_000 + travelMs,
    "boxes.wake": 150_000 + travelMs,
    "boxes.sleep": 60_000 + travelMs,
    "boxes.delete": 60_000 + travelMs,
    "boxes.remove": 60_000 + travelMs,
    "computeGroups.start": 2_700_000 + travelMs,
    "computeGroups.listAddresses": 2_700_000 + travelMs,
    "computeAccounts.list": 150_000 + travelMs,
    "computeAccounts.connect": 150_000 + travelMs,
    "computeAccounts.disconnect": 150_000 + travelMs,
    "computeOffers.list": 150_000 + travelMs,
    "computeGroups.list": 150_000 + travelMs,
    "computeGroups.get": 150_000 + travelMs,
    "computeGroups.stop": 150_000 + travelMs,
    "computeJobs.start": 150_000 + travelMs,
    "computeJobs.get": 150_000 + travelMs,
    "computeJobs.stop": 150_000 + travelMs,
    "messages.getAccess": 30_000 + travelMs,
    "messages.findPeople": 30_000 + travelMs,
    "messages.getPerson": 30_000 + travelMs,
    "messages.listTalks": 30_000 + travelMs,
    "messages.list": 30_000 + travelMs,
    "messages.send": 80_000 + travelMs,
    "simulators.list": 65_000 + travelMs,
    "simulators.getScreen": 400_000 + travelMs,
    "simulators.getPicture": 400_000 + travelMs,
    "simulators.watch": 400_000 + travelMs,
    "simulators.start": 500_000 + travelMs,
    "simulators.stop": 500_000 + travelMs,
    "simulators.tap": 400_000 + travelMs,
    "simulators.drag": 400_000 + travelMs,
    "simulators.touch": 400_000 + travelMs,
    "simulators.type": 400_000 + travelMs,
    "simulators.press": 400_000 + travelMs,
    "simulators.fold": 400_000 + travelMs,
    "simulators.getLook": 400_000 + travelMs,
    "simulators.turn": 400_000 + travelMs,
    "simulators.repair": 400_000 + travelMs,
    "simulators.setLook": 400_000 + travelMs,
    "simulators.install": 100_000 + travelMs,
    "simulators.cancelInstall": 130_000 + travelMs,
    "modelKeys.set": 60_000 + travelMs,
    "peerGateways.add": 60_000 + travelMs,
    "peerGateways.setCopied": 40_000 + travelMs,
    "peerGateways.remove": 40_000 + travelMs,
    "peerGateways.setRelay": 40_000 + travelMs,
    "vault.setPassphrase": 150_000 + travelMs,
    "vault.create": 150_000 + travelMs,
    "vault.unlock": 150_000 + travelMs,
    "vault.unlockWithRecoveryCode": 150_000 + travelMs,
    "workflows.runScript": 60_000 + travelMs,
  })
})

it("keeps the usual wait at half a minute", () => {
  expect(ordinaryWaitMs).toBe(30_000)
  expect(conversationWorkspaceTimeoutMs).toBe(368_000)
})

it("reads the parameters where they decide the wait", () => {
  expect(wait("computeGroups.runScript", { seconds: 60 })).toBe(210_000 + travelMs)
  expect(wait("issues.create", { startLead: {} })).toBe(conversationWorkspaceTimeoutMs)
  expect(wait("issues.create")).toBeUndefined()
  expect(wait("issues.setLead", { startLead: {} })).toBe(conversationWorkspaceTimeoutMs)
  expect(wait("issues.setLead", { sessionId: null })).toBeUndefined()
  expect(wait("issues.getGithub")).toBe(120_000 + travelMs)
  expect(wait("sessions.getWebhookCursor", { includeSourceHead: true })).toBe(45_000)
  expect(wait("sessions.getWebhookCursor")).toBeUndefined()
  expect(wait("sessions.getWebhookCursor", { includeSourceHead: false })).toBeUndefined()
})

it("has nothing to say about other methods or parameters it cannot read", () => {
  expect(wait("gateway.getHealth")).toBeUndefined()
  expect(wait("toString")).toBeUndefined()
  expect(longestWait("computeGroups.runScript", null)).toBeUndefined()
  expect(longestWait("computeGroups.runScript", undefined)).toBeUndefined()
  expect(wait("computeGroups.runScript", { seconds: "x" })).toBeUndefined()
})
