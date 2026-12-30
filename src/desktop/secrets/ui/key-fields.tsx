import { useEffect, useId, useRef, useState, type ReactNode } from "react"
import { Input } from "@nessa-ui/react/input"
import { isSecretName, secretName } from "../model/find-secrets"
import {
  isWholeKey,
  pasted,
  type KeepIn,
  type StepProblem,
  type StepRow,
} from "../model/secret-step"
import { problemOfOneKey } from "../model/secret-words"
import "./key-fields.css"

export function KeyFields({
  name: fixed,
  label,
  busy,
  problem: refused,
  focused = false,
  onKeep,
  onCancel,
  children,
}: {
  name?: string
  label: string
  busy: boolean
  problem: StepProblem | undefined
  focused?: boolean
  onKeep: (row: StepRow, keepIn: KeepIn) => void
  onCancel?: () => void
  children: (submit: (keepIn: KeepIn) => void) => ReactNode
}) {
  const ids = useId()
  const keyField = useRef<HTMLInputElement>(null)
  const nameField = useRef<HTMLInputElement>(null)
  const [row, setRow] = useState<StepRow>({
    value: "",
    service: undefined,
    name: fixed ?? "",
  })
  const [odd, setOdd] = useState<StepProblem>()
  const problem = odd ?? refused
  const atName = problem === "name_missing" || problem === "secret_name_taken"
  useEffect(() => {
    if (focused) keyField.current?.focus()
  }, [focused])

  const submit = (keepIn: KeepIn) => {
    const wrong = !isWholeKey(row.value)
      ? "key_missing"
      : isSecretName(row.name)
        ? undefined
        : "name_missing"
    setOdd(wrong)
    if (wrong === undefined) onKeep(row, keepIn)
    else (wrong === "key_missing" ? keyField : nameField).current?.focus()
  }
  const change = (next: StepRow) => {
    setOdd(undefined)
    setRow(next)
  }
  const said = `${ids}-problem`
  return (
    <form
      className="key-fields"
      aria-label={label}
      aria-busy={busy || undefined}
      data-key-form={fixed ?? ""}
      data-escape-cancels={onCancel ? "" : undefined}
      onSubmit={(event) => {
        event.preventDefault()
        if (!busy) submit("vault")
      }}
      onKeyDown={(event) => {
        if (event.key !== "Escape" || event.nativeEvent.isComposing || !onCancel) return
        event.preventDefault()
        event.stopPropagation()
        if (!busy) onCancel()
      }}
    >
      {fixed === undefined ? (
        <Input
          ref={nameField}
          className="key-fields-name"
          placeholder="NAME"
          aria-label="Name for the key"
          aria-invalid={atName || undefined}
          aria-describedby={atName ? said : undefined}
          autoComplete="off"
          autoCapitalize="characters"
          spellCheck={false}
          disabled={busy}
          value={row.name}
          onChange={(event) => change({ ...row, name: secretName(event.target.value) })}
        />
      ) : null}
      <Input
        ref={keyField}
        type="password"
        aria-label={fixed === undefined ? "Key" : `Key for ${fixed}`}
        placeholder="Paste the key"
        aria-invalid={(problem !== undefined && !atName) || undefined}
        aria-describedby={problem !== undefined && !atName ? said : undefined}
        autoComplete="off"
        spellCheck={false}
        disabled={busy}
        value={row.value}
        onChange={(event) => change(pasted(row, event.target.value))}
      />
      {problem ? (
        <p id={said} role="alert" className="key-fields-problem">
          {problemOfOneKey(problem)}
        </p>
      ) : null}
      {children(submit)}
    </form>
  )
}
