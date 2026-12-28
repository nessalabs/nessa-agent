import { useVaultSource, useVaultTouchId } from "../../../vault"
import { VaultPassphraseControl, VaultRecoveryCodeControl } from "../../../vault/settings"
import { useContext } from "react"
import { OwnNewCodeRow } from "../../account-key/ui/new-code-row"
import { SavedKeyRows } from "./saved-key-rows"
import { setting } from "../model/settings-catalogue"
import { FoundSetting, Group, ItemRow, Row, Toggle } from "./settings-controls"

export function SecurityTab() {
  const vault = useVaultSource()
  if (!vault)
    return (
      <p className="settings-footnote">
        Open Nessa’s desktop app to change how it locks.
      </p>
    )
  return (
    <>
      <Group>
        <Row id="vault-passphrase">
          <VaultPassphraseControl />
        </Row>
        <Row id="vault-recovery-code">
          <VaultRecoveryCodeControl />
        </Row>
        <OwnNewCodeRow />
        <TouchIdRow />
      </Group>
      <SavedKeyRows />
    </>
  )
}

function TouchIdRow() {
  const touchId = useVaultTouchId()
  const found = useContext(FoundSetting) === "vault-touch-id"
  const entry = setting("vault-touch-id")
  if (!touchId?.available) return null
  return (
    <ItemRow
      setting="vault-touch-id"
      found={found}
      label={entry.label}
      detail={touchId.saved ? undefined : entry.detail}
      control={
        <Toggle
          checked={touchId.saved}
          disabled={!touchId.saved || touchId.busy}
          onChange={(on) => {
            if (!on) void touchId.forget()
          }}
        />
      }
    />
  )
}
