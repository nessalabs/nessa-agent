import type { ReactNode } from "react"

export function AwsField({
  label,
  note,
  children,
}: {
  label: string
  note: string
  children: ReactNode
}) {
  return (
    <label className="aws-field">
      <span className="aws-field-label">{label}</span>
      {children}
      <span className="devices-muted aws-field-note">{note}</span>
    </label>
  )
}
