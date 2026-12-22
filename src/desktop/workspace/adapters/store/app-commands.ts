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
  return (dispatch, _getState, { measure }) => {
    dispatch(
      beside
        ? workspaceActions.openedAppBeside({ app, room: measure() })
        : workspaceActions.openApp({ app }),
    )
  }
}
