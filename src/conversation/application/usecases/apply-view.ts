import {
  referencedContent,
  wordsAlone,
  type AgentSource,
  type AssistantTurn,
  type Conversation,
  type Receipt,
  type Turn,
  type UsageLimitNotice,
  type UserTurn,
} from "../../model"
import type { AgentPart } from "../../model/types"
import { stillHeld } from "../../model/held-access"
import { sameAgentPlan } from "../../model/agent-plan"
import { sameAgentViews } from "../../model/agent-view"
import { sameMessageAnswered } from "../../model/message-answer"
import type { ConversationView } from "../view"

function sameAgentSource(
  a: AgentSource | undefined,
  b: AgentSource | undefined,
): boolean {
  if (a === b) return true
  if (!a || !b) return false
  return a.sessionId === b.sessionId && a.turnId === b.turnId
}

function sameUsageLimit(
  a: UsageLimitNotice | undefined,
  b: UsageLimitNotice | undefined,
): boolean {
  if (a === b) return true
  if (!a || !b) return false
  return (
    a.provider === b.provider &&
    a.recovery === b.recovery &&
    a.resetsAtMs === b.resetsAtMs &&
    a.resetsAtClientMs === b.resetsAtClientMs &&
    a.autoResuming === b.autoResuming &&
    a.planName === b.planName &&
    a.upgradeUrl === b.upgradeUrl
  )
}

function sameAgentParts(a: readonly AgentPart[], b: readonly AgentPart[]): boolean {
  if (a === b) return true
  if (a.length !== b.length) return false
  for (let i = 0; i < a.length; i++) {
    const left = a[i]
    const right = b[i]
    if (
      !left ||
      !right ||
      left.offset !== right.offset ||
      left.kind !== right.kind ||
      left.text !== right.text ||
      left.toolId !== right.toolId ||
      left.noticeId !== right.noticeId ||
      left.messageId !== right.messageId ||
      left.noticeKind !== right.noticeKind ||
      left.skipped?.toolId !== right.skipped?.toolId ||
      left.skipped?.toolName !== right.skipped?.toolName ||
      (left.answered === undefined) !== (right.answered === undefined)
    )
      return false
  }
  return true
}

function sameUserTurn(a: UserTurn, b: UserTurn): boolean {
  return (
    a.id === b.id &&
    a.content === b.content &&
    a.receipt === b.receipt &&
    a.turnId === b.turnId &&
    a.actionId === b.actionId &&
    a.observedInput === b.observedInput &&
    a.mode === b.mode &&
    a.notSent?.words === b.notSent?.words &&
    (a.notSent === undefined) === (b.notSent === undefined) &&
    a.steeringTarget === b.steeringTarget &&
    a.steeringOffset === b.steeringOffset &&
    a.error === b.error &&
    a.diagnostic === b.diagnostic &&
    a.failure === b.failure &&
    a.restored === b.restored &&
    sameAgentSource(a.agent, b.agent) &&
    a.plugin === b.plugin &&
    a.sentWhileAsked?.askId === b.sentWhileAsked?.askId &&
    sameMessageAnswered(a.answered, b.answered)
  )
}

function sameAssistantTurn(a: AssistantTurn, b: AssistantTurn): boolean {
  return (
    a.id === b.id &&
    a.turnId === b.turnId &&
    a.text === b.text &&
    a.thought === b.thought &&
    a.status === b.status &&
    a.submittedAtMs === b.submittedAtMs &&
    a.startedAtMs === b.startedAtMs &&
    a.endedAtMs === b.endedAtMs &&
    a.permissionDenials === b.permissionDenials &&
    a.authenticationRequired === b.authenticationRequired &&
    a.requiredWorkFailed === b.requiredWorkFailed &&
    sameUsageLimit(a.usageLimit, b.usageLimit) &&
    JSON.stringify(a.usage) === JSON.stringify(b.usage) &&
    sameAgentViews(a.views, b.views) &&
    sameAgentPlan(a.plan, b.plan) &&
    sameAgentParts(a.parts, b.parts)
  )
}

