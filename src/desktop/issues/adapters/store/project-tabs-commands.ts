import {
  loadWorkspace,
  newSession,
  sendOrKeep,
  showContent,
  type WorkspaceCommand,
} from "../../../workspace/adapters/store/commands"
import {
  channelOf,
  sessionOf,
  type WorkspaceState,
  chatGateway,
} from "../../../workspace/application/workspace-state"
import {
  LOCAL_GATEWAY_ID,
  qualifyEntityId,
  readsFrom,
} from "../../../workspace/model/gateway-id"
import { workspaceActions } from "../../../workspace/adapters/store/slice"
import type { LibraryOpening } from "../../../library"
import type { NewTabChoice, OpenedArtifact } from "../../model/project-tabs"
import { placesActions, selectMayOpen, type PlacesState } from "./places-slice"
import { paneByKey, type PaneKey } from "../../../split-panes/model/pane-layout"
import { channelOfPlace, leadOf, parkedPane, selectHeldPages } from "./project-tabs-root"
import { stripTabs } from "../../model/page-panes"
import { generalSpaceOf } from "../../model/general-tabs"
import {
  appSpaceOf,
  librarySpace,
  placeOfProject,
  projectOfPlace,
} from "../../model/space"

export function showProject(project: string): WorkspaceCommand {
  return (dispatch, _getState, { newId }) =>
    void dispatch(placesActions.projectShown({ project, draftId: newId() }))
}

export function showLibrary(opening?: LibraryOpening): WorkspaceCommand {
  return (dispatch, getState, { newId }) => {
    const { shown } = (getState() as unknown as { issues: { places: PlacesState } })
      .issues.places
    const at = { project: librarySpace, draftId: newId() }
    dispatch(showContent({ content: "panes" }))
    if (opening) {
      dispatch(placesActions.libraryOpenedAt({ at: opening, draftId: newId() }))
      return
    }
    dispatch(
      shown.kind === "project" && shown.project === librarySpace
        ? placesActions.leadShown(at)
        : placesActions.projectShown(at),
    )
  }
}

export function showApp(appId: string): WorkspaceCommand {
  return (dispatch) => {
    dispatch(showContent({ content: "panes" }))
    dispatch(showProject(appSpaceOf(appId)))
  }
}

export function newTask(): WorkspaceCommand {
  return (dispatch, getState) => {
    const root = getState() as unknown as { issues: { places: PlacesState } }
    const { shown } = root.issues.places
    if (shown.kind === "project" && !selectMayOpen(root, shown.project, "tasks"))
      dispatch(placesActions.allShown())
    dispatch(placesActions.newTaskAsked())
  }
}

export function openArtifactTab(
  project: string,
  artifact: OpenedArtifact,
): WorkspaceCommand {
  return (dispatch, _getState, { newId }) =>
    void dispatch(placesActions.artifactOpened({ project, artifact, draftId: newId() }))
}

export function holdsChat(state: WorkspaceState, sessionId: string | null): boolean {
  if (sessionId === null) return false
  return (
    sessionOf(state, sessionId) !== undefined || Object.hasOwn(state.drafts, sessionId)
  )
}

export function readsChats(state: WorkspaceState, sessionId: string): boolean {
  const gatewayId = chatGateway(state, sessionId)
  const gateway = Object.hasOwn(state.gateways, gatewayId)
    ? state.gateways[gatewayId]
    : undefined
  return (
    state.status === "ready" &&
    (gatewayId === LOCAL_GATEWAY_ID || (gateway !== undefined && readsFrom(gateway)))
  )
}

export function learnChatFate(
  project: string,
  tab: string,
  sessionId: string,
): WorkspaceCommand<Promise<void>> {
  return async (dispatch, _getState, { workspace }) => {
    const fate = await workspace.chatFate?.(sessionId).catch(() => undefined)
    if (fate) dispatch(placesActions.artifactChatFate({ project, tab, sessionId, fate }))
  }
}

export function showArtifactChat(
  project: string,
  tab: string,
): WorkspaceCommand<Promise<ChatStart>> {
  return async (dispatch, getState, { newId }) => {
    const artifact = () => {
      const { places } = (getState() as unknown as PlacesRoot).issues
      const at = places.projects[project]?.tabs.find((each) => each.id === tab)
      return at?.kind === "artifact" ? at : undefined
    }
    const held = () => holdsChat(getState().workspace, artifact()?.chat.sessionId ?? null)
    const show = () => {
      const at = artifact()
      if (!at) return
      dispatch(
        placesActions.artifactChatShown({
          project,
          tab,
          held: held(),
          draftId: qualifyEntityId(at.gatewayId, newId()),
        }),
      )
    }
    if (!held()) return dispatch(onceListed(project, show))
    show()
    return "started"
  }
}

