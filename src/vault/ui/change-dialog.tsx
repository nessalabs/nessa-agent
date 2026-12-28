import { useEffect, useId, useRef, useState, type FormEvent } from "react"
import { Dialog } from "@nessa-ui/react/dialog"
import { Button } from "@nessa-ui/react/button"
import type { VaultChangeView } from "../application/change-controller"
import type { VaultSource } from "../application/ports"
import { NewPasswordHint, Refusals } from "./dialog"
import { vaultFailureCopy } from "./failure-copy"
import {
  fewestCharacters,
  fits,
  NewPasswordFields,
  useNewPassword,
} from "./password-fields"
import {
  codeStepAbout,
  codeStepBusy,
  codeStepTitle,
  RecoveryCodeSteps,
  useRecoveryCode,
} from "./recovery-code"
import "./vault.css"

export function VaultChangeDialog({
  view,
  source,
  container,
  onSubmit,
  onClose,
  onUnlock,
}: {
  view: Exclude<VaultChangeView, { kind: "closed" }>
  source: VaultSource
  container: HTMLElement | null
  onSubmit: (passphrase: string) => Promise<void>
  onClose: () => void
  onUnlock: () => void
}) {
  const id = useId()
  const fields = useNewPassword()
  const shortPassword = useShortPassword(source)
  const held = useRef<string>(undefined)
  const busy = view.kind === "form" && view.busy
  const needsCode = view.kind === "form" && view.needsCode === true
  useEffect(() => {
    if (!needsCode && !busy) held.current = undefined
  }, [needsCode, busy])
  const { step, steps } = useRecoveryCode(source, needsCode, () => {
    if (held.current !== undefined) void onSubmit(held.current)
  })
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (view.kind !== "form" || busy || !fields.matches()) return
    const { password } = fields.typed
    fields.clear()
    held.current = password
    void onSubmit(password)
  }
  return (
    <Dialog
      container={container}
      open
      title={needsCode ? codeStepTitle(step) : "Change vault password"}
      description={
        needsCode
          ? codeStepAbout(step)
          : view.kind === "form"
            ? "This locks the vault. Unlock it again after."
            : undefined
      }
      onOpenChange={(open) => {
        if (!open && !busy && !codeStepBusy(step)) onClose()
      }}
    >
      <div className="vault-dialog" data-vault-change={view.kind}>
        {view.kind === "finished" ? (
          <>
            <p role={view.failure ? "alert" : "status"}>
              {view.failure
                ? vaultFailureCopy[view.failure]
                : "Your password changed. Your vault is locked; unlock with the new password."}
            </p>
            <div className="vault-actions">
              <Button variant="tinted" onClick={onClose}>
                Close
              </Button>
              <Button onClick={onUnlock}>Unlock vault</Button>
            </div>
          </>
        ) : needsCode ? (
          <RecoveryCodeSteps step={step} steps={steps} onCancel={onClose} />
        ) : (
          <form onSubmit={submit}>
            <NewPasswordFields id={id} label="New password" fields={fields} busy={busy} />
            <NewPasswordHint id={id} shortPassword={shortPassword} />
            <p className="vault-hint">
              Copied credentials and old backups aren’t revoked.
            </p>
            <Refusals mismatch={fields.mismatch} failure={view.failure} />
            <div className="vault-actions">
              <Button type="button" variant="tinted" onClick={onClose} disabled={busy}>
                Cancel
              </Button>
              <Button
                type="submit"
                disabled={
                  busy || !fits(fields.typed.password, fewestCharacters(shortPassword))
                }
              >
                {busy ? "Changing…" : "Change password"}
              </Button>
            </div>
          </form>
        )}
      </div>
    </Dialog>
  )
}

function useShortPassword(source: VaultSource): boolean {
  const [short, setShort] = useState(false)
  useEffect(() => {
    let live = true
    source.status().then(
      (standing) => {
        if (live) setShort(standing.shortPassword)
      },
      () => {},
    )
    return () => {
      live = false
    }
  }, [source])
  return short
}
