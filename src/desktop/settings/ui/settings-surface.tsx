import type { HostKind } from "../../../host/features"
import { isSettingsTab, type SettingId } from "../model/settings-catalogue"
import { SettingsLayout } from "./settings-layout"
import { LeaveSettings } from "./settings-wiring"
import { useSettingsSurface } from "./use-settings-surface"

export default function SettingsSurface({
  tab: asked,
  ...props
}: {
  hostKind: HostKind
  browserSurface: boolean
  tab?: unknown
  environment?: string | undefined
  setting?: SettingId | undefined
  about?: string | undefined
  onAbout?: ((found: boolean) => void) | undefined
  onClose: () => void
}) {
  const tab = isSettingsTab(asked) ? asked : undefined
  return (
    <LeaveSettings.Provider value={props.onClose}>
      <SettingsLayout {...useSettingsSurface({ ...props, tab })} />
    </LeaveSettings.Provider>
  )
}
