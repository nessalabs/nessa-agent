import { useEffect, useId, useRef, useState, type FormEvent, type ReactNode } from "react"
import { Dialog } from "@nessa-ui/react/dialog"
import { Button } from "@nessa-ui/react/button"
import { Checkbox } from "@nessa-ui/react/checkbox"
import type { VaultController, VaultDialog as View } from "../application/controller"
import type { BiometricStatus, VaultSource } from "../application/ports"
import { vaultFailureCopy as copy } from "./failure-copy"
import {
  fewestCharacters,
  fits,
  NewPasswordFields,
  PasswordField,
  useNewPassword,
} from "./password-fields"
import {
  CodeField,
  codeStepAbout,
  codeStepBusy,
  codeStepTitle,
  RecoveryCodeSteps,
  useRecoveryCode,
} from "./recovery-code"
import { useSecondsLeft, waitLabel } from "./wait"
import "./vault.css"

type Actions = Pick<
  VaultController,
  "submit" | "submitCode" | "submitNew" | "use" | "useBiometric" | "cancel" | "retry"
>
type Of<Kind extends View["kind"]> = Extract<View, { kind: Kind }>

export interface VaultDialogProps {
  readonly view: Exclude<View, { kind: "closed" }>
  readonly source: VaultSource
  readonly container: HTMLElement | null
  readonly actions: Actions
}

export function VaultDialog({ view, source, container, actions }: VaultDialogProps) {
  const held = useRef<{ password: string; remember: boolean }>(undefined)
  const needsCode = view.kind === "setup" && view.needsCode === true
  const standing = "standing" in view ? view.standing : undefined
  const wait = useSecondsLeft(standing?.retryAfterSeconds ?? 0, standing)
  const busy = "busy" in view && view.busy
  useEffect(() => {
    if (!needsCode && !busy) held.current = undefined
  }, [needsCode, busy])
  const { step, steps } = useRecoveryCode(source, needsCode, () => {
    if (held.current) void actions.submit(held.current.password, held.current.remember)
  })
  const { title, description } = needsCode
    ? { title: codeStepTitle(step), description: codeStepAbout(step) }
    : heading(view)
  return (
    <Dialog
      container={container}
      title={title}
      description={description}
      open
      onOpenChange={(shown) => {
        if (!shown && !codeStepBusy(step)) actions.cancel()
      }}
    >
      <div className="vault-dialog" data-vault-dialog={view.kind}>
        {view.kind === "checking" ? (
          <p role="status">Opening secure storage…</p>
        ) : view.kind === "unavailable" ? (
          <>
            <p role="alert">{copy[view.failure]}</p>
            <div className="vault-actions">
              <Button onClick={actions.retry}>Try again</Button>
            </div>
          </>
        ) : view.kind === "new-password" ? (
          <NewPasswordForm view={view} actions={actions} />
        ) : view.kind === "unlock" ? (
          view.way === "code" ? (
            <CodeForm view={view} actions={actions} />
          ) : (
            <UnlockForm view={view} wait={wait} actions={actions} />
          )
        ) : needsCode ? (
          <RecoveryCodeSteps
            step={step}
            steps={steps}
            settingUp
            onCancel={actions.cancel}
          />
        ) : (
          <SetupForm
            view={view}
            onCancel={actions.cancel}
            onSubmit={(password, remember) => {
              held.current = { password, remember }
              void actions.submit(password, remember)
            }}
          />
        )}
      </div>
    </Dialog>
  )
}

function heading(view: Exclude<View, { kind: "closed" }>) {
  switch (view.kind) {
    case "setup":
      return {
        title: "Set your Nessa vault password",
        description: "One password for everything Nessa keeps safe.",
      }
    case "new-password":
      return {
        title: "Set a new password",
        description: "Your vault is open. Pick a password for next time.",
      }
    case "unlock":
      return {
        title: "Unlock Nessa",
        description:
          view.way === "code"
            ? "Enter the recovery code you saved."
            : view.biometric?.saved
              ? "Use Touch ID or enter your password to use protected data."
              : "Enter your password to use protected data.",
      }
    default:
      return { title: "Unlock Nessa", description: undefined }
  }
}

