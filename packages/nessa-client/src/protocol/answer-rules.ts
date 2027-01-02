import type { ProductMethods } from "../generated/product-methods.js"
import type { CloudBoxCreateResult } from "../generated/product.js"
import {
  agentsDescribe,
  agentsList,
  agentRuntimeGenerations,
  agentsRuntimeStatus,
  agentsSetExecutablePath,
} from "./agents-validate.js"
import { credential, credentialPage } from "./answers/credentials.js"
import {
  agent37Status,
  boatStatus,
  cloudBox,
  devicesList,
  namedFields,
  nessaCloudHooks,
  nessaCloudStatus,
  webAddress,
} from "./answers/machines.js"
import {
  channel,
  channelPage,
  folderPiece,
  replyStyles,
  projectTools,
  stepAgents,
} from "./answers/projects.js"
import { previewTicket, terminal, terminalResumeState } from "./answers/terminals.js"
import { webhookCursor, webhookReset } from "./answers/webhook-cursors.js"
import {
  appPackage,
  appTransferWritten,
  changesPage,
  installedApp,
  issueSlot,
  mountedApp,
  updatedApp,
} from "./answers/work.js"
import { artifactReadRange, attachmentBegin } from "./attachment-validate.js"
import {
  conversationDecisions,
  conversationEarlier,
  conversationId,
  conversationList,
  conversationMessageReceipt,
  conversationMessageStatus,
  conversationObserve,
  conversationPeek,
  conversationShares,
  conversationView,
  decisionLog,
  decisionOverview,
  decisionShowAnyway,
  permissionReviewRange,
  projectRules,
} from "./conversation-validate.js"
import { githubConnection } from "./github-validate.js"
import { checkIssueSource, issueChildren, issueList } from "./issue-validate.js"
import { mcpCallToolResult, mcpReadResourceResult } from "./mcp-app-validate.js"
import { mcpServersInspectResult, mcpServersListResult } from "./mcp-servers-validate.js"
import {
  pairingApproveResult,
  pairingCreateResult,
  pairingOwnerStatus,
  pairingPendingResult,
  pairingTunnelResult,
} from "./pairing-validate.js"
import { brokenAnswer, fittingAnswer } from "./product-shape.js"
import { assertProductSessionReady } from "./validate.js"

type Sent<M extends keyof ProductMethods> = ProductMethods[M] extends { requestId: true }
  ? ProductMethods[M]["params"] & { readonly requestId: string }
  : ProductMethods[M]["params"]

type AnswerRules = {
  readonly [M in keyof ProductMethods]?: (
    answer: ProductMethods[M]["result"],
    sent: Sent<M>,
  ) => void
}

function same<Field extends string>(...fields: readonly Field[]) {
  return (
    answer: Readonly<Record<Field, unknown>>,
    sent: Readonly<Record<Field, unknown>>,
  ): void => {
    for (const field of fields)
      if (answer[field] !== sent[field])
        throw new Error(`the answer is for another ${field}`)
  }
}

const sameApp = same("pluginId")
const created = (answer: unknown, sent: { sessionId: string }): void =>
  void conversationId(answer, sent.sessionId)
const received = (answer: { turnId: string }, sent: { turnId: string }): void =>
  same("turnId")(answer, sent)
const createdBox = (answer: CloudBoxCreateResult): void => {
  cloudBox(answer.cloudBox)
  if (answer.cloudBox.state !== "running")
    throw new TypeError("Invalid created cloud box")
  namedFields(answer, ["credential"])
}
const reviewed = (answer: unknown, sent: { offset: number; maxBytes: number }): void =>
  void permissionReviewRange(answer, sent.offset, sent.maxBytes)
const transcribed = (
  answer: { sessionId: string; next?: number },
  sent: { sessionId: string; before?: number },
): void => {
  same("sessionId")(answer, sent)
  if (
    sent.before !== undefined &&
    answer.next !== undefined &&
    answer.next >= sent.before
  )
    throw new Error("Mismatched transcript page")
}

