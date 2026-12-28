import {
  desktopIconRoles,
  type DesktopIconComponent,
  type DesktopIconFamily,
  type DesktopIconOverrides,
  type DesktopIconRole,
} from "./icon-contract"

export function mergeIconOverrides(
  parent: DesktopIconOverrides,
  own: DesktopIconOverrides | undefined,
): DesktopIconOverrides {
  if (!own) return parent
  const merged: DesktopIconOverrides = { ...parent }
  for (const role of desktopIconRoles) {
    const icon = Object.hasOwn(own, role) ? own[role] : undefined
    if (icon) merged[role] = icon
  }
  return merged
}

export function resolveIcon(
  role: DesktopIconRole,
  {
    local,
    provided,
    builtIn,
  }: {
    local?: DesktopIconComponent
    provided: DesktopIconOverrides
    builtIn: DesktopIconFamily
  },
): DesktopIconComponent {
  if (local) return local
  if (Object.hasOwn(provided, role)) {
    const icon = provided[role]
    if (icon) return icon
  }
  return builtIn[role]
}
