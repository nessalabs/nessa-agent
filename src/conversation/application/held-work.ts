import {
  AttachmentResource,
  conversation,
  linkedFile,
  type Conversation,
  type ConversationSelection,
  type MessageContent,
  type MessagePart,
  type UserTurn,
} from "../model"
import type { ModelRequest, ModelSelection } from "../../chat-core"
import { joinContent } from "./usecases/pick-model"
import type { HeldEdits } from "./message-edits"
import type { LocalTabs } from "./local-tabs"
import { takeConversationId, takePlacementId, takeTurnId } from "./internal"

type HeldFile = {
  type: "held-file"
  name: string
  mimeType: string
  size: number
  path: string
}
type HeldPart = Exclude<MessagePart, { type: "file" }> | HeldFile

type HeldTurn = Omit<UserTurn, "id" | "content"> & {
  content: HeldPart[]
  isStopped?: boolean
}

export type StopAsked = (conversationId: string, turnId: string) => boolean

type HeldChat = {
  title: string
  titleEdited?: boolean
  selection?: ConversationSelection
  conversationId?: string
  isReady?: boolean
  stagedModel?: ModelSelection
  modelAsked?: ModelRequest
  draft: HeldPart[]
  lost: number
  wasLeaving?: true
  draftFrom?: number
  turns: HeldTurn[]
}

export type HeldWork = {
  chats: HeldChat[]
  active: number
  edits: HeldEdits
}

const unsettled = new Set<UserTurn["receipt"]>([
  "waiting",
  "sending",
  "unknown",
  "failed",
])

const localTurns = (chat: Conversation): UserTurn[] =>
  chat.turns.filter(
    (turn): turn is UserTurn => turn.from === "user" && unsettled.has(turn.receipt),
  )

function heldPart(part: MessagePart): HeldPart[] {
  if (part.type !== "file") return [part]
  const { name, mimeType, size, path } = part.resource
  return path !== null && linkedFile(part.resource)
    ? [{ type: "held-file", name, mimeType, size, path }]
    : []
}

const sentPart = (part: MessagePart): HeldPart[] =>
  part.type === "file" && part.upload.status === "stored"
    ? [{ type: "image-reference", ...part.upload.image }]
    : heldPart(part)

export function heldWork(
  tabs: LocalTabs,
  edits: HeldEdits,
  stopAsked: StopAsked = () => false,
): HeldWork {
  const chats = tabs.conversations.filter(({ readError }) => readError !== "deleted")
  return {
    chats: chats.map((chat) => {
      const local = localTurns(chat)
      const draft = chat.draft.flatMap(heldPart)
      const draftFrom = local.findIndex(({ id }) => id === chat.draftTurn)
      return {
        title: chat.title,
        ...(chat.titleEdited ? { titleEdited: true } : {}),
        ...(chat.selection ? { selection: chat.selection } : {}),
        ...(chat.serverConversationId
          ? { conversationId: chat.serverConversationId, isReady: !!chat.serverReady }
          : {}),
        ...(chat.stagedModel ? { stagedModel: chat.stagedModel } : {}),
        ...(chat.modelAsked ? { modelAsked: chat.modelAsked.request } : {}),
        draft,
        lost: chat.draft.length - draft.length,
        ...(chat.sendsWhenReady ? { wasLeaving: true } : {}),
        ...(draftFrom < 0 ? {} : { draftFrom }),
        turns: local.map(({ id: _, content, ...turn }) => ({
          ...turn,
          content: content.flatMap(sentPart),
          ...(turn.turnId && stopAsked(chat.id, turn.turnId) ? { isStopped: true } : {}),
        })),
      }
    }),
    active: Math.max(
      chats.findIndex(({ id }) => id === tabs.activeId),
      0,
    ),
    edits,
  }
}

export const stoppedTurns = (held: HeldWork): ReadonlySet<string> =>
  new Set(
    held.chats.flatMap(({ turns }) =>
      turns.flatMap(({ isStopped, turnId }) => (isStopped && turnId ? [turnId] : [])),
    ),
  )

export function readHeldWork(text: string): HeldWork | undefined {
  try {
    const held = JSON.parse(text) as Partial<HeldWork> | null
    return held && Array.isArray(held.chats) && held.chats.length > 0
      ? { chats: held.chats, active: held.active ?? 0, edits: held.edits ?? [] }
      : undefined
  } catch {
    return undefined
  }
}

