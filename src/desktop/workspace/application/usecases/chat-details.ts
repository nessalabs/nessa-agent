import {
  stepChatDetails,
  type ChangesMode,
  type ChatDetailsEvent,
  type ChatView,
  type ChatViewRequest,
  type ArtifactChoices,
  type FileTabs,
  type HiddenCompanion,
} from "../../model/chat-details"
import { removedAt } from "../../model/retention"
import { panesOf } from "../../../split-panes/model/pane-layout"
import { sessionOf, type WorkspaceState } from "../workspace-state"
import { namedImageUrls } from "./draft-images"

function step(state: WorkspaceState, event: ChatDetailsEvent): WorkspaceState {
  const chatDetails = stepChatDetails(state.chatDetails, event)
  return chatDetails === state.chatDetails ? state : { ...state, chatDetails }
}

export function toggleChatDetails(
  state: WorkspaceState,
  { pane, instant }: { pane?: number; instant?: boolean },
): WorkspaceState {
  const target = pane ?? state.panes?.focused
  if (target === undefined) return state
  return step(state, { kind: "toggleCard", pane: target, instant: instant ?? false })
}

export function closeChatDetails(state: WorkspaceState): WorkspaceState {
  return step(state, { kind: "closeCard" })
}

export function openView(state: WorkspaceState, view: ChatViewRequest): WorkspaceState {
  if (
    view.kind === "image" &&
    view.image.kind === "url" &&
    !namedImageUrls(state).has(view.image.url)
  )
    return state
  return step(state, { kind: "openView", view })
}

export function closeView(state: WorkspaceState): WorkspaceState {
  return step(state, { kind: "closeView" })
}

export function hideCompanion(
  state: WorkspaceState,
  hide: HiddenCompanion,
): WorkspaceState {
  return step(state, { kind: "hideCompanion", hide })
}

export function setViewSideChat(
  state: WorkspaceState,
  { shown }: { shown: boolean },
): WorkspaceState {
  return step(state, { kind: "setSideChat", shown })
}

export function setViewSidebarHidden(
  state: WorkspaceState,
  { hidden }: { hidden: boolean },
): WorkspaceState {
  return step(state, { kind: "setSidebarHidden", hidden })
}

export function setViewFileTabs(state: WorkspaceState, tabs: FileTabs): WorkspaceState {
  return step(state, { kind: "setFileTabs", tabs })
}

export function setArtifactChoices(
  state: WorkspaceState,
  choices: Partial<ArtifactChoices>,
): WorkspaceState {
  return step(state, { kind: "setArtifactChoices", choices })
}

export function setChangesTurn(
  state: WorkspaceState,
  { turnId }: { readonly turnId: string | null },
): WorkspaceState {
  return step(state, { kind: "setChangesTurn", turnId })
}

export function setChangesMode(
  state: WorkspaceState,
  { mode }: { mode: ChangesMode },
): WorkspaceState {
  return step(state, { kind: "setChangesMode", mode })
}

function hasLeft(
  before: WorkspaceState | undefined,
  state: WorkspaceState,
  { kind, sessionId }: ChatView,
): boolean {
  if (sessionOf(state, sessionId)) return false
  if (kind !== "artifact") return state.status === "ready"
  if (!before) return false
  const removed = removedAt(state.removed, sessionId)
  return (
    sessionOf(before, sessionId) !== undefined ||
    (removed !== undefined && removed !== removedAt(before.removed, sessionId))
  )
}

export function keepChatDetails(
  before: WorkspaceState | undefined,
  state: WorkspaceState,
): WorkspaceState {
  const { card, view } = state.chatDetails
  if (!card && !view) return state
  return step(state, {
    kind: "keep",
    panes: state.panes ? panesOf(state.panes).map((pane) => pane.key) : [],
    left: view && hasLeft(before, state, view) ? [view.sessionId] : [],
  })
}