export function hideArtifactChat(project: string, tab: string): WorkspaceCommand {
  return (dispatch, _getState, { newId }) =>
    void dispatch(placesActions.artifactChatHidden({ project, tab, draftId: newId() }))
}

export function openGeneralSpace(): WorkspaceCommand {
  return (dispatch, _getState, { newId }) => {
    const project = generalSpaceOf(newId())
    dispatch(placesActions.projectShown({ project, draftId: newId() }))
    dispatch(placesActions.newTabAdded({ project }))
  }
}

export function spinOffTab(project: string, tab: string): WorkspaceCommand {
  return (dispatch, _getState, { newId }) =>
    void dispatch(
      placesActions.tabSpunOff({ project, tab, into: generalSpaceOf(newId()) }),
    )
}

export function parkSpace(space: string, into: string): WorkspaceCommand {
  return (dispatch, getState) => {
    const places = (getState() as unknown as { issues: { places: PlacesState } }).issues
      .places
    const tabs = stripTabs(
      places.projects[space]?.tabs ?? [],
      selectHeldPages(getState() as unknown as Parameters<typeof selectHeldPages>[0]),
    )
    dispatch(placesActions.spaceMerged({ from: space, into }))
    const merged = (getState() as unknown as { issues: { places: PlacesState } }).issues
      .places
    const stayed = new Set(merged.projects[space]?.tabs.map((tab) => tab.id))
    for (const tab of tabs)
      if (!stayed.has(tab.id))
        dispatch(placesActions.tabParked({ project: into, tab: tab.id }))
  }
}

export function showLead(project: string): WorkspaceCommand {
  return (dispatch, _getState, { newId }) =>
    void dispatch(placesActions.leadShown({ project, draftId: newId() }))
}

export function selectTab(project: string, tab: string): WorkspaceCommand {
  return (dispatch, _getState, { newId }) =>
    void dispatch(placesActions.tabSelected({ project, tab, draftId: newId() }))
}

export function itemOfPane(pane: PaneKey): WorkspaceCommand<string | null> {
  return (_dispatch, getState) => {
    const { panes } = getState().workspace
    return panes ? (paneByKey(panes, pane)?.item ?? null) : null
  }
}

export function parkPane(pane: PaneKey, carried?: string): WorkspaceCommand<boolean> {
  return (dispatch, getState) => {
    if (carried !== undefined && dispatch(itemOfPane(pane)) !== carried) return false
    const parked = parkedPane(getState() as unknown as PlacesRoot, pane)
    if (parked) dispatch(parked as never)
    return parked !== null
  }
}

export function canParkPane(pane: PaneKey): WorkspaceCommand<boolean> {
  return (_dispatch, getState) =>
    parkedPane(getState() as unknown as PlacesRoot, pane) !== null
}

export function closeTab(project: string, tab: string): WorkspaceCommand {
  return (dispatch, _getState, { newId }) =>
    void dispatch(placesActions.tabClosed({ project, tab, draftId: newId() }))
}

function mayOpenChat(state: unknown, space: string): boolean {
  return selectMayOpen(state as { issues: { places: PlacesState } }, space, "chat")
}

type PlacesRoot = Parameters<typeof channelOfPlace>[0]

function projectAt(state: unknown, space: string): string | null {
  return projectOfPlace(space, (state as PlacesRoot).issues.places.appProjects)
}

export type ChatStart = "started" | "refused" | "left" | "unlisted"

function onceListed(
  space: string,
  run: () => void,
): WorkspaceCommand<Promise<Exclude<ChatStart, "refused">>> {
  return async (dispatch, getState) => {
    const listed = () => {
      const channelId = projectAt(getState(), space)
      return (
        channelId === null || channelOf(getState().workspace, channelId) !== undefined
      )
    }
    if (!listed()) {
      const moves = () => (getState() as unknown as PlacesRoot).issues.places.moves
      const asked = moves()
      await dispatch(loadWorkspace())
      if (moves() !== asked) return "left"
      if (!listed()) return "unlisted"
    }
    run()
    return "started"
  }
}

function startChatIn(
  space: string,
  start: (channelId: string | null) => WorkspaceCommand<unknown>,
): WorkspaceCommand<Promise<ChatStart>> {
  return async (dispatch, getState) => {
    if (!mayOpenChat(getState(), space)) return "refused"
    let refused = false
    const outcome = await dispatch(
      onceListed(space, () => {
        refused = !mayOpenChat(getState(), space)
        if (!refused) dispatch(start(projectAt(getState(), space)))
      }),
    )
    return refused ? "refused" : outcome
  }
}

