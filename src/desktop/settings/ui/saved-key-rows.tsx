import { useContext, useEffect, useRef, useState } from "react"
import { useVaultSettled, useVaultUnlock } from "../../../vault"
import {
  savedSecretDetail,
  type Answered,
  type SavedSecrets,
  type SecretsGateway,
} from "../../secrets/model/named-secrets"
import type { SecretRefusal } from "../../secrets/model/secret-step"
import { problemWords } from "../../secrets/model/secret-words"
import { SecretsContext } from "../../secrets/ui/secrets-context"
import { setting } from "../model/settings-catalogue"
import { FoundSetting, Group, ItemRow, RowAction } from "./settings-controls"

const SETTING = "saved-keys"

function useSavedKeys(gateway: SecretsGateway) {
  const ensure = useVaultUnlock()
  const settled = useVaultSettled()
  const newest = useRef(0)
  const [saved, setSaved] = useState<SavedSecrets>()
  const [refusal, setRefusal] = useState<SecretRefusal>()
  const [busy, setBusy] = useState(false)
  const [round, setRound] = useState(0)

  const take = (told: Answered<SavedSecrets>) => {
    setRefusal(told.ok ? undefined : told.why)
    if (told.ok) setSaved(told.value)
  }
  useEffect(() => {
    const mine = ++newest.current
    void gateway.list().then((told) => {
      if (mine === newest.current) take(told)
    })
    return () => {
      newest.current += 1
    }
  }, [gateway, settled, round])

  const forget = async (name: string) => {
    setBusy(true)
    const told = await gateway.forget(name)
    newest.current += 1
    take(told)
    setBusy(false)
  }
  const look = () => setRound((now) => now + 1)
  return { saved, refusal, busy, forget, look, unlock: () => void ensure() }
}

export function SavedKeyRows() {
  const gateway = useContext(SecretsContext)
  return gateway ? <SavedKeys gateway={gateway} /> : null
}

function SavedKeys({ gateway }: { gateway: SecretsGateway }) {
  const keys = useSavedKeys(gateway)
  const found = useContext(FoundSetting) === SETTING
  const [asking, setAsking] = useState<string>()
  const { label, detail } = setting(SETTING)
  const items = keys.saved?.items ?? []
  const locked = keys.saved?.vaultLocked === true
  return (
    <Group title={label}>
      {items.map((secret, at) => {
        const { name } = secret
        const sure = asking === name
        return (
          <ItemRow
            key={name}
            setting={SETTING}
            found={found && at === 0}
            label={name}
            detail={sure ? "Delete this key?" : savedSecretDetail(secret)}
            data-saved-key={name}
            control={
              sure ? (
                <>
                  <RowAction onClick={() => setAsking(undefined)}>Cancel</RowAction>
                  <RowAction
                    disabled={keys.busy}
                    aria-label={`Delete ${name} for good`}
                    onClick={() =>
                      void keys.forget(name).then(() => setAsking(undefined))
                    }
                  >
                    Delete
                  </RowAction>
                </>
              ) : (
                <RowAction
                  disabled={keys.busy}
                  aria-label={`Delete ${name}`}
                  onClick={() => setAsking(name)}
                >
                  Delete
                </RowAction>
              )
            }
          />
        )
      })}
      {keys.refusal || locked || items.length === 0 ? (
        <ItemRow
          setting={SETTING}
          found={found && items.length === 0}
          label={keys.refusal || locked ? "Keys in the vault" : "No saved keys"}
          detail={
            keys.refusal
              ? problemWords(keys.refusal)
              : locked
                ? "Locked"
                : keys.saved
                  ? detail
                  : "Loading…"
          }
          control={
            keys.refusal ? (
              <RowAction onClick={keys.look}>Try again</RowAction>
            ) : locked ? (
              <RowAction onClick={keys.unlock}>Unlock</RowAction>
            ) : undefined
          }
        />
      ) : null}
    </Group>
  )
}
