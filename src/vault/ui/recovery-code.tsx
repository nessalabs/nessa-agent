import {
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type FormEvent,
} from "react"
import { Button } from "@nessa-ui/react/button"
import { Input } from "@nessa-ui/react/input"
import { writeClipboardText } from "../../host"
import { RecoveryCodeController } from "../application/code-controller"
import type { VaultSource } from "../application/ports"
import type { CodeStep } from "../model/recovery-code"
import { vaultFailureCopy } from "./failure-copy"

type Steps = Pick<RecoveryCodeController, "saved" | "showAgain" | "makeAgain" | "confirm">

export function useRecoveryCode(
  source: VaultSource,
  open: boolean,
  onConfirmed: () => void,
): { readonly step: CodeStep | undefined; readonly steps: Steps } {
  const steps = useMemo(() => new RecoveryCodeController(source), [source])
  const step = useSyncExternalStore(steps.subscribe, steps.snapshot)
  const confirmed = useRef(onConfirmed)
  useEffect(() => {
    confirmed.current = onConfirmed
  })
  useEffect(() => {
    if (!open) return
    steps.start()
    return steps.stop
  }, [open, steps])
  const done = open && step?.kind === "confirmed"
  useEffect(() => {
    if (done) confirmed.current()
  }, [done])
  return { step: open ? step : undefined, steps }
}

export function codeStepTitle(step: CodeStep | undefined): string {
  return step?.kind === "typing" || step?.kind === "confirming"
    ? "Check your recovery code"
    : "Keep your recovery code"
}

export function codeStepBusy(step: CodeStep | undefined): boolean {
  return step?.kind === "confirming" || step?.kind === "confirmed"
}

export function RecoveryCodeSteps({
  step,
  steps,
  replaces = false,
  settingUp = false,
  onCancel,
}: {
  step: CodeStep | undefined
  steps: Steps
  replaces?: boolean
  settingUp?: boolean
  onCancel: () => void
}) {
  switch (step?.kind) {
    case undefined:
    case "making":
      return <p role="status">Making your code…</p>
    case "failed":
    case "unsure":
      return (
        <>
          <p role="alert">
            {settingUp && step.kind === "unsure"
              ? "Nessa couldn’t confirm that code, so it isn’t in use. Make another one."
              : vaultFailureCopy[step.failure]}
          </p>
          <div className="vault-actions">
            <Button variant="ghost" onClick={onCancel}>
              Close
            </Button>
            {settingUp || step.kind === "failed" ? (
              <Button onClick={steps.makeAgain}>Try again</Button>
            ) : null}
          </div>
        </>
      )
    case "shown":
      return (
        <ShownCode
          code={step.code}
          replaces={replaces}
          onSaved={steps.saved}
          onCancel={onCancel}
        />
      )
    case "typing":
    case "confirming":
    case "confirmed":
      return <TypedCode step={step} steps={steps} />
  }
}

function ShownCode({
  code,
  replaces,
  onSaved,
  onCancel,
}: {
  code: string
  replaces: boolean
  onSaved: () => void
  onCancel: () => void
}) {
  const [copied, setCopied] = useState<"yes" | "failed">()
  return (
    <>
      <p className="vault-hint">
        If you forget your password or lose this computer, only this code opens your
        vault. Nessa can’t show it again.
        {replaces
          ? " Your old code stops opening this vault. It can still open synced artifacts until your Nessa Cloud account has the new one."
          : null}
      </p>
      <div className="vault-code">
        <code data-recovery-code>{code}</code>
        <Button
          variant="secondary"
          size="28"
          onClick={() => {
            writeClipboardText(code).then(
              () => setCopied("yes"),
              () => setCopied("failed"),
            )
          }}
        >
          {copied === "yes" ? "Copied" : "Copy"}
        </Button>
      </div>
      {copied === "failed" ? (
        <p role="alert">Nessa couldn’t copy it. Select the code instead.</p>
      ) : null}
      <div className="vault-actions">
        <Button variant="ghost" onClick={onCancel}>
          Cancel
        </Button>
        <Button onClick={onSaved}>I’ve saved it</Button>
      </div>
    </>
  )
}

function TypedCode({
  step,
  steps,
}: {
  step: Extract<CodeStep, { kind: "typing" | "confirming" | "confirmed" }>
  steps: Steps
}) {
  const id = useId()
  const [typed, setTyped] = useState("")
  const busy = step.kind !== "typing"
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (!busy && typed.trim() !== "") void steps.confirm(typed)
  }
  return (
    <form onSubmit={submit}>
      <CodeField id={id} value={typed} disabled={busy} onChange={setTyped} />
      <p id={`${id}-hint`} className="vault-hint">
        Type or paste it from where you saved it. Capitals and dashes don’t matter.
      </p>
      {step.kind === "typing" && step.failure ? (
        <p role="alert">{vaultFailureCopy[step.failure]}</p>
      ) : null}
      <div className="vault-actions">
        <Button
          type="button"
          variant="ghost"
          disabled={busy}
          onClick={() => {
            setTyped("")
            steps.showAgain()
          }}
        >
          Show it again
        </Button>
        <Button type="submit" disabled={busy || typed.trim() === ""}>
          {busy ? "Checking…" : "Confirm"}
        </Button>
      </div>
    </form>
  )
}

export function CodeField({
  id,
  value,
  disabled,
  onChange,
}: {
  id: string
  value: string
  disabled: boolean
  onChange: (value: string) => void
}) {
  const field = useRef<HTMLInputElement>(null)
  useEffect(() => {
    if (!disabled) field.current?.focus()
  }, [disabled])
  return (
    <>
      <label htmlFor={`${id}-code`}>Recovery code</label>
      <Input
        ref={field}
        id={`${id}-code`}
        className="vault-code-field"
        autoComplete="off"
        autoCapitalize="characters"
        autoCorrect="off"
        spellCheck={false}
        maxLength={128}
        value={value}
        disabled={disabled}
        aria-describedby={`${id}-hint`}
        onChange={(event) => onChange(event.target.value)}
      />
    </>
  )
}
