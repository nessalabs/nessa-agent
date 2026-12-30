import {
  keptDraftUnder,
  unconfirmed,
  type KeptDraft,
  type KeptDrafts,
} from "../../model/kept-draft"
import { baseAfterRestart } from "../../model/chat-base"
import { knownToSource } from "../../model/revision"
import type { ChatFate } from "../../model/session-lifecycle"
import type { DraftsRehomed } from "../ports"
import {
  composerContents,
  draftOf,
  entry,
  forgetSession,
  forgetSessionKeepingInput,
  onScreen,
  sameContents,
  sessionOf,
  withSession,
  without,
  type ComposerMessage,
  type WorkspaceState,
} from "../workspace-state"

const nothing: readonly never[] = []

export function keptDraftsMayHaveChanged(
  previous: WorkspaceState,
  current: WorkspaceState,
): boolean {
  return (
    previous.composerText !== current.composerText ||
    previous.composerImages !== current.composerImages ||
    previous.composerQuotes !== current.composerQuotes ||
    previous.composerMessages !== current.composerMessages ||
    previous.outbox !== current.outbox ||
    previous.drafts !== current.drafts ||
    previous.sessions !== current.sessions ||
    previous.chosenModels !== current.chosenModels ||
    previous.accessChoices !== current.accessChoices ||
    previous.baseChoices !== current.baseChoices
  )
}

export function keptDraftsOf(state: WorkspaceState): KeptDrafts {
  const ids = new Set([
    ...Object.keys(state.composerText),
    ...Object.keys(state.composerImages),
    ...Object.keys(state.composerQuotes),
    ...Object.keys(state.outbox),
  ])
  return Object.fromEntries(
    [...ids]
      .map((id) => [id, keptDraft(state, id)] as const)
      .filter(([, kept]) => holdsAnything(kept)),
  )
}

const holdsAnything = (kept: KeptDraft) =>
  kept.text !== "" ||
  kept.images.length > 0 ||
  kept.quotes.length > 0 ||
  kept.unsent.length > 0

function keptDraft(state: WorkspaceState, sessionId: string): KeptDraft {
  const contents = composerContents(state, sessionId)
  const session = sessionOf(state, sessionId)
  const draft = draftOf(state, sessionId)
  const started = session && !knownToSource(session) ? session : undefined
  const named = entry(state.composerMessages, sessionId)
  const sideOf = session?.sideOf ?? entry(state.returnedDrafts, sessionId)?.sideOf
  const model = entry(state.chosenModels, sessionId)
  const access = draft || started ? entry(state.accessChoices, sessionId) : undefined
  const base = draft || started ? entry(state.baseChoices, sessionId) : undefined
  return {
    sessionId,
    text: contents?.text?.text ?? "",
    images: contents?.images ?? nothing,
    quotes: contents?.quotes ?? nothing,
    unsent: (entry(state.outbox, sessionId) ?? nothing).filter(
      (message) => message.delivery !== undefined,
    ),
    ...(named ? { messageId: named.id } : {}),
    ...(named?.joined ? { joined: named.joined } : {}),
    ...(draft ? { draft } : {}),
    ...(started ? { started } : {}),
    ...(sideOf === undefined ? {} : { sideOf }),
    ...(model ? { model } : {}),
    ...(access && access.state !== "refused" ? { access: access.mode } : {}),
    ...(base ? { base } : {}),
  }
}

export function draftsToName(state: WorkspaceState): {
  readonly unnamed: readonly string[]
  readonly emptied: readonly string[]
} {
  const written = new Set([
    ...Object.keys(state.composerText),
    ...Object.keys(state.composerImages),
    ...Object.keys(state.composerQuotes),
  ])
  return {
    unnamed: [...written].filter((id) => {
      const named = entry(state.composerMessages, id)
      return (
        !named ||
        (named.returned !== undefined &&
          !sameContents(named.returned, composerContents(state, id)))
      )
    }),
    emptied: Object.keys(state.composerMessages).filter((id) => !written.has(id)),
  }
}

