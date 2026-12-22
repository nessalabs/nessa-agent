import type { AppViewRef } from "../../model/pane-item"
import type { WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

export function openAppView({
  app,
  beside,
}: {
  app: AppViewRef
  beside: boolean
}): WorkspaceCommand {
  return (dispatch, _getState, { measure, newId }) => {
    const opened = { app, room: measure(), draftId: newId() }
    dispatch(
      beside
        ? workspaceActions.openedAppBeside(opened)
        : workspaceActions.openApp(opened),
    )
  }
}
