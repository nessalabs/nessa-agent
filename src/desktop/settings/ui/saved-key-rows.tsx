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
import { Question } from "../../ui/question"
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
        return (
          <ItemRow
            key={name}
            setting={SETTING}
            found={found && at === 0}
            label={name}
            detail={savedSecretDetail(secret)}
            data-saved-key={name}
            control={
              <RowAction
                disabled={keys.busy}
                aria-label={`Delete ${name}`}
                onClick={() => setAsking(name)}
              >
                Delete
              </RowAction>
            }
          />
        )
      })}
      {asking === undefined ? null : (
        <Question
          name="saved-key"
          title={`Delete ${asking}?`}
          says="Agents can’t use it any more, and Nessa can’t bring it back."
          keep="Cancel"
          confirm="Delete"
          onKeep={() => setAsking(undefined)}
          onConfirm={() => {
            setAsking(undefined)
            void keys.forget(asking)
          }}
        />
      )}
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