export function draftsNamed(
  state: WorkspaceState,
  { ids }: { ids: Readonly<Record<string, string>> },
): WorkspaceState {
  const { unnamed, emptied } = draftsToName(state)
  const named = unnamed.filter((sessionId) => Object.hasOwn(ids, sessionId))
  if (named.length === 0 && emptied.length === 0) return state
  return {
    ...state,
    composerMessages: {
      ...emptied.reduce(without, state.composerMessages),
      ...Object.fromEntries(
        named.map((sessionId) => {
          const joined = entry(state.composerMessages, sessionId)?.joined
          return [sessionId, { id: ids[sessionId], ...(joined ? { joined } : {}) }]
        }),
      ),
    },
  }
}

export function keptDraftsReturned(
  state: WorkspaceState,
  { drafts }: { drafts: readonly KeptDraft[] },
): WorkspaceState {
  return drafts.reduce(keptDraftReturned, state)
}

export function chatUnlisted(state: WorkspaceState, sessionId: string): WorkspaceState {
  const held = keptDraft(state, sessionId)
  const unlisted = forgetSession(state, sessionId)
  if (!holdsAnything(held)) return unlisted
  return {
    ...forgetSessionKeepingInput(state, sessionId),
    composerMessages: state.composerMessages,
    composerSpeech: unlisted.composerSpeech,
    outbox: held.unsent.length
      ? { ...unlisted.outbox, [sessionId]: held.unsent.map(unconfirmed) }
      : unlisted.outbox,
    returnedDrafts: { ...unlisted.returnedDrafts, [sessionId]: homeless(held) },
  }
}

export function draftFateUnknown(
  state: WorkspaceState,
  sessionId: string,
): WorkspaceState {
  const returned = entry(state.returnedDrafts, sessionId)
  if (!returned) return state
  return {
    ...state,
    returnedDrafts: {
      ...state.returnedDrafts,
      [sessionId]: { ...returned, isHere: false },
    },
  }
}

export function draftsRehomed(
  state: WorkspaceState,
  { moved, gone }: DraftsRehomed,
): WorkspaceState {
  const mayLeave = (id: string) => !sessionOf(state, id) && !onScreen(state, id)
  const letGo = (current: WorkspaceState, id: string) =>
    forgetSession({ ...current, drafts: without(current.drafts, id) }, id)
  const forgotten = gone.filter(mayLeave).reduce(letGo, state)
  return moved
    .filter(({ id }) => mayLeave(id))
    .reduce((current, { id, gatewayId }) => {
      const kept = keptDraft(current, id)
      return holdsAnything(kept)
        ? keptDraftReturned(letGo(current, id), keptDraftUnder(kept, gatewayId))
        : current
    }, forgotten)
}

const homeless = ({ sideOf }: KeptDraft) => ({
  isHere: false,
  ...(sideOf === undefined ? {} : { sideOf }),
})

function keptDraftReturned(state: WorkspaceState, kept: KeptDraft): WorkspaceState {
  const { sessionId } = kept
  const arrived = new Set(
    entry(state.transcripts, sessionId)?.messages.map((message) => message.id),
  )
  const outbox = entry(state.outbox, sessionId) ?? nothing
  const sent = new Set(outbox.map((message) => message.id))
  const unsent = kept.unsent
    .filter((message) => !arrived.has(message.id) && !sent.has(message.id))
    .map(unconfirmed)
  const isPlaced =
    sessionOf(state, sessionId) !== undefined || draftOf(state, sessionId) !== undefined
  const placed = isPlaced ? state : homeReturned(state, kept, unsent.length > 0)
  const rows: WorkspaceState =
    unsent.length > 0
      ? {
          ...placed,
          outbox: { ...placed.outbox, [sessionId]: [...unsent, ...outbox] },
        }
      : placed
  return kept.messageId !== undefined && arrived.has(kept.messageId)
    ? rows
    : contentsReturned(rows, kept)
}

