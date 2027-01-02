import type { OpenedImage } from "../../../conversation"
import { companionKey, type CompanionRef } from "./companion.ts"

export type ArtifactMode = "viewing" | "editing"

export interface ArtifactChoices {
  readonly mode: ArtifactMode
  readonly outline: boolean
  readonly comments: boolean
  readonly thread?: string | undefined
}

export const firstArtifactChoices: ArtifactChoices = {
  mode: "viewing",
  outline: false,
  comments: false,
}

export interface FileTabs {
  readonly open: readonly string[]
  readonly active: string | null
}

interface ViewBase {
  readonly sessionId: string
  readonly sideChat: boolean
  readonly sidebarHidden: boolean
}

export type ChangesMode = "overview" | "guide" | "diff"

export type SidebarChoice = "unset" | "shown" | "hidden"

export type ChatView =
  | (ViewBase & { readonly kind: "decisions"; readonly askId: string | null })
  | (ViewBase & {
      readonly kind: "outputs"
      readonly tabs: FileTabs
      readonly artifact: ArtifactChoices
    })
  | (ViewBase & {
      readonly kind: "artifact"
      readonly gatewayId: string
      readonly artifactId: string
      readonly artifact: ArtifactChoices
    })
  | (ViewBase & {
      readonly kind: "changes"
      readonly mode: ChangesMode
      readonly turnId: string | null
      readonly chosen: SidebarChoice
    })
  | (ViewBase & { readonly kind: "image"; readonly image: OpenedImage })
  | (ViewBase & { readonly kind: "companion"; readonly companion: CompanionRef })

export type ChatViewRequest =
  | {
      readonly kind: "decisions"
      readonly sessionId: string
      readonly askId?: string | null
    }
  | { readonly kind: "outputs"; readonly sessionId: string; readonly file?: string }
  | {
      readonly kind: "changes"
      readonly sessionId: string
      readonly turnId?: string
    }
  | { readonly kind: "image"; readonly sessionId: string; readonly image: OpenedImage }
  | {
      readonly kind: "companion"
      readonly sessionId: string
      readonly companion: CompanionRef
    }
  | {
      readonly kind: "artifact"
      readonly sessionId: string
      readonly gatewayId: string
      readonly artifactId: string
      readonly choices?: Partial<ArtifactChoices>
    }

export interface ChatDetailsCard {
  readonly pane: number
  readonly instant: boolean
}

export interface ChatDetails {
  readonly card: ChatDetailsCard | null
  readonly view: ChatView | null
  readonly hidden: readonly HiddenCompanion[]
}

export interface HiddenCompanion {
  readonly sessionId: string
  readonly companion: CompanionRef
}

export const noChatDetails: ChatDetails = { card: null, view: null, hidden: [] }

export type ChatDetailsEvent =
  | { readonly kind: "toggleCard"; readonly pane: number; readonly instant: boolean }
  | { readonly kind: "closeCard" }
  | { readonly kind: "openView"; readonly view: ChatViewRequest }
  | { readonly kind: "closeView" }
  | { readonly kind: "hideCompanion"; readonly hide: HiddenCompanion }
  | { readonly kind: "setSideChat"; readonly shown: boolean }
  | { readonly kind: "setSidebarHidden"; readonly hidden: boolean }
  | { readonly kind: "setFileTabs"; readonly tabs: FileTabs }
  | { readonly kind: "setChangesMode"; readonly mode: ChangesMode }
  | { readonly kind: "setChangesTurn"; readonly turnId: string | null }
  | { readonly kind: "setArtifactChoices"; readonly choices: Partial<ArtifactChoices> }
  | {
      readonly kind: "keep"
      readonly panes: readonly number[]
      readonly left: readonly string[]
    }

type ChangesChatView = Extract<ChatView, { kind: "changes" }>

const inMode = (view: ChangesChatView, mode: ChangesMode): ChangesChatView => ({
  ...view,
  mode,
  sidebarHidden:
    mode === "diff"
      ? view.chosen === "unset" || view.chosen === "hidden"
      : view.sidebarHidden,
})

const ofTurn = (view: ChangesChatView, turnId: string | null): ChangesChatView =>
  turnId === null || view.mode === "diff"
    ? { ...view, turnId }
    : { ...inMode(view, "diff"), turnId }