function SetupForm({
  view,
  onSubmit,
  onCancel,
}: {
  view: Of<"setup">
  onSubmit: (password: string, remember: boolean) => void
  onCancel: () => void
}) {
  const id = useId()
  const fields = useNewPassword()
  const [remember, setRemember] = useState(true)
  const fewest = fewestCharacters(view.standing.shortPassword)
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (view.busy || !fields.matches()) return
    const { password } = fields.typed
    fields.clear()
    onSubmit(password, view.biometric?.available === true && remember)
  }
  return (
    <form onSubmit={submit}>
      <NewPasswordFields id={id} label="Password" fields={fields} busy={view.busy} />
      <TouchId
        id={id}
        biometric={view.biometric}
        remember={remember}
        busy={view.busy}
        onChange={setRemember}
      />
      <NewPasswordHint id={id} shortPassword={view.standing.shortPassword} />
      <Refusals mismatch={fields.mismatch} failure={view.failure} />
      <Buttons id={id} biometric={view.biometric}>
        <Button type="button" variant="tinted" onClick={onCancel} disabled={view.busy}>
          Later
        </Button>
        <Button
          type="submit"
          disabled={view.busy || !fits(fields.typed.password, fewest)}
        >
          {view.busy ? "Creating…" : "Create vault"}
        </Button>
      </Buttons>
    </form>
  )
}

function UnlockForm({
  view,
  wait,
  actions,
}: {
  view: Of<"unlock">
  wait: number
  actions: Actions
}) {
  const id = useId()
  const [password, setPassword] = useState("")
  const [remember, setRemember] = useState(true)
  const { biometric, busy, standing } = view
  const waiting = wait > 0
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (busy || waiting) return
    setPassword("")
    void actions.submit(password, biometric?.available === true && remember)
  }
  return (
    <form onSubmit={submit}>
      <PasswordField
        id={`${id}-password`}
        label="Password"
        autoComplete="current-password"
        value={password}
        disabled={busy || waiting}
        describedBy={`${id}-hint`}
        first
        onChange={setPassword}
      />
      {view.fingerprint ? (
        <p role="status" className="vault-hint">
          Waiting for Touch ID…
        </p>
      ) : null}
      <TouchId
        id={id}
        biometric={biometric}
        remember={remember}
        busy={busy}
        onChange={setRemember}
      />
      <p id={`${id}-hint`} className="vault-hint">
        {waiting
          ? "Each wrong password after this wait doubles it."
          : "Unlock once until Nessa quits."}
      </p>
      {waiting ? (
        <p role="alert">
          Too many wrong passwords. Try again in{" "}
          <span className="vault-wait" role="timer" aria-live="off">
            {waitLabel(wait)}
          </span>
          .
        </p>
      ) : view.failure === "vault_cooldown" ? null : (
        <Refusals failure={view.failure} />
      )}
      {standing.recoveryCodeSetAtMs === undefined ? null : (
        <Button
          type="button"
          variant="link"
          size="sm"
          className="vault-link"
          disabled={busy}
          onClick={() => actions.use("code")}
        >
          Use recovery code
        </Button>
      )}
      <Buttons id={id} biometric={biometric}>
        <Button type="button" variant="ghost" onClick={actions.cancel} disabled={busy}>
          Later
        </Button>
        {biometric?.saved ? (
          <Button
            type="button"
            variant="secondary"
            disabled={busy || waiting}
            onClick={() => {
              void actions.useBiometric()
            }}
          >
            Use Touch ID
          </Button>
        ) : null}
        <Button
          type="submit"
          disabled={busy || waiting || !fits(password, fewestCharacters(true))}
        >
          {busy && !view.fingerprint ? "Unlocking…" : "Unlock"}
        </Button>
      </Buttons>
    </form>
  )
}

