import { offerPage } from "../../../browser/live-pages"
import { keptPage, type ClickPoint } from "../../../browser/model/link-preview"
import type { WorkspaceState } from "../../application/workspace-state"
import { parseRemoteQualifiedId } from "../../model/gateway-id"
import type { WorkspaceCommand } from "./commands"
import { selectFocusedSessionId } from "./selectors"
import { workspaceActions } from "./slice"

export interface LinkPage {
  readonly url: string
  readonly private: boolean
  readonly sessionId: string | null
}

export type OpenLinkPage = (page: LinkPage) => WorkspaceCommand<string | null>

export interface LinkLanding {
  readonly label: string
  readonly offered: (state: { workspace: WorkspaceState }) => boolean
  readonly open: OpenLinkPage
  readonly beside?: {
    readonly offered: () => WorkspaceCommand<boolean>
    readonly open: OpenLinkPage
  }
}

export const panelLanding: LinkLanding = {
  label: "Open in panel",
  offered: (state) => selectFocusedSessionId(state) !== null,
  open:
    ({ url, private: priv, sessionId }) =>
    (dispatch, getState, { newId }) => {
      const id = newId()
      dispatch(
        workspaceActions.pageOpenedInPanel({
          id,
          url,
          private: priv,
          ...(sessionId ? { origin: sessionId } : {}),
        }),
      )
      return Object.hasOwn(getState().workspace.pageStarts, id) ? id : null
    },
}

export function previewLink({
  url,
  private: priv = false,
  sessionId,
  from = null,
}: {
  url: string
  private?: boolean
  sessionId?: string | null
  from?: ClickPoint | null
}): WorkspaceCommand {
  return (dispatch, getState, { newId }) =>
    void dispatch(
      workspaceActions.linkPreviewStepped({
        kind: "opened",
        id: newId(),
        url,
        private: priv,
        sessionId:
          sessionId === undefined ? selectFocusedSessionId(getState()) : sessionId,
        from,
      }),
    )
}

export function keepLinkPreview(open: OpenLinkPage): WorkspaceCommand {
  return (dispatch, getState) => {
    const preview = getState().workspace.linkPreview
    if (!preview) return
    const { live, ...page } = keptPage(
      preview,
      preview.sessionId !== null && parseRemoteQualifiedId(preview.sessionId) !== null,
    )
    const to = dispatch(open({ ...page, sessionId: preview.sessionId }))
    if (to === null) return
    if (live) offerPage(to, preview.id)
    dispatch(workspaceActions.linkPreviewStepped({ kind: "closed", id: preview.id }))
  }
}