const lostWords = (lost: number): string =>
  lost === 1
    ? "The panel had to open again. Your text is here, but attach the picture again."
    : "The panel had to open again. Your text is here, but attach the pictures again."

const notSent = "The panel had to open again before this message was sent."

const notConfirmed = "The panel had to open again before this message was confirmed."

const hasWords = (chat: Conversation): boolean =>
  localTurns(chat).length > 0 ||
  chat.draft.some((part) => part.type !== "text" || part.text !== "")

export function wouldLoseWork(tabs: LocalTabs, edits: HeldEdits): boolean {
  return (
    edits.length > 0 ||
    tabs.conversations.some(
      (chat) =>
        chat.readError !== "deleted" &&
        (hasWords(chat) || chat.phase !== "idle" || chat.sendsWhenReady !== undefined),
    )
  )
}

const isTouched = (chat: Conversation): boolean =>
  chat.serverConversationId !== undefined || chat.turns.length > 0 || hasWords(chat)

export function restoreHeldWork(current: LocalTabs, held: HeldWork): LocalTabs {
  const begun = new Set(current.conversations.filter(isTouched))
  const typing = [...begun].find(
    (chat) => chat.id === current.activeId && hasWords(chat),
  )?.id
  let tabs: LocalTabs = { ...current, conversations: [] }
  const content = (parts: readonly HeldPart[]): MessageContent =>
    parts.map((part) => {
      if (part.type !== "held-file" && part.type !== "quote") return part
      const taken = takePlacementId(tabs)
      tabs = taken.tabs
      if (part.type === "quote") return { ...part, id: taken.id }
      return {
        type: "file",
        placementId: taken.id,
        resource: AttachmentResource.create({
          name: part.name,
          mimeType: part.mimeType,
          size: part.size,
          previewUrl: "",
          path: part.path,
        }),
        upload: { status: "not-started" },
      }
    })
  for (const chat of held.chats) {
    const taken = takeConversationId(tabs)
    tabs = taken.tabs
    const same = [...begun].find(
      ({ serverConversationId: id }) => id !== undefined && id === chat.conversationId,
    )
    if (same) begun.delete(same)
    const turns = chat.turns.map(({ isStopped: _, ...turn }): UserTurn => {
      const named = takeTurnId(tabs)
      tabs = named.tabs
      return {
        ...turn,
        id: named.id,
        content: content(turn.content),
        ...(turn.receipt === "sending"
          ? { receipt: "unknown", error: notConfirmed }
          : {}),
      }
    })
    const known = new Set(
      same?.turns.map((turn) => (turn.from === "user" ? turn.turnId : undefined)),
    )
    const draft = content(chat.draft)
    const next: Conversation = {
      ...(same ?? conversation(taken.id)),
      ...(same?.titleEdited ? {} : { title: chat.title, titleEdited: chat.titleEdited }),
      ...(chat.selection && !same?.selection ? { selection: chat.selection } : {}),
      ...(chat.stagedModel && !same?.stagedModel
        ? { stagedModel: chat.stagedModel }
        : {}),
      ...(chat.modelAsked && !same?.modelAsked
        ? { modelAsked: { request: chat.modelAsked, state: "unknown" as const } }
        : {}),
      ...(same || chat.conversationId === undefined
        ? {}
        : { serverConversationId: chat.conversationId, serverReady: chat.isReady }),
      draft: joinContent(draft, same?.draft ?? []),
      ...(same && draft.length > 0 ? { draftReset: (same.draftReset ?? 0) + 1 } : {}),
      ...(chat.draftFrom === undefined || same?.draftTurn
        ? {}
        : { draftTurn: turns[chat.draftFrom]?.id }),
      ...(chat.wasLeaving ? { error: notSent } : {}),
      ...(chat.lost > 0 ? { error: lostWords(chat.lost) } : {}),
      turns: [
        ...(same?.turns ?? []),
        ...turns.filter(({ turnId }) => turnId === undefined || !known.has(turnId)),
      ],
    }
    tabs = { ...tabs, conversations: [...tabs.conversations, next] }
  }
  tabs = { ...tabs, conversations: [...tabs.conversations, ...begun] }
  const active =
    tabs.conversations.find((chat) => chat.id === typing) ??
    tabs.conversations[held.active] ??
    tabs.conversations[0]
  return active ? { ...tabs, activeId: active.id } : current
}
