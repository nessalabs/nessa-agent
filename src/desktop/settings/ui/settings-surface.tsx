import type { HostKind } from "../../../host/features"
import { isSettingsTab } from "../model/settings-catalogue"
import { SettingsLayout } from "./settings-layout"
import { useSettingsSurface } from "./use-settings-surface"

export default function SettingsSurface({
  tab,
  ...props
}: {
  hostKind: HostKind
  browserSurface: boolean
  tab?: unknown
  onClose: () => void
}) {
  return (
    <SettingsLayout
      {...useSettingsSurface({ ...props, ...(isSettingsTab(tab) ? { tab } : {}) })}
    />
  )
}