export function newChatTab(project: string): WorkspaceCommand<Promise<ChatStart>> {
  return startChatIn(project, (channelId) =>
    channelId === null ? chatInPlace(project) : newSession({ channelId, fresh: true }),
  )
}

function chatInPlace(space: string, newTab?: string): WorkspaceCommand<string | null> {
  return (dispatch, getState, { newId }) => {
    const channelId = channelOfPlace(getState() as unknown as PlacesRoot, space)
    const sessionId = dispatch(newSession({ channelId, fresh: true }))
    if (!sessionId) return null
    if (newTab === undefined) dispatch(placesActions.newTabAdded({ project: space }))
    const places = (getState() as unknown as { issues: { places: PlacesState } }).issues
      .places
    const tab = newTab ?? places.projects[space]?.front ?? ""
    keepInPlace(dispatch, newId, space, tab, sessionId)
    return sessionId
  }
}

function keepInPlace(
  dispatch: Parameters<WorkspaceCommand>[0],
  newId: () => string,
  project: string,
  tab: string,
  sessionId: string,
) {
  dispatch(
    placesActions.newTabChosen({
      project,
      tab,
      choice: { kind: "chat", sessionId },
      draftId: newId(),
    }),
  )
  dispatch(placesActions.tabSelected({ project, tab, draftId: newId() }))
}

export function askAboutPage(space: string, url: string): WorkspaceCommand {
  return (dispatch, getState) => {
    if (!mayOpenChat(getState(), space)) return
    dispatch(showProject(space))
    const sessionId = dispatch(chatInPlace(space))
    if (sessionId)
      dispatch(workspaceActions.setComposerText({ sessionId, text: `${url}\n` }))
  }
}

function leadShownIn(state: PlacesRoot, project: string): string | undefined {
  const { appProjects } = state.issues.places
  return placeOfProject(project, appProjects) === project
    ? leadOf(state.workspace, project)
    : undefined
}

export function pickChat(
  project: string,
  sessionId: string,
  inTab: boolean,
): WorkspaceCommand {
  return (dispatch, getState, { newId }) =>
    void dispatch(
      placesActions.chatPicked({
        project,
        sessionId,
        inTab,
        lead: leadShownIn(getState() as unknown as PlacesRoot, project) === sessionId,
        draftId: newId(),
      }),
    )
}

export function peekChat(project: string, sessionId: string | null): WorkspaceCommand {
  return (dispatch, getState, { newId }) => {
    if (sessionId !== null && !Object.hasOwn(getState().workspace.sessions, sessionId))
      return
    dispatch(placesActions.chatPeeked({ project, sessionId, draftId: newId() }))
  }
}

export function chooseInNewTab(
  project: string,
  tab: string,
  choice: NewTabChoice,
): WorkspaceCommand {
  return (dispatch, getState, { newId }) => {
    const lead =
      choice.kind === "chat" &&
      leadShownIn(getState() as unknown as PlacesRoot, project) === choice.sessionId
    dispatch(
      placesActions.newTabChosen({
        project,
        tab,
        choice: lead ? { kind: "lead" } : choice,
        draftId: newId(),
      }),
    )
  }
}

export function newChatInNewTab(
  project: string,
  tab: string,
): WorkspaceCommand<Promise<ChatStart>> {
  return startChatIn(project, (channelId) =>
    channelId === null
      ? chatInPlace(project, tab)
      : (dispatch, _getState, { newId }) => {
          dispatch(placesActions.tabClosed({ project, tab, draftId: newId() }))
          dispatch(newSession({ channelId, fresh: true }))
        },
  )
}

export function unparkTab(project: string, key: string): WorkspaceCommand {
  return (dispatch, _getState, { newId }) =>
    void dispatch(placesActions.parkedUnparked({ project, key, draftId: newId() }))
}

export function askInNewChat(
  project: string,
  text: string,
  closing?: string,
): WorkspaceCommand<Promise<ChatStart>> {
  return startChatIn(project, (channelId) => (dispatch, _getState, { newId }) => {
    if (channelId === null) {
      const sessionId = dispatch(chatInPlace(project, closing))
      if (sessionId) dispatch(sendOrKeep(sessionId, text))
      return
    }
    const sessionId = dispatch(newSession({ channelId, fresh: true }))
    if (!sessionId) return
    if (closing)
      dispatch(placesActions.tabClosed({ project, tab: closing, draftId: newId() }))
    dispatch(sendOrKeep(sessionId, text))
  })
}
