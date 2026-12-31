import { Check, LockKeyhole, Mic, Monitor, MousePointerClick } from "lucide-react"
import * as React from "react"

import type { AccessRow } from "../model/access"
import type { PanelAccess } from "./use-panel-access"
import "./access-view.css"

const ICONS: Readonly<Record<string, React.ComponentType<{ "aria-hidden": true }>>> = {
  "screen-recording": Monitor,
  accessibility: MousePointerClick,
  microphone: Mic,
}

export function AccessView({
  access,
  ref,
}: {
  access: PanelAccess
  ref: React.RefObject<HTMLElement | null>
}) {
  const heldFocus = React.useRef(false)
  React.useLayoutEffect(() => {
    if (heldFocus.current && document.activeElement === document.body)
      ref.current?.querySelector("button")?.focus()
  }, [access.rows, ref])
  return (
    <section
      ref={ref}
      className="panel-access"
      tabIndex={-1}
      aria-labelledby="panel-access-title"
      onFocus={() => {
        heldFocus.current = true
      }}
    >
      <h2 id="panel-access-title">Let Nessa help on your Mac</h2>
      <ul>
        {access.rows.map((row) => (
          <Row key={row.permission} row={row} access={access} />
        ))}
      </ul>
      <button type="button" className="panel-access-later" onClick={access.pass}>
        Not now
      </button>
    </section>
  )
}

function Row({ row, access }: { row: AccessRow; access: PanelAccess }) {
  const Icon = Object.hasOwn(ICONS, row.permission)
    ? (ICONS[row.permission] ?? LockKeyhole)
    : LockKeyhole
  return (
    <li data-access={row.permission} data-state={row.state}>
      <span className="panel-access-icon">
        <Icon aria-hidden={true} />
      </span>
      <span className="panel-access-words">
        <span>{row.label}</span>
        <span>{row.state === "reopen" ? "Added" : row.reason}</span>
      </span>
      {row.state === "allowed" ? (
        <span className="panel-access-done" role="img" aria-label="Allowed">
          <Check aria-hidden="true" />
        </span>
      ) : row.state === "reopen" ? (
        <button
          type="button"
          className="panel-access-allow"
          aria-label="Reopen Nessa Panel"
          onClick={access.reopen}
        >
          Reopen
        </button>
      ) : (
        <button
          type="button"
          className="panel-access-allow"
          aria-label={`Allow ${row.label}`}
          aria-disabled={access.opening === row.permission}
          onClick={() => {
            if (access.opening !== row.permission) access.allow(row.permission)
          }}
        >
          Allow
        </button>
      )}
    </li>
  )
}