export const answerRules: AnswerRules = {
  "connection.get": assertProductSessionReady,
  "connection.refresh": assertProductSessionReady,

  "credentials.issue": (answer) => credential(answer.credential),
  "credentials.list": (answer, sent) => credentialPage(answer, sent.after),
  "credentials.revoke": same("credentialId"),

  "machines.getOverview": devicesList,
  "boat.getStatus": boatStatus,
  "boat.connect": boatStatus,
  "boat.signIn": boatStatus,
  "boat.cancelSignIn": boatStatus,
  "boat.disconnect": boatStatus,
  "agent37.getStatus": agent37Status,
  "agent37.connect": agent37Status,
  "agent37.disconnect": agent37Status,
  "boxes.list": ({ items: boxes }) => boxes.forEach(cloudBox),
  "boxes.create": createdBox,
  "boxes.ensure": createdBox,
  "boxes.wake": (answer) => namedFields(answer, ["boxId", "url"]),
  "boxes.sleep": (answer) => cloudBox(answer.cloudBox),
  "boxes.rename": (answer) => cloudBox(answer.cloudBox),
  "boxes.delete": same("boxId"),
  "boxes.remove": (answer, sent) => {
    same("requestId")(answer, sent)
    same("boxId")(answer, sent)
  },
  "cloud.getStatus": nessaCloudStatus,
  "cloud.signIn": nessaCloudStatus,
  "cloud.cancelSignIn": nessaCloudStatus,
  "cloud.disconnect": nessaCloudStatus,
  "webhooks.list": nessaCloudHooks,
  "webhooks.setSigningSecret": nessaCloudHooks,
  "webhooks.revoke": nessaCloudHooks,
  "webhooks.create": ({ hook }) => {
    if (!webAddress(hook.url)) throw new TypeError("Invalid Nessa Cloud webhook URL")
  },
  "pairings.create": pairingCreateResult,
  "pairings.list": pairingPendingResult,
  "pairings.get": pairingOwnerStatus,
  "pairings.approve": pairingApproveResult,
  "pairings.deny": pairingOwnerStatus,
  "pairings.cancel": pairingOwnerStatus,
  "pairings.getTunnel": pairingTunnelResult,
  "remoteGateways.getCredential": same("remoteGatewayId"),
  "remoteGateways.remove": same("remoteGatewayId"),

  "agents.list": agentsList,
  "agents.listDetails": agentsDescribe,
  "agents.listRuntimes": agentsRuntimeStatus,
  "agents.checkRuntimes": agentRuntimeGenerations,
  "agents.updateRuntimes": agentRuntimeGenerations,
  "agents.setExecutablePath": agentsSetExecutablePath,
  "agents.setEnabled": same("agent"),
  "agents.setNativeHooks": same("agent"),

  "projects.create": (answer) => channel(answer.project),
  "projects.setCoordinator": (answer) => channel(answer.project),
  "projects.setOwnBranches": (answer) => channel(answer.project),
  "projects.setDefaults": (answer) => channel(answer.project),
  "projects.setHome": (answer) => channel(answer.project),
  "projects.list": (answer, sent) => channelPage(answer, sent.after),
  "projects.readFolderPack": folderPiece,
  "projects.writeFolderPack": (answer, sent) => {
    if (answer.received > sent.size) throw new Error("Invalid channel seed response")
  },
  "projects.listRules": projectRules,
  "replyStyles.get": replyStyles,
  "replyStyles.set": replyStyles,
  "projectTools.get": projectTools,
  "projectTools.set": projectTools,
  "projectTools.setSuggestions": projectTools,
  "projectTools.answerSuggestion": projectTools,
  "stepAgents.get": stepAgents,
  "stepAgents.set": stepAgents,

  "plugins.createStarter": appPackage,
  "plugins.getPackage": appPackage,
  "plugins.getCatalogPackage": appPackage,
  "plugins.list": ({ items: apps }) => apps.forEach(installedApp),
  "plugins.install": ({ plugin: app }) => installedApp(app),
  "plugins.update": updatedApp,
  "plugins.setPinned": mountedApp,
  "plugins.uninstall": sameApp,
  "plugins.issueCredential": sameApp,
  "plugins.revokeCredentials": sameApp,
  "plugins.stopSessions": sameApp,
  "plugins.writeTransfer": appTransferWritten,
  "plugins.readTransfer": same("offset"),
  "changes.list": changesPage,
  "github.getStatus": githubConnection,
  "github.connect": githubConnection,
  "github.cancelConnect": githubConnection,
  "github.disconnect": githubConnection,
  "github.setLiveEvents": githubConnection,
  "issues.listChildren": issueChildren,
  "issues.list": issueList,
  "issues.getSource": checkIssueSource,
  "issues.setSource": checkIssueSource,
  "issues.openSlot": issueSlot,
  "mcpServers.list": mcpServersListResult,
  "mcpServers.check": mcpServersInspectResult,
  "mcpApps.callTool": mcpCallToolResult,
  "mcpApps.getResource": (answer, sent) => void mcpReadResourceResult(answer, sent.uri),
  "mcpApps.setModelContext": ({ applied }) => {
    if (!applied) throw new Error("Context update answered as not applied")
  },

  "terminals.open": (answer) => terminal(answer.terminal),
  "terminals.list": (answer) => answer.items.forEach(terminal),
  "terminals.getResumeSettings": terminalResumeState,
  "terminals.setResumeSettings": terminalResumeState,
  "terminals.deleteSaved": terminalResumeState,
  "previews.open": previewTicket,

  "attachments.beginUpload": (answer, sent) =>
    void attachmentBegin(answer, sent.requestId),
  "artifacts.read": (answer, sent) =>
    void artifactReadRange(
      answer,
      sent.offset,
      Math.min(sent.maxBytes, sent.size - sent.offset),
    ),

  "sessions.create": created,
  "sessions.fork": created,
  "sessions.get": (answer, sent) => void conversationView(answer, sent.sessionId),
  "sessions.getEarlier": (answer, sent) =>
    void conversationEarlier(answer, sent.sessionId),
  "sessions.list": (answer, sent) =>
    void conversationList(answer, sent.archived ?? false),
  "sessions.listAll": (answer, sent) =>
    void conversationObserve(answer, sent.archived ?? false),
  "sessions.send": received,
  "sessions.steer": received,
  "sessions.getActiveTurn": (answer, sent) =>
    void conversationPeek(answer, sent.sessionId),
  "sessions.addNote": conversationMessageReceipt,
  "sessions.getNote": conversationMessageStatus,
  "sessions.setModel": same("model"),
  "sessions.setApprovalMode": same("mode"),
  "gateway.setAutoContinue": same("enabled"),
  "reviews.read": reviewed,
  "questions.read": reviewed,
  "sessions.listDecisions": conversationDecisions,
  "decisions.listSettled": decisionLog,
  "decisions.getOverview": decisionOverview,
  "decisions.showAnyway": decisionShowAnyway,
  "grants.list": (answer, sent) => {
    conversationShares(answer)
    if (answer.items.length > sent.limit)
      throw new Error("Invalid conversation shares page")
  },
  "sessions.getIdentity": same("sessionId"),
  "sessions.getTranscript": transcribed,
  "sessions.searchTranscript": transcribed,
  "attachments.read": (answer, sent) => {
    same("attachmentId")(answer, sent)
    if (
      answer.offset !== (sent.offset ?? 0) ||
      (answer.nextOffset !== undefined &&
        (answer.nextOffset <= answer.offset || answer.nextOffset >= answer.size))
    )
      throw new Error("Mismatched attachment range")
  },
  "sessions.getWebhookCursor": webhookCursor,
  "sessions.resetWebhookCursor": webhookReset,
}

type AnyRule = (answer: unknown, sent: unknown) => void

function requestIdOf(value: unknown): unknown {
  return typeof value === "object" && value !== null && Object.hasOwn(value, "requestId")
    ? Reflect.get(value, "requestId")
    : undefined
}

function ownRequest(answer: unknown, sent: unknown): void {
  const asked = requestIdOf(sent)
  const answered = requestIdOf(answer)
  if (asked !== undefined && answered !== undefined && answered !== asked)
    throw new Error("the answer is for another requestId")
}

export function checkedAnswer(method: string, value: unknown, sent: unknown): unknown {
  const answer = fittingAnswer(method, value)
  try {
    ownRequest(answer, sent)
    if (Object.hasOwn(answerRules, method))
      (answerRules[method as keyof AnswerRules] as AnyRule)(answer, sent)
  } catch (cause) {
    const broken = cause instanceof Error ? cause.message : "it breaks a rule"
    throw brokenAnswer(method, broken, cause)
  }
  return answer
}
