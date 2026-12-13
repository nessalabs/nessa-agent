import type { PermissionRow } from "./browser-everyday"

function titled(prompt: string): string {
  return prompt.charAt(0).toUpperCase() + prompt.slice(1)
}

export function PermissionPrompt({
  origin,
  prompt,
  onAllow,
  onDeny,
}: {
  origin: string
  prompt: string
  onAllow: () => void
  onDeny: () => void
}) {
  return (
    <div className="workspace-browser-permission">
      <p>
        {origin} wants the {prompt}
      </p>
      <button type="button" onClick={onAllow}>
        Allow
      </button>
      <button type="button" onClick={onDeny}>
        Deny
      </button>
    </div>
  )
}

export function PermissionMemory({
  rows,
  onReset,
}: {
  rows: readonly PermissionRow[]
  onReset: () => void
}) {
  if (rows.length === 0) return null
  return (
    <div className="workspace-browser-permission">
      <ul>
        {rows.map((row) => (
          <li key={row.prompt}>
            {titled(row.prompt)} {row.answer === "allow" ? "allowed" : "denied"}
          </li>
        ))}
      </ul>
      <button type="button" onClick={onReset}>
        Reset
      </button>
    </div>
  )
}
