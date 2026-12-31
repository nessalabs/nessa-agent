import { PERMISSIONS, type GrantStatus, type Permission } from "../../../host"
import type { PermissionGrants } from "../model/grant-port"

const PREVIEW_STATUS: Readonly<Record<string, GrantStatus>> = {
  "screen-recording": "not-granted",
  accessibility: "granted",
}

function status(permission: Permission): Promise<GrantStatus> {
  return Promise.resolve(
    Object.hasOwn(PREVIEW_STATUS, permission)
      ? PREVIEW_STATUS[permission]
      : "not-granted",
  )
}

export const previewGrants: PermissionGrants = {
  offered: PERMISSIONS,
  grants: {
    status,
    open: async (permission) => ({ status: await status(permission), attempt: null }),
    close: () => Promise.resolve(),
    onView: () => Promise.resolve(() => {}),
  },
}
