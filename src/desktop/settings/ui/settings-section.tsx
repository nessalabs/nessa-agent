import { useContext, type ReactNode } from "react"
import { settingsTab, type SettingsTabId } from "../model/settings-catalogue"
import { SettingsGateOpen } from "./settings-controls"

export function Section({ id, children }: { id: SettingsTabId; children: ReactNode }) {
  const gateOpen = useContext(SettingsGateOpen)
  const gate = settingsTab(id).gate
  if (gate !== undefined && !gateOpen(gate)) return null
  return (
    <div className="settings-section" data-section={id}>
      {children}
    </div>
  )
}
