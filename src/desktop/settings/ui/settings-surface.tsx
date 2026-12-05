import type { HostKind } from "../../../host/features"
import type { SettingsTabId } from "../model/settings-catalogue"
import { SettingsLayout } from "./settings-layout"
import { useSettingsSurface } from "./use-settings-surface"

export default function SettingsSurface(props: {
  hostKind: HostKind
  browserSurface: boolean
  tab?: SettingsTabId
  onClose: () => void
}) {
  return <SettingsLayout {...useSettingsSurface(props)} />
}
