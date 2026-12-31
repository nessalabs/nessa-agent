import {
  closePermissionGrant,
  onPermissionGuideView,
  openPermissionGrant,
  permissionGrantStatus,
} from "../../../host"
import type { GrantPort } from "../model/grant-port"

export const hostGrants: GrantPort = {
  status: permissionGrantStatus,
  open: openPermissionGrant,
  close: closePermissionGrant,
  onView: onPermissionGuideView,
}
