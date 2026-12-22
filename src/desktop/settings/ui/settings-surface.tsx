import type { HostKind } from "../../../host/features"
import type { SettingsTabId } from "../model/settings-catalogue"
import { SettingsLayout } from "./settings-layout"
import { LeaveSettings } from "./settings-wiring"
import { useSettingsSurface } from "./use-settings-surface"

export default function SettingsSurface(props: {
  hostKind: HostKind
  browserSurface: boolean
  tab?: SettingsTabId
  onClose: () => void
}) {
  return (
    <LeaveSettings.Provider value={props.onClose}>
      <SettingsLayout {...useSettingsSurface(props)} />
    </LeaveSettings.Provider>
  )
}
