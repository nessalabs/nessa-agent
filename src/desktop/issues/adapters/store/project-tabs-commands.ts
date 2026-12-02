import {
  newSession,
  type WorkspaceCommand,
} from "../../../workspace/adapters/store/commands"
import { placesActions } from "./places-slice"
import { leadOf } from "./project-tabs-root"

export function showProject(project: string): WorkspaceCommand {
  return (dispatch, _getState, { newId }) =>
    void dispatch(placesActions.projectShown({ project, draftId: newId() }))
}

export function showLead(project: string): WorkspaceCommand {
  return (dispatch, _getState, { newId }) =>
    void dispatch(placesActions.leadShown({ project, draftId: newId() }))
}

export function selectTab(project: string, tab: string): WorkspaceCommand {
  return (dispatch, _getState, { newId }) =>
    void dispatch(placesActions.tabSelected({ project, tab, draftId: newId() }))
}

export function closeTab(project: string, tab: string): WorkspaceCommand {
  return (dispatch, _getState, { newId }) =>
    void dispatch(placesActions.tabClosed({ project, tab, draftId: newId() }))
}

export function newChatTab(project: string): WorkspaceCommand {
  return (dispatch) => void dispatch(newSession({ channelId: project, fresh: true }))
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
        lead: leadOf(getState().workspace, project) === sessionId,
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
