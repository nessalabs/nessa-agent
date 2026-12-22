import type { FormEvent } from "react"
import { VaultCodeField } from "../../../vault/settings"

export const formId = (id: string) => `${id}-form`

export function CodeForm({
  id,
  onSubmit,
  ...field
}: {
  id: string
  label?: string
  value: string
  disabled: boolean
  onChange: (value: string) => void
  onSubmit: () => void
}) {
  return (
    <form
      id={formId(id)}
      className="account-key-field"
      onSubmit={(event: FormEvent) => {
        event.preventDefault()
        if (!field.disabled && field.value.trim() !== "") onSubmit()
      }}
    >
      <VaultCodeField id={id} {...field} />
      <p id={`${id}-hint`} className="account-key-hint">
        Capitals and dashes don’t matter.
      </p>
    </form>
  )
}
