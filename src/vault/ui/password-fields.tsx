import { useEffect, useRef, useState } from "react"
import { Input } from "@nessa-ui/react/input"
import contract from "../../../protocol/defaults/vault-contract.json"

export const fewestCharacters = (shortPassword: boolean) =>
  shortPassword ? contract.minimumCharacters : contract.minimumAloneCharacters

export interface NewPassword {
  readonly password: string
  readonly again: string
}

export const noPassword: NewPassword = { password: "", again: "" }

export const fits = (password: string, fewest: number) =>
  Array.from(password).length >= fewest &&
  new TextEncoder().encode(password).length <= contract.maximumPassphraseBytes

export function useNewPassword() {
  const [typed, setTyped] = useState(noPassword)
  const [mismatch, setMismatch] = useState(false)
  const clear = () => {
    setTyped(noPassword)
    setMismatch(false)
  }
  const matches = () => {
    const same = typed.password === typed.again
    setMismatch(!same)
    return same
  }
  const edit = (next: Partial<NewPassword>) => {
    setTyped((now) => ({ ...now, ...next }))
    setMismatch(false)
  }
  return { typed, mismatch, clear, matches, edit }
}

export function NewPasswordFields({
  id,
  label,
  fields,
  busy,
}: {
  id: string
  label: string
  fields: ReturnType<typeof useNewPassword>
  busy: boolean
}) {
  return (
    <>
      <PasswordField
        id={`${id}-password`}
        label={label}
        autoComplete="new-password"
        value={fields.typed.password}
        disabled={busy}
        describedBy={`${id}-hint`}
        first
        onChange={(password) => fields.edit({ password })}
      />
      <PasswordField
        id={`${id}-again`}
        label={`${label} again`}
        autoComplete="new-password"
        value={fields.typed.again}
        disabled={busy}
        onChange={(again) => fields.edit({ again })}
      />
    </>
  )
}

export function PasswordField({
  id,
  label,
  autoComplete,
  value,
  disabled,
  describedBy,
  first = false,
  onChange,
}: {
  id: string
  label: string
  autoComplete: "new-password" | "current-password"
  value: string
  disabled: boolean
  describedBy?: string
  first?: boolean
  onChange: (value: string) => void
}) {
  const field = useRef<HTMLInputElement>(null)
  useEffect(() => {
    if (first && !disabled) field.current?.focus()
  }, [first, disabled])
  return (
    <>
      <label htmlFor={id}>{label}</label>
      <Input
        ref={field}
        id={id}
        type="password"
        autoComplete={autoComplete}
        value={value}
        disabled={disabled}
        aria-describedby={describedBy}
        onChange={(event) => onChange(event.target.value)}
      />
    </>
  )
}