export function chatViewOf(request: ChatViewRequest): ChatView {
  const base = { sessionId: request.sessionId, sideChat: false, sidebarHidden: false }
  switch (request.kind) {
    case "decisions":
      return { ...base, kind: "decisions", askId: request.askId ?? null }
    case "outputs":
      return {
        ...base,
        kind: "outputs",
        tabs: request.file
          ? { open: [request.file], active: request.file }
          : { open: [], active: null },
        artifact: firstArtifactChoices,
      }
    case "artifact":
      return {
        ...base,
        sideChat: true,
        kind: "artifact",
        gatewayId: request.gatewayId,
        artifactId: request.artifactId,
        artifact: { ...firstArtifactChoices, ...request.choices },
      }
    case "changes":
      return ofTurn(
        { ...base, kind: "changes", mode: "overview", turnId: null, chosen: "unset" },
        request.turnId ?? null,
      )
    case "image":
      return { ...base, kind: "image", image: request.image }
    case "companion":
      return { ...base, sideChat: true, kind: "companion", companion: request.companion }
  }
}

const isSame = (one: HiddenCompanion, other: HiddenCompanion) =>
  one.sessionId === other.sessionId &&
  companionKey(one.companion) === companionKey(other.companion)

export const isHidden = ({ hidden }: ChatDetails, asked: HiddenCompanion) =>
  hidden.some((each) => isSame(each, asked))

const withoutOpened = (
  hidden: readonly HiddenCompanion[],
  view: ChatViewRequest,
): readonly HiddenCompanion[] =>
  view.kind === "companion" ? hidden.filter((each) => !isSame(each, view)) : hidden

export function stepChatDetails(
  state: ChatDetails,
  event: ChatDetailsEvent,
): ChatDetails {
  switch (event.kind) {
    case "toggleCard":
      if (state.view) return state
      if (state.card?.pane === event.pane) return { ...state, card: null }
      return { ...state, card: { pane: event.pane, instant: event.instant } }
    case "closeCard":
      return state.card ? { ...state, card: null } : state
    case "openView":
      return {
        card: null,
        view: chatViewOf(event.view),
        hidden: withoutOpened(state.hidden, event.view),
      }
    case "hideCompanion":
      return isHidden(state, event.hide)
        ? state
        : { ...state, hidden: [...state.hidden, event.hide] }
    case "closeView":
      return state.view ? { ...state, view: null } : state
    case "setSideChat":
      if (!state.view || state.view.sideChat === event.shown) return state
      return { ...state, view: { ...state.view, sideChat: event.shown } }
    case "setSidebarHidden": {
      const view = state.view
      if (!view || view.sidebarHidden === event.hidden) return state
      if (view.kind !== "changes")
        return { ...state, view: { ...view, sidebarHidden: event.hidden } }
      if (view.mode !== "diff") return state
      return {
        ...state,
        view: {
          ...view,
          sidebarHidden: event.hidden,
          chosen: event.hidden ? "hidden" : "shown",
        },
      }
    }
    case "setChangesMode": {
      const view = state.view
      if (view?.kind !== "changes" || view.mode === event.mode) return state
      return { ...state, view: inMode(view, event.mode) }
    }
    case "setChangesTurn": {
      const view = state.view
      if (view?.kind !== "changes" || view.turnId === event.turnId) return state
      return { ...state, view: ofTurn(view, event.turnId) }
    }
    case "setFileTabs": {
      if (state.view?.kind !== "outputs") return state
      const switched = event.tabs.active !== state.view.tabs.active
      return {
        ...state,
        view: {
          ...state.view,
          tabs: event.tabs,
          artifact: switched
            ? { ...state.view.artifact, mode: "viewing", comments: false }
            : state.view.artifact,
        },
      }
    }
    case "setArtifactChoices": {
      const view = state.view
      if (view?.kind !== "outputs" && view?.kind !== "artifact") return state
      const artifact = { ...view.artifact, ...event.choices }
      if (
        artifact.mode === view.artifact.mode &&
        artifact.outline === view.artifact.outline &&
        artifact.comments === view.artifact.comments &&
        artifact.thread === view.artifact.thread
      )
        return state
      return { ...state, view: { ...view, artifact } }
    }
    case "keep": {
      const cardGone = state.card !== null && !event.panes.includes(state.card.pane)
      const viewGone = state.view !== null && event.left.includes(state.view.sessionId)
      const hidden = state.hidden.filter(
        ({ sessionId }) => !event.left.includes(sessionId),
      )
      const isHiddenGone = hidden.length !== state.hidden.length
      if (!cardGone && !viewGone && !isHiddenGone) return state
      return {
        card: cardGone ? null : state.card,
        view: viewGone ? null : state.view,
        hidden: isHiddenGone ? hidden : state.hidden,
      }
    }
  }
}

export function cardOpenOn(state: ChatDetails, pane: number): ChatDetailsCard | null {
  return state.card?.pane === pane ? state.card : null
}

export function workspaceKeysSuspended(state: ChatDetails): boolean {
  return state.view !== null
}
