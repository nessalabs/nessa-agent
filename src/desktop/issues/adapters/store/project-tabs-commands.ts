import {
  newSession,
  type WorkspaceCommand,
} from "../../../workspace/adapters/store/commands"
import { placesActions } from "./places-slice"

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
