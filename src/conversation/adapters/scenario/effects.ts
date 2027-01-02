import {
  preparedSubmissionFields,
  executionTargetConversation,
  type PreparedSubmission,
} from "@nessa/client/internal"
import {
  AttachmentStagingError,
  ControlFailedError,
  ConversationReadFailedError,
  HeldFileReadError,
  SubmissionRefusedError,
  type ConversationEffects,
  type ConversationFollower,
  type ConversationListFollower,
} from "../../application/ports"
import type { ConversationView } from "../../application/view"
import { STORED_IMAGE_TYPES } from "../../model"

const SCENARIO_ARTIFACTS_KEPT = 64

export function scenarioEffects(scenario: "echo" | "offline"): ConversationEffects {
  const views = new Map<string, ConversationView>()
  const archived = new Set<string>()
  const deleted = new Set<string>()
  const followers = new Map<string, Set<ConversationFollower>>()
  const held = new Map<string, Blob>()
  const heldKey = (
    id: string,
    file: { digest: string; mediaType: string; size: number },
  ) => JSON.stringify([id, file.digest, file.mediaType, file.size])
  const release = (id: string) => {
    for (const key of held.keys())
      if ((JSON.parse(key) as string[])[0] === id) held.delete(key)
  }
  const tell = (id: string, follower: ConversationFollower) => {
    void Promise.resolve().then(() => {
      if (!followers.get(id)?.has(follower)) return
      if (deleted.has(id)) return follower.failed("deleted")
      let view: ConversationView
      try {
        view = structuredClone(get(id))
      } catch (error) {
        return follower.failed(
          "unavailable",
          new ConversationReadFailedError("unavailable", error),
        )
      }
      follower.view(view)
    })
  }
  const changed = (id: string) => {
    for (const follower of followers.get(id) ?? []) tell(id, follower)
  }
  const control = (id: string) => {
    if (scenario === "offline") throw new ControlFailedError("not-connected", "refused")
    if (deleted.has(id)) throw new ControlFailedError("conversation-deleted", "refused")
    if (!views.has(id)) throw new ControlFailedError("conversation-not-found", "refused")
  }
  const get = (id: string) => {
    if (scenario === "offline") throw new Error("Scenario: backend offline")
    const view = views.get(id)
    if (!view) throw new Error("Scenario conversation not found")
    return view
  }
  const listFollowers = new Set<{
    archived: boolean
    follower: ConversationListFollower
  }>()
  const listing = (listArchived: boolean) => {
    if (scenario === "offline")
      throw new ConversationReadFailedError(
        "unavailable",
        new Error("Scenario: backend offline"),
      )
    const rows = [...views.values()].reverse().map((view, index) => {
      const last = view.messages.at(-1)
      const said =
        last?.parts.filter((part) => part.kind === "text").at(-1)?.text || last?.userText
      const folded = said ? said.replace(/\s+/g, " ").trim() : ""
      return {
        sessionId: view.sessionId,
        title: null,
        preview: folded || (last ? "Attachment" : null),
        updatedAtMs: views.size - index,
        running: false,
        archived: archived.has(view.sessionId),
      }
    })
    return {
      conversations: rows.filter(
        (row) => row.archived === listArchived && row.preview !== null,
      ),
      complete: true,
    }
  }
  const tellList = (registration: {
    archived: boolean
    follower: ConversationListFollower
  }) => {
    void Promise.resolve().then(() => {
      if (!listFollowers.has(registration)) return
      try {
        registration.follower.list(listing(registration.archived))
      } catch (error) {
        registration.follower.failed(
          error instanceof ConversationReadFailedError ? error.reason : "unavailable",
          error,
        )
      }
    })
  }
  const listsChanged = () => {
    for (const registration of listFollowers) tellList(registration)
  }
  const submit = async (input: PreparedSubmission) => {
    preparedSubmissionFields(input)
    if (deleted.has(input.sessionId))
      throw new SubmissionRefusedError("conversation-deleted")
    archived.delete(input.sessionId)
    const view = get(input.sessionId)
    if (!view.messages.some((message) => message.turnId === input.turnId)) {
      input.attachments.forEach((image, index) =>
        view.artifacts.push({
          turnId: input.turnId,
          name: `echo-${index + 1}.${image.mediaType.slice("image/".length)}`,
          digest: image.digest,
          mediaType: image.mediaType,
          size: image.size,
        }),
      )
      view.artifacts.splice(
        0,
        Math.max(0, view.artifacts.length - SCENARIO_ARTIFACTS_KEPT),
      )
      view.messages.push({
        turnId: input.turnId,
        userText: input.text,
        attachments: input.attachments.map((image) => ({ ...image })),
        files: input.files.map((file) => ({ ...file })),
        parts: [
          { offset: 0, kind: "thought", text: "", toolId: "", noticeId: "" },
          { offset: 1, kind: "text", text: input.text, toolId: "", noticeId: "" },
        ],
        status: "completed",
      })
      view.transcriptState = "complete"
      view.revision = String(Number(view.revision) + 1)
      changed(input.sessionId)
      listsChanged()
    }
    return {
      sessionId: input.sessionId,
      turnId: input.turnId,
      disposition: "queued",
    }
  }
  return {
    async changeModel(id, { selection, attempt }) {
      control(id)
      const view = get(id)
      view.agent = selection.agent
      view.model = selection.modelId
      view.revision = String(Number(view.revision) + 1)
      changed(id)
      return {
        requestId: attempt.requestId,
        model: selection.modelId,
        approvalMode: view.approvalMode,
        effect: "nextTurn",
      }
    },
    async setApprovalMode() {
      throw new Error("Scenario does not offer approval-mode changes.")
    },
    async setUsageLimitAutoContinue() {
      throw new Error("Scenario does not offer usage-limit continuation.")
    },
    async create(conversationId, selection) {
      if (scenario === "offline") throw new Error("Scenario: backend offline")
      if (deleted.has(conversationId))
        throw new SubmissionRefusedError("conversation-deleted")
      if (!views.has(conversationId))
        views.set(conversationId, {
          sessionId: conversationId,
          agent: selection?.agent ?? "scenario",
          model: selection?.model ?? "scenario",
          approvalMode: "ask",
          approvalModes: [
            { id: "ask", name: "Provider asks", description: "Scenario mode." },
          ],
          title: null,
          artifacts: [],
          notes: [],
          unreadable: [],
          unreadableTruncated: false,
          revision: "0",
          messages: [],
          pending: [],
          reviewsWaiting: [],
          questionsWaiting: [],
          permissions: [],
          questions: [],
          tools: [],
          capabilities: {
            queue: true,
            steer: false,
            resume: false,
            permissions: false,
            imageInput: true,
            agentFeatures: {
              permissionDenial: "unknown",
              nativeHookSuppression: "unknown",
              nativeHooks: "off",
              compactionReporting: "unsupported_not_implemented",
              modelSwitchReporting: "unsupported_not_implemented",
              permissionDeferral: "unsupported_not_implemented",
              elicitationForwarding: "unknown",
              preToolPolicy: "unsupported_not_implemented",
              policyEndTurn: "unsupported",
              policyCloseSession: "unsupported",
              incomingElicitation: "unsupported",
            },
          },
          lifecycle: { phase: "attached" },
          truncated: false,
          queueComplete: true,
          transcriptState: "complete_empty",
        })
      return { sessionId: conversationId }
    },
    async list(listArchived) {
      return listing(listArchived)
    },
    followList(archived, follower) {
      const registration = { archived, follower }
      listFollowers.add(registration)
      tellList(registration)
      return () => {
        listFollowers.delete(registration)
      }
    },
    async archive(id, archive) {
      control(id)
      if (!views.get(id)?.messages.length) return false
      const changed = archived.has(id) !== archive
      if (archive) archived.add(id)
      else archived.delete(id)
      if (changed) listsChanged()
      return changed
    },
    async delete(id) {
      if (deleted.has(id)) return
      if (scenario !== "offline" && !views.has(id))
        throw new ControlFailedError(undefined, "unknown")
      control(id)
      views.delete(id)
      archived.delete(id)
      deleted.add(id)
      release(id)
      changed(id)
      listsChanged()
    },
    follow(id, follower) {
      const following = followers.get(id) ?? new Set<ConversationFollower>()
      followers.set(id, following)
      following.add(follower)
      tell(id, follower)
      return () => {
        following.delete(follower)
      }
    },
    submit,
    async stageAttachment(id, file, bytes, signal) {
      get(id)
      if (signal.aborted) throw new AttachmentStagingError("interrupted")
      const mimeType = STORED_IMAGE_TYPES.find((type) => type === file.mediaType)
      if (!mimeType) throw new AttachmentStagingError("unsupported-image")
      const stored = { digest: file.digest, mediaType: mimeType, size: file.size }
      held.set(heldKey(id, stored), bytes)
      return stored
    },
    async readHeldFile(id, file, signal) {
      if (scenario === "offline")
        throw new HeldFileReadError("unavailable", new Error("Scenario: backend offline"))
      if (deleted.has(id)) throw new HeldFileReadError("deleted")
      const bytes = held.get(heldKey(id, file))
      if (!bytes) throw new HeldFileReadError("not-held")
      if (signal.aborted) throw new HeldFileReadError("unavailable")
      return new Blob([bytes], { type: file.mediaType })
    },
    async readArtifactFile() {
      throw new HeldFileReadError("not-held")
    },
    async reorder(id, executionIds) {
      const view = get(id)
      if (
        executionIds.length !== view.pending.length ||
        new Set(executionIds).size !== executionIds.length ||
        executionIds.some((id) => !view.pending.some((item) => item.turnId === id))
      )
        return "queue_changed"
      const ordered = executionIds.flatMap((id) =>
        view.pending.filter((item) => item.turnId === id),
      )
      let ordinary = false
      for (const item of ordered) {
        if (item.mode === "queued") ordinary = true
        else if (ordinary) return "priority_conflict"
      }
      if (view.pending.every((item, index) => item.turnId === executionIds[index]))
        return "unchanged"
      view.pending = ordered
      view.revision = String(Number(view.revision) + 1)
      return "applied"
    },
    async remove(target) {
      executionTargetConversation(target)
    },
    async answer() {},
    async answerQuestion(target) {
      const view = get(target.sessionId)
      view.questions = view.questions.filter(
        (question) => question.questionId !== target.questionId,
      )
    },
    async cancel() {},
    async askAgain() {},
    async pressTimer() {},
    async stop(target) {
      const id = executionTargetConversation(target)
      const executionId = target.turnId
      const view = get(id)
      view.messages = view.messages.map((message) =>
        message.turnId === executionId &&
        (message.status === "running" || message.status === "queued")
          ? { ...message, status: "cancelled" }
          : message,
      )
      view.pending = view.pending.filter((item) => item.turnId !== executionId)
    },
    async close(id) {
      const view = get(id)
      view.messages = view.messages.map((message) =>
        message.status === "running" || message.status === "queued"
          ? { ...message, status: "cancelled" }
          : message,
      )
      view.pending = []
      view.permissions = []
      release(id)
    },
  }
}
