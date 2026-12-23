import type { ProductMethods } from "../generated/product-methods.js"
import type { CloudBoxCreateResult } from "../generated/product.js"
import {
  agentsDescribe,
  agentsList,
  agentsRecheckRuntimes,
  agentsRuntimeStatus,
  agentsSetEnabled,
  agentsSetExecutablePath,
  agentsSetNativeHooks,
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
import { channel, channelPage, folderPiece, replyStyles } from "./answers/projects.js"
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
  conversationShareResult,
  conversationShares,
  conversationView,
  decisionHelperQueue,
  decisionHelperSettingsState,
  decisionLog,
  decisionOverview,
  permissionReviewRange,
  projectRules,
  ruleChange,
} from "./conversation-validate.js"
import { githubConnection } from "./github-validate.js"
import { issueList, issuePage, issueSourceChangedFrame } from "./issue-validate.js"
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
import { assertHealthResult } from "./validate.js"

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

const sameApp = same("appId")
const created = (answer: unknown, sent: { conversationId: string }): void =>
  void conversationId(answer, sent.conversationId)
const received = (answer: { executionId: string }, sent: { executionId: string }): void =>
  same("executionId")(answer, sent)
const createdBox = (answer: CloudBoxCreateResult): void => {
  cloudBox(answer.cloudBox)
  namedFields(answer, ["credential"])
}
const reviewed = (answer: unknown, sent: { offset: number; maxBytes: number }): void =>
  void permissionReviewRange(answer, sent.offset, sent.maxBytes)
const transcribed = (
  answer: { conversationId: string; next?: number },
  sent: { conversationId: string; before?: number },
): void => {
  same("conversationId")(answer, sent)
  if (
    sent.before !== undefined &&
    answer.next !== undefined &&
    answer.next >= sent.before
  )
    throw new Error("Mismatched transcript page")
}

