import type { GrantStatus, GuideView, Permission } from "../../../host"

export interface GrantPort {
  status(permission: Permission): Promise<GrantStatus>
  open(permission: Permission): Promise<GrantStatus>
  onView(handler: (view: GuideView | null) => void): Promise<() => void>
}

export interface PermissionGrants {
  readonly grants: GrantPort
  readonly offered: readonly Permission[]
}
