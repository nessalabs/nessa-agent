import {
  referencedContent,
  type AgentSource,
  type AssistantTurn,
  type Conversation,
  type Receipt,
  type Turn,
  type UsageLimitNotice,
  type UserTurn,
} from "../../model"
import type { AgentPart } from "../../model/types"
import type { ConversationView } from "../view"

function sameAgentSource(
  a: AgentSource | undefined,
  b: AgentSource | undefined,
): boolean {
  if (a === b) return true
  if (!a || !b) return false
  return a.conversationId === b.conversationId && a.executionId === b.executionId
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
      left.noticeKind !== right.noticeKind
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
    a.executionId === b.executionId &&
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
    a.plugin === b.plugin
  )
}

function sameAssistantTurn(a: AssistantTurn, b: AssistantTurn): boolean {
  return (
    a.id === b.id &&
    a.executionId === b.executionId &&
    a.text === b.text &&
    a.thought === b.thought &&
    a.status === b.status &&
    a.authenticationRequired === b.authenticationRequired &&
    a.requiredWorkFailed === b.requiredWorkFailed &&
    sameUsageLimit(a.usageLimit, b.usageLimit) &&
    sameAgentParts(a.parts, b.parts)
  )
}

function leftBehind(
  message: ConversationView["messages"][number],
): NonNullable<UserTurn["notSent"]> {
  const wordsAlone =
    message.userText.trim() !== "" &&
    message.app === undefined &&
    message.agent === undefined &&
    message.plugin === undefined &&
    message.attachments.length === 0 &&
    message.files.length === 0 &&
    (message.uploads ?? []).length === 0
  return wordsAlone ? { words: message.userText } : {}
}

/** Replace server facts while preserving unsent drafts and unacknowledged local submissions. */
export function applyView(current: Conversation, view: ConversationView): Conversation {
  const knownUsers = new Map<string, UserTurn>()
  const knownAssistants = new Map<string, AssistantTurn>()
  for (const turn of current.turns) {
    if (!turn.executionId) continue
    if (turn.from === "user") knownUsers.set(turn.executionId, turn)
    else knownAssistants.set(turn.executionId, turn)
  }
  const waiting = new Set(view.pending.map((item) => item.executionId))
  const toolExecutions = new Set(view.tools.map((tool) => tool.executionId))
  const projected: Turn[] = []
  const seen = new Set<string>()
  let hasRunningText = false
  for (const message of view.messages) {
    seen.add(message.executionId)
    const local = knownUsers.get(message.executionId)
    // Internal continuations have model input but no person-facing content.
    // An attachment-only message still has content and keeps its user row.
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
        id: local?.id ?? `${message.executionId}:user`,
        from: "user",
        agent: message.agent,
        plugin: message.plugin,
        // Local content keeps its previews. Without it — another surface's turn,
        // or this one after a reload — the images are known only by reference and
        // the files only by the path the turn named.
        content,
        receipt: waiting.has(message.executionId)
          ? "queued"
          : message.status === "queued"
            ? "accepted"
            : "delivered",
        executionId: message.executionId,
        actionId: local?.actionId,
        observedInput: local?.observedInput,
        mode: local?.mode,
        steeringTarget: message.steeringTarget,
        steeringOffset: message.steeringOffset,
        ...(message.notSent === true ? { notSent: leftBehind(message) } : {}),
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
      (message.status !== "queued" && toolExecutions.has(message.executionId)) ||
      text ||
      thought ||
      hasLocalNotice ||
      message.error ||
      !["queued", "running"].includes(message.status)
    ) {
      const nextAssistant: AssistantTurn = {
        id: `${message.executionId}:assistant`,
        from: "assistant",
        parts: message.parts,
        executionId: message.executionId,
        text,
        thought,
        authenticationRequired: message.authenticationRequired,
        ...(message.requiredWorkFailed === true ? { requiredWorkFailed: true } : {}),
        ...(message.usageLimit === undefined ? {} : { usageLimit: message.usageLimit }),
        status: message.error ?? message.status,
      }
      const prevAssistant = knownAssistants.get(message.executionId)
      projected.push(
        prevAssistant && sameAssistantTurn(prevAssistant, nextAssistant)
          ? prevAssistant
          : nextAssistant,
      )
    }
  }
  for (const pending of view.pending) {
    if (seen.has(pending.executionId)) continue
    seen.add(pending.executionId)
    const local = knownUsers.get(pending.executionId)
    const content =
      local?.content ??
      referencedContent(pending.text, pending.attachments, pending.files, pending.uploads)
    if (content.length > 0) {
      const nextPending: UserTurn = {
        id: local?.id ?? `${pending.executionId}:user`,
        from: "user",
        content,
        receipt: "queued",
        executionId: pending.executionId,
        actionId: local?.actionId,
        observedInput: local?.observedInput,
        mode: local?.mode,
      }
      projected.push(local && sameUserTurn(local, nextPending) ? local : nextPending)
    }
  }
  // A view can race an admitted send. Keep local intent the server has not
  // acknowledged yet; never resend as a side effect of read. A queued receipt is
  // the server's own fact, so a complete queue that omits that identity retires
  // the classification instead of leaving it active work forever. An incomplete
  // queue proves nothing, and local failures stay visible either way.
  const confirmedQueued: Receipt[] = ["accepted", "queued"]
  for (const turn of current.turns) {
    if (
      turn.from === "user" &&
      turn.executionId &&
      turn.actionId &&
      !seen.has(turn.executionId) &&
      turn.receipt !== "delivered" &&
      !(view.queueComplete && confirmedQueued.includes(turn.receipt))
    )
      projected.push(turn)
  }
  // A refusal the gateway now shows as received is no longer an error; any
  // other error is not a turn's, so a view says nothing about it.
  const owner = current.turns.find((turn) => turn.id === current.errorTurn)
  const retainedError =
    owner?.from === "user" && owner.executionId && seen.has(owner.executionId)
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
    // The gateway names a conversation; a person may rename their tab, and
    // that name is theirs to keep. Before the gateway has a name, the tab keeps
    // the one it has.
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
    readError: undefined,
    error: retainedError,
    // The reason describes `error`; clearing one without the other would leave
    // a notice branching on a failure the conversation no longer reports.
    failure: retainedError === undefined ? undefined : current.failure,
    errorTurn: retainedError === undefined ? undefined : current.errorTurn,
    remote: {
      latestInputId: [...seen].at(-1),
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