export function applyView(current: Conversation, view: ConversationView): Conversation {
  const knownUsers = new Map<string, UserTurn>()
  const knownAssistants = new Map<string, AssistantTurn>()
  for (const turn of current.turns) {
    if (!turn.turnId) continue
    if (turn.from === "user") knownUsers.set(turn.turnId, turn)
    else knownAssistants.set(turn.turnId, turn)
  }
  const waiting = new Set(view.pending.map((item) => item.turnId))
  const toolExecutions = new Set(view.tools.map((tool) => tool.turnId))
  const projected: Turn[] = []
  const seen = new Set<string>()
  let hasRunningText = false
  for (const message of view.messages) {
    seen.add(message.turnId)
    const local = knownUsers.get(message.turnId)
    const content =
      local?.content ??
      referencedContent(
        message.userText,
        message.attachments,
        message.files,
        message.uploads,
      )
    if (content.length > 0) {
      const nextUser: UserTurn = {
        id: local?.id ?? `${message.turnId}:user`,
        from: "user",
        agent: message.agent,
        plugin: message.plugin,
        ...(message.answered === undefined ? {} : { answered: message.answered }),
        content,
        receipt: waiting.has(message.turnId)
          ? "queued"
          : message.status === "queued"
            ? "accepted"
            : "delivered",
        turnId: message.turnId,
        actionId: local?.actionId,
        observedInput: local?.observedInput,
        mode: local?.mode,
        steeringTarget: message.steeringTarget,
        steeringOffset: message.steeringOffset,
        ...(message.notSent === true
          ? { notSent: wordsAlone(message) ? { words: message.userText } : {} }
          : {}),
      }
      projected.push(local && sameUserTurn(local, nextUser) ? local : nextUser)
    }
    let text = ""
    let thought = ""
    let hasLocalNotice = false
    for (const part of message.parts) {
      if (part.kind === "text") text += part.text
      else if (part.kind === "thought") thought += part.text
      else if (part.kind === "local_notice") hasLocalNotice = true
    }
    if (message.status === "running" && text) hasRunningText = true
    if (
      (message.status !== "queued" && toolExecutions.has(message.turnId)) ||
      text ||
      thought ||
      hasLocalNotice ||
      message.views ||
      message.plan ||
      message.error ||
      !["queued", "running"].includes(message.status)
    ) {
      const nextAssistant: AssistantTurn = {
        id: `${message.turnId}:assistant`,
        from: "assistant",
        parts: message.parts,
        ...(message.views === undefined ? {} : { views: message.views }),
        ...(message.plan === undefined ? {} : { plan: message.plan }),
        turnId: message.turnId,
        text,
        thought,
        authenticationRequired: message.authenticationRequired,
        ...(message.requiredWorkFailed === true ? { requiredWorkFailed: true } : {}),
        ...(message.usageLimit === undefined ? {} : { usageLimit: message.usageLimit }),
        ...(message.submittedAtMs === undefined
          ? {}
          : { submittedAtMs: message.submittedAtMs }),
        ...(message.startedAtMs === undefined
          ? {}
          : { startedAtMs: message.startedAtMs }),
        ...(message.endedAtMs === undefined ? {} : { endedAtMs: message.endedAtMs }),
        ...(message.permissionDenials === undefined
          ? {}
          : { permissionDenials: message.permissionDenials }),
        ...(message.usage === undefined ? {} : { usage: message.usage }),
        status: message.error ?? message.status,
      }
      const prevAssistant = knownAssistants.get(message.turnId)
      projected.push(
        prevAssistant && sameAssistantTurn(prevAssistant, nextAssistant)
          ? prevAssistant
          : nextAssistant,
      )
    }
  }
  for (const pending of view.pending) {
    if (seen.has(pending.turnId)) continue
    seen.add(pending.turnId)
    const local = knownUsers.get(pending.turnId)
    const content =
      local?.content ??
      referencedContent(pending.text, pending.attachments, pending.files, pending.uploads)
    if (content.length > 0) {
      const nextPending: UserTurn = {
        id: local?.id ?? `${pending.turnId}:user`,
        from: "user",
        content,
        receipt: "queued",
        turnId: pending.turnId,
        actionId: local?.actionId,
        observedInput: local?.observedInput,
        mode: local?.mode,
        ...(local?.sentWhileAsked === undefined
          ? {}
          : { sentWhileAsked: local.sentWhileAsked }),
        ...(local?.answered === undefined ? {} : { answered: local.answered }),
      }
      projected.push(local && sameUserTurn(local, nextPending) ? local : nextPending)
    }
  }
  const confirmedQueued: Receipt[] = ["accepted", "queued"]
  for (const turn of current.turns) {
    if (
      turn.from === "user" &&
      turn.turnId &&
      turn.actionId &&
      !seen.has(turn.turnId) &&
      turn.receipt !== "delivered" &&
      !(view.queueComplete && confirmedQueued.includes(turn.receipt))
    )
      projected.push(turn)
  }
  const owner = current.turns.find((turn) => turn.id === current.errorTurn)
  const retainedError =
    owner?.from === "user" && owner.turnId && seen.has(owner.turnId)
      ? undefined
      : current.error
  const busy =
    view.pending.length > 0 ||
    view.messages.some((message) => ["queued", "running"].includes(message.status))
  const turnsUnchanged =
    projected.length === current.turns.length &&
    projected.every((turn, index) => turn === current.turns[index])
  return {
    ...current,
    title: current.titleEdited ? current.title : (view.title ?? current.title),
    turns: turnsUnchanged ? current.turns : projected,
    revision: view.revision,
    readRequest: undefined,
    phase:
      view.lifecycle.phase === "starting"
        ? "starting"
        : view.lifecycle.phase === "attached" && busy
          ? hasRunningText
            ? "streaming"
            : "thinking"
          : "idle",
    pending: "",
    accessHeld: stillHeld(current.accessHeld, view.approvalMode),
    readError: undefined,
    error: retainedError,
    failure: retainedError === undefined ? undefined : current.failure,
    errorTurn: retainedError === undefined ? undefined : current.errorTurn,
    remote: {
      latestInputId: [...seen].at(-1),
      agent: view.agent,
      model: view.model,
      runtime: view.runtime,
      lease: view.lease,
      artifacts: view.artifacts,
      notes: view.notes,
      unreadable: view.unreadable,
      unreadableTruncated: view.unreadableTruncated,
      approvalMode: view.approvalMode,
      ...(view.usageLimitAutoContinue === undefined
        ? {}
        : { usageLimitAutoContinue: view.usageLimitAutoContinue }),
      approvalModes: view.approvalModes,
      approvalModeChange: view.approvalModeChange,
      ...(view.modelChange === undefined ? {} : { modelChange: view.modelChange }),
      running: view.messages.some((message) => message.status === "running"),
      truncated: view.truncated,
      queueComplete: view.queueComplete,
      transcriptState: view.transcriptState,
      interactionViewError: view.interactionViewError,
      reviewsWaiting: view.reviewsWaiting,
      questionsWaiting: view.questionsWaiting,
      permissions: view.permissions,
      questions: view.questions,
      tools: view.tools,
      pending: view.pending,
      capabilities: view.capabilities,
      lifecycle: view.lifecycle,
    },
  }
}
