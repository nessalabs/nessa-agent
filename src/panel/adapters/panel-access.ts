import {
  onPermissionGuideView,
  openPermissionGrant,
  permissionGrantStatus,
  restartNessa,
  revealPanel,
  type GrantOpened,
  type GrantStatus,
  type GuideView,
  type Permission,
} from "../../host"

export interface PanelAccessPort {
  status(permission: Permission): Promise<GrantStatus>
  open(permission: Permission): Promise<GrantOpened>
  onView(handler: (view: GuideView | null) => void): Promise<() => void>
  reopen(): Promise<void>
  returnAfterReopening(): void
  takeReturn(): boolean
  reveal(): Promise<void>
}

const RETURNS = "nessa.access.returns"

export const hostPanelAccess: PanelAccessPort = {
  status: permissionGrantStatus,
  open: openPermissionGrant,
  onView: onPermissionGuideView,
  reopen: restartNessa,
  reveal: revealPanel,
  returnAfterReopening() {
    try {
      window.localStorage.setItem(RETURNS, "yes")
    } catch (error) {
      console.warn("The panel will not open by itself after reopening", error)
    }
  },
  takeReturn() {
    try {
      const returns = window.localStorage.getItem(RETURNS) !== null
      window.localStorage.removeItem(RETURNS)
      return returns
    } catch {
      return false
    }
  },
}
