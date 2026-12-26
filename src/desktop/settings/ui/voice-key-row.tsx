/**
 * Settings › Connections › Accounts › Voice: the OpenAI key voice calls are
 * minted with. The gateway keeps it in its vault and never gives it back;
 * the row says only whether one is saved, and offers to add it (in a
 * dialog) or remove it.
 */
import { useContext, useEffect, useRef, useState } from "react"
import type { VoiceKeyOutcome } from "../../voice/adapters/voice-gateway"
import { useVaultSettled, useVaultUnlock } from "../../../vault"
import { setting } from "../model/settings-catalogue"
import { FoundSetting, ItemRow, RowAction } from "./settings-controls"
import { ServiceMark } from "./service-mark"
import { VoiceKeyContext } from "./settings-wiring"
import { VoiceKeyDialog } from "./voice-key-button"

export function VoiceKeyRow() {
  const gateway = useContext(VoiceKeyContext)
  const ensure = useVaultUnlock()
  const vaultSettled = useVaultSettled()
  const reads = useRef(0)
  const entry = setting("voice")
  const found = useContext(FoundSetting) === "voice"
  const [saved, setSaved] = useState<boolean | undefined>(undefined)
  const [asking, setAsking] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [locked, setLocked] = useState(false)

  const take = (outcome: VoiceKeyOutcome) => {
    setLocked(outcome.kind === "refused" && outcome.fix === "unlock")
    if (outcome.kind === "read") {
      setSaved(outcome.keySaved)
      setError(null)
    } else setError(outcome.sentence)
  }
  useEffect(() => {
    if (!gateway) return
    let current = true
    const revision = ++reads.current
    void gateway.read().then((outcome) => {
      if (current && revision === reads.current) take(outcome)
    })
    return () => {
      current = false
    }
  }, [gateway, vaultSettled])

  const forget = async () => {
    if (!gateway || busy) return
    reads.current += 1
    setBusy(true)
    try {
      if (!(await ensure())) {
        setError("Unlock Nessa to remove the key.")
        return
      }
      reads.current += 1
      const outcome = await gateway.forget()
      reads.current += 1
      take(outcome)
    } finally {
      setBusy(false)
    }
  }

  // One word of state, and one button: the key is typed in a dialog.
  return (
    <>
      <ItemRow
        unavailable={!gateway}
        setting="voice"
        found={found}
        leading={<ServiceMark service="openai" />}
        label={entry.label}
        detail={
          locked
            ? "Locked"
            : (error ??
              (saved === undefined ? undefined : saved ? "Connected" : entry.detail))
        }
        data-voice-key={saved ? "saved" : undefined}
        control={
          locked ? (
            <RowAction disabled={busy} onClick={() => void ensure()}>
              Unlock
            </RowAction>
          ) : saved ? (
            <RowAction disabled={busy} onClick={() => void forget()}>
              Remove
            </RowAction>
          ) : (
            <RowAction disabled={busy} onClick={() => setAsking(true)}>
              Connect…
            </RowAction>
          )
        }
      />
      {asking ? (
        <VoiceKeyDialog
          onClose={(next) => {
            setAsking(false)
            if (next) {
              reads.current += 1
              setSaved(true)
              setError(null)
            }
          }}
        />
      ) : null}
    </>
  )
}
