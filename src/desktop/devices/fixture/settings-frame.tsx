import { useState, type ReactNode } from "react"
import {
  SettingsHeaderPlace,
  SettingsOwnHeader,
  settingsHeadingId,
} from "../../settings/ui/settings-controls"
import { SettingsMasthead } from "../../settings/ui/settings-masthead"

export function SettingsFrame({
  title,
  children,
}: {
  title: string
  children: ReactNode
}) {
  const [place, setPlace] = useState<HTMLElement | null>(null)
  const [ownHeader, setOwnHeader] = useState(false)
  return (
    <div className="settings-column settings-page">
      {ownHeader ? null : (
        <SettingsMasthead
          title={title}
          actions={<span ref={setPlace} className="settings-header-actions" />}
          headingId={settingsHeadingId}
        />
      )}
      <div className="settings-panel">
        <SettingsHeaderPlace.Provider value={place}>
          <SettingsOwnHeader.Provider value={setOwnHeader}>
            {children}
          </SettingsOwnHeader.Provider>
        </SettingsHeaderPlace.Provider>
      </div>
    </div>
  )
}
