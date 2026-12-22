import type { HostKind } from "../../../host/features"
import { isSettingsTab } from "../model/settings-catalogue"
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
  onClose: () => void
}) {
  // Only a tab Settings has: anything else — a click's event handed on
  // as the tab, say — opens it where it opens by default, rather than
  // throwing as it renders and taking the window with it.
  const tab = isSettingsTab(asked) ? asked : undefined
  return (
    <LeaveSettings.Provider value={props.onClose}>
      <SettingsLayout {...useSettingsSurface({ ...props, tab })} />
    </LeaveSettings.Provider>
  )
}