const answerRules: AnswerRules = {
  "server.health": assertHealthResult,

  "credential.issue": (answer) => credential(answer.credential),
  "credential.list": (answer, sent) => credentialPage(answer, sent.after),
  "credential.revoke": same("credentialId"),

  "devices.list": devicesList,
  "boat.status": boatStatus,
  "boat.save": boatStatus,
  "boat.signIn": boatStatus,
  "boat.cancelSignIn": boatStatus,
  "boat.disconnect": boatStatus,
  "agent37.status": agent37Status,
  "agent37.save": agent37Status,
  "agent37.disconnect": agent37Status,
  "cloud.boxes.list": ({ boxes }) => boxes.forEach(cloudBox),
  "cloud.boxes.create": createdBox,
  "cloud.boxes.ensure": createdBox,
  "cloud.boxes.wake": (answer) => namedFields(answer, ["boxId", "url"]),
  "cloud.boxes.sleep": (answer) => cloudBox(answer.cloudBox),
  "cloud.boxes.rename": (answer) => cloudBox(answer.cloudBox),
  "cloud.boxes.delete": (answer) => {
    namedFields(answer, ["boxId"])
    if (!answer.deleted) throw new TypeError("Invalid cloud box delete confirmation")
  },
  "nessaCloud.status": nessaCloudStatus,
  "nessaCloud.signIn": nessaCloudStatus,
  "nessaCloud.cancelSignIn": nessaCloudStatus,
  "nessaCloud.disconnect": nessaCloudStatus,
  "nessaCloudHooks.list": nessaCloudHooks,
  "nessaCloudHooks.revoke": nessaCloudHooks,
  "nessaCloudHooks.create": ({ hook }) => {
    if (!webAddress(hook.url)) throw new TypeError("Invalid Nessa Cloud webhook URL")
  },
  "pairing.create": pairingCreateResult,
  "pairing.pending": pairingPendingResult,
  "pairing.status": pairingOwnerStatus,
  "pairing.approve": pairingApproveResult,
  "pairing.deny": pairingOwnerStatus,
  "pairing.cancel": pairingOwnerStatus,
  "pairing.tunnel": pairingTunnelResult,
  "remote.credential": same("id"),
  "remote.remove": same("id"),

  "agents.list": agentsList,
  "agents.describe": agentsDescribe,
  "agents.runtimeStatus": agentsRuntimeStatus,
  "agents.recheckRuntimes": agentsRecheckRuntimes,
  "agents.setExecutablePath": agentsSetExecutablePath,
  "agents.setEnabled": agentsSetEnabled,
  "agents.setNativeHooks": agentsSetNativeHooks,

  "channel.create": (answer) => channel(answer.channel),
  "channel.setCoordinator": (answer) => channel(answer.channel),
  "channel.setDefaults": (answer) => channel(answer.channel),
  "channel.setHome": (answer) => channel(answer.channel),
  "channel.list": (answer, sent) => channelPage(answer, sent.after),
  "channel.folderRead": folderPiece,
  "channel.folderSeed": (answer, sent) => {
    if (answer.received > sent.size) throw new Error("Invalid channel seed response")
  },
  "project.rules": projectRules,
  "rule.change": ruleChange,
  "replyStyle.read": replyStyles,
  "replyStyle.set": replyStyles,

  "apps.starter": (answer) => appPackage(answer),
  "apps.read": appPackage,
  "apps.catalogueRead": appPackage,
  "apps.installed": ({ apps }) => apps.forEach(installedApp),
  "apps.install": ({ app }) => installedApp(app),
  "apps.update": updatedApp,
  "apps.setMounted": mountedApp,
  "apps.uninstall": sameApp,
  "apps.issueCredential": sameApp,
  "apps.revokeCredentials": sameApp,
  "apps.stop": sameApp,
  "apps.transferWrite": appTransferWritten,
  "apps.transferRead": same("offset"),
  "changes.read": changesPage,
  "github.status": githubConnection,
  "github.connect": githubConnection,
  "github.cancel": githubConnection,
  "github.disconnect": githubConnection,
  "github.liveEvents": githubConnection,
  "issue.list": issueList,
  "issue.page": issuePage,
  "issue.readSource": issueSourceChangedFrame,
  "issue.setSource": issueSourceChangedFrame,
  "issue.slot": issueSlot,
  "mcpServers.list": mcpServersListResult,
  "mcpServers.inspect": mcpServersInspectResult,
  "mcp.callTool": mcpCallToolResult,
  "mcp.readResource": (answer, sent) => void mcpReadResourceResult(answer, sent.uri),
  "mcp.updateModelContext": ({ applied }) => {
    if (!applied) throw new Error("Context update answered as not applied")
  },

  "terminal.open": (answer) => terminal(answer.terminal),
  "terminal.list": (answer) => answer.terminals.forEach(terminal),
  "terminal.resumeSettings": terminalResumeState,
  "terminal.setResumeSettings": terminalResumeState,
  "terminal.forgetSaved": terminalResumeState,
  "preview.open": previewTicket,

  "attachment.begin": (answer, sent) => void attachmentBegin(answer, sent.requestId),
  "artifact.read": (answer, sent) =>
    void artifactReadRange(
      answer,
      sent.offset,
      Math.min(sent.maxBytes, sent.size - sent.offset),
    ),

  "conversation.create": created,
  "conversation.fork": created,
  "conversation.read": (answer, sent) =>
    void conversationView(answer, sent.conversationId),
  "conversation.readEarlier": (answer, sent) =>
    void conversationEarlier(answer, sent.conversationId),
  "conversation.list": (answer, sent) =>
    void conversationList(answer, sent.archived ?? false),
  "conversation.observe": (answer, sent) =>
    void conversationObserve(answer, sent.archived ?? false),
  "conversation.send": received,
  "conversation.steer": received,
  "conversation.peek": (answer, sent) =>
    void conversationPeek(answer, sent.conversationId),
  "conversation.message": (answer, sent) =>
    void conversationMessageReceipt(answer, sent.requestId),
  "conversation.messageStatus": (answer, sent) =>
    void conversationMessageStatus(answer, sent.requestId),
  "conversation.setModel": same("model"),
  "conversation.setApprovalMode": same("mode"),
  "conversation.setUsageLimitAutoContinue": same("enabled"),
  "conversation.permissionReview": reviewed,
  "conversation.questionReview": reviewed,
  "conversation.decisions": conversationDecisions,
  "decision.log": decisionLog,
  "decision.overview": decisionOverview,
  "decision.helperSettings": decisionHelperSettingsState,
  "decision.helperQueue": decisionHelperQueue,
  "conversation.share": (answer, sent) =>
    void conversationShareResult(answer, sent.requestId),
  "conversation.shares": (answer, sent) => {
    conversationShares(answer)
    if (answer.items.length > sent.pageSize)
      throw new Error("Invalid conversation shares page")
  },
  "conversation.whoami": same("conversationId"),
  "conversation.readTranscript": transcribed,
  "conversation.searchTranscript": transcribed,
  "conversation.readAttachment": (answer, sent) => {
    same("attachmentId")(answer, sent)
    if (
      answer.offset !== (sent.offset ?? 0) ||
      (answer.nextOffset !== undefined &&
        (answer.nextOffset <= answer.offset || answer.nextOffset >= answer.size))
    )
      throw new Error("Mismatched attachment range")
  },
  "conversation.webhook.cursor": webhookCursor,
  "conversation.webhook.reset": webhookReset,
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