function CodeForm({ view, actions }: { view: Of<"unlock">; actions: Actions }) {
  const id = useId()
  const [code, setCode] = useState("")
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (!view.busy && code.trim() !== "") void actions.submitCode(code)
  }
  return (
    <form onSubmit={submit}>
      <CodeField id={id} value={code} disabled={view.busy} onChange={setCode} />
      <p id={`${id}-hint`} className="vault-hint">
        Capitals and dashes don’t matter.
      </p>
      <Refusals failure={view.failure} />
      <div className="vault-actions">
        <Button
          type="button"
          variant="ghost"
          disabled={view.busy}
          onClick={() => actions.use("password")}
        >
          Use password
        </Button>
        <Button type="submit" disabled={view.busy || code.trim() === ""}>
          {view.busy ? "Unlocking…" : "Unlock"}
        </Button>
      </div>
    </form>
  )
}

function NewPasswordForm({
  view,
  actions,
}: {
  view: Of<"new-password">
  actions: Actions
}) {
  const id = useId()
  const fields = useNewPassword()
  const { shortPassword } = view.standing
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (view.busy || !fields.matches()) return
    const { password } = fields.typed
    fields.clear()
    void actions.submitNew(password)
  }
  return (
    <form onSubmit={submit}>
      <NewPasswordFields id={id} label="New password" fields={fields} busy={view.busy} />
      <NewPasswordHint id={id} shortPassword={shortPassword} />
      <Refusals mismatch={fields.mismatch} failure={view.failure} />
      <div className="vault-actions">
        <Button
          type="button"
          variant="ghost"
          onClick={actions.cancel}
          disabled={view.busy}
        >
          Later
        </Button>
        <Button
          type="submit"
          disabled={
            view.busy || !fits(fields.typed.password, fewestCharacters(shortPassword))
          }
        >
          {view.busy ? "Saving…" : "Set password"}
        </Button>
      </div>
    </form>
  )
}

export function NewPasswordHint({
  id,
  shortPassword,
}: {
  id: string
  shortPassword: boolean
}) {
  const fewest = fewestCharacters(shortPassword)
  return (
    <p id={`${id}-hint`} className="vault-hint">
      {shortPassword
        ? `${fewest} digits or more. Nessa never sees it and can’t reset it.`
        : `${fewest} characters or more on this computer. Avoid common passwords and repeated text.`}
    </p>
  )
}

export function Refusals({
  mismatch = false,
  failure,
}: {
  mismatch?: boolean
  failure?: keyof typeof copy | undefined
}) {
  if (mismatch) return <p role="alert">The passwords don’t match.</p>
  return failure ? <p role="alert">{copy[failure]}</p> : null
}

function TouchId({
  id,
  biometric,
  remember,
  busy,
  onChange,
}: {
  id: string
  biometric: BiometricStatus | undefined
  remember: boolean
  busy: boolean
  onChange: (remember: boolean) => void
}) {
  if (!biometric?.available || biometric.saved) return null
  return (
    <label className="vault-remember" htmlFor={`${id}-remember`}>
      <Checkbox
        id={`${id}-remember`}
        checked={remember}
        disabled={busy}
        onChange={(event) => onChange(event.target.checked)}
      />
      Use Touch ID to unlock next time
    </label>
  )
}

function Buttons({
  id,
  biometric,
  children,
}: {
  id: string
  biometric: BiometricStatus | undefined
  children: ReactNode
}) {
  const [help, setHelp] = useState(false)
  return (
    <>
      <div className="vault-actions">
        <button
          type="button"
          className="vault-help"
          aria-label="About your vault"
          aria-expanded={help}
          aria-controls={`${id}-help`}
          onClick={() => setHelp((value) => !value)}
        >
          ?
        </button>
        {children}
      </div>
      {help ? (
        <ul id={`${id}-help`} className="vault-details">
          <li>Protected data is encrypted on this device.</li>
          <li>Unlock lasts until Nessa quits or its gateway restarts.</li>
          <li>If you forget your password, only your recovery code opens the vault.</li>
          {biometric?.available ? (
            <li>
              Touch ID keeps your password in the keychain. Changing fingerprints turns it
              off.
            </li>
          ) : null}
        </ul>
      ) : null}
    </>
  )
}
