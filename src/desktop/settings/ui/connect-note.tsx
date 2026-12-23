import { useContext } from "react"
import { Button } from "@nessa-ui/react/button"
import { SettingsOpenTab } from "./settings-controls"
import { useGatewayRegistry } from "./settings-wiring"

export function ConnectNote() {
  const openTab = useContext(SettingsOpenTab)
  const registry = useGatewayRegistry()
  return (
    <div className="settings-connect-note" role="status">
      <span>Connect to Nessa to change these.</span>
      {registry ? (
        <Button size="sm" type="button" onClick={() => openTab("gateways")}>
          Connect
        </Button>
      ) : null}
    </div>
  )
}