function homeReturned(
  state: WorkspaceState,
  kept: KeptDraft,
  hasUnsent: boolean,
): WorkspaceState {
  const { sessionId, access, model, base } = kept
  const wasListed = state.removed.some((removal) => removal.sessionId === sessionId)
  const restored = baseAfterRestart(
    base,
    kept.started?.channelId,
    kept.unsent.some(({ delivery }) => !base || delivery?.state === "sending"),
  )
  const settings: WorkspaceState = {
    ...state,
    chosenModels: model
      ? { ...state.chosenModels, [sessionId]: model }
      : state.chosenModels,
    accessChoices: access
      ? {
          ...state.accessChoices,
          [sessionId]: { mode: access, state: "chosen", captured: true },
        }
      : state.accessChoices,
    baseChoices: restored
      ? { ...state.baseChoices, [sessionId]: restored }
      : state.baseChoices,
  }
  if (kept.started && hasUnsent && !wasListed)
    return withSession(settings, { ...kept.started, status: "idle" })
  if (kept.draft && !wasListed)
    return { ...settings, drafts: { ...state.drafts, [sessionId]: kept.draft } }
  return {
    ...state,
    returnedDrafts: {
      ...state.returnedDrafts,
      [sessionId]: homeless(kept),
    },
  }
}

function contentsReturned(state: WorkspaceState, kept: KeptDraft): WorkspaceState {
  const { sessionId, messageId } = kept
  if (!kept.text && !kept.images.length && !kept.quotes.length) return state
  const now = composerContents(state, sessionId)
  const text = [kept.text, now?.text?.text ?? ""].filter((part) => part !== "").join("\n")
  const images = [...kept.images, ...(now?.images ?? nothing)]
  const quotes = [...kept.quotes, ...(now?.quotes ?? nothing)]
  const revision = state.composerRevision + 1
  const joined: WorkspaceState = {
    ...state,
    composerRevision: revision,
    composerText: text
      ? { ...state.composerText, [sessionId]: { text, revision } }
      : state.composerText,
    composerImages: images.length
      ? { ...state.composerImages, [sessionId]: images }
      : state.composerImages,
    composerQuotes: quotes.length
      ? { ...state.composerQuotes, [sessionId]: quotes }
      : state.composerQuotes,
  }
  const named = entry(state.composerMessages, sessionId)
  if (messageId === undefined) return joined
  const message: ComposerMessage =
    now && named
      ? {
          id: named.id,
          joined: {
            id: messageId,
            text: kept.text,
            imageIds: kept.images.map((image) => image.id),
            quoteIds: kept.quotes.map((quote) => quote.id),
          },
        }
      : {
          id: messageId,
          returned: composerContents(joined, sessionId),
          ...(kept.joined ? { joined: kept.joined } : {}),
        }
  return {
    ...joined,
    composerMessages: { ...joined.composerMessages, [sessionId]: message },
  }
}

export function draftsToAskFor(state: WorkspaceState): readonly string[] {
  if (state.status !== "ready") return []
  return Object.entries(state.returnedDrafts)
    .filter(([sessionId, { isHere }]) => !isHere && !sessionOf(state, sessionId))
    .map(([sessionId]) => sessionId)
}

export function draftFateLearned(
  state: WorkspaceState,
  { sessionId, fate }: { sessionId: string; fate: ChatFate },
): WorkspaceState {
  const returned = entry(state.returnedDrafts, sessionId)
  if (!returned || sessionOf(state, sessionId)) return state
  if (fate === "deleted") return forgetSession(state, sessionId)
  return {
    ...state,
    returnedDrafts: {
      ...state.returnedDrafts,
      [sessionId]: { ...returned, isHere: true },
    },
  }
}
