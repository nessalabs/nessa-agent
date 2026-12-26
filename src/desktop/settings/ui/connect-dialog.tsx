import { useId, useRef, type ReactNode, type RefObject } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Input } from "@nessa-ui/react/input"
import { DialogAlert } from "../../ui/dialog-alert"
import { DesktopIcon, type DesktopIconRole } from "../../ui/icons"
import { ServiceMark, type Service } from "./service-mark"
import "./connect-dialog.css"

type Data = { [data: `data-${string}`]: string | boolean | undefined }

export interface Fact extends Data {
  readonly icon: DesktopIconRole
  readonly says: string
}

export interface KeyField {
  readonly label: string
  readonly hint?: string | undefined
  readonly value: string
  readonly onChange: (value: string) => void
  readonly shown?: boolean
  readonly data?: Data
}

export function ServiceDialog({
  service,
  title,
  description,
  facts = [],
  initialFocus,
  onClose,
  children,
  ...data
}: {
  service: Service
  title: string
  description?: string | undefined
  facts?: readonly Fact[]
  initialFocus?: RefObject<HTMLElement | null>
  onClose: () => void
  children: ReactNode
} & Data) {
  const id = useId()
  return (
    <Dialog
      open
      size="md"
      className="service-dialog"
      title={
        <>
          <ServiceMark service={service} size="xl" />
          <span>{title}</span>
        </>
      }
      description={description && <span id={`${id}-about`}>{description}</span>}
      aria-describedby={
        [description && `${id}-about`, facts.length > 0 && `${id}-facts`]
          .filter(Boolean)
          .join(" ") || undefined
      }
      initialFocus={initialFocus}
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
      {...data}
    >
      <div className="service-dialog-body">
        {facts.length > 0 ? (
          <ul id={`${id}-facts`} className="service-dialog-facts">
            {facts.map(({ icon, says, ...rest }) => (
              <li key={says}>
                <DesktopIcon name={icon} />
                <span {...rest}>{says}</span>
              </li>
            ))}
          </ul>
        ) : null}
        {children}
      </div>
    </Dialog>
  )
}

export function ConnectDialog({
  fields,
  keysPage,
  keysFrom,
  confirm,
  confirming = "Connecting…",
  confirmData,
  busy,
  resting = false,
  problem,
  onConnect,
  ...dialog
}: Omit<Parameters<typeof ServiceDialog>[0], "children" | "initialFocus"> & {
  fields: readonly KeyField[]
  keysPage?: string | undefined
  keysFrom?: string | undefined
  confirm: string
  confirming?: string
  confirmData?: Data
  busy: boolean
  resting?: boolean
  problem?: string | undefined
  onConnect: () => void
}) {
  const id = useId()
  const first = useRef<HTMLInputElement>(null)
  const whole = fields.every(({ value }) => value.trim() !== "")
  return (
    <ServiceDialog {...dialog} initialFocus={first}>
      <form
        className="service-dialog-form"
        onSubmit={(event) => {
          event.preventDefault()
          if (whole && !busy && !resting) onConnect()
        }}
      >
        {fields.map(({ label, hint, value, onChange, shown, data }, at) => (
          <div key={label} className="service-dialog-field">
            <span className="service-dialog-label">
              <label htmlFor={`${id}-${at}`}>{label}</label>
              {at === 0 && keysPage ? (
                <a
                  href={keysPage}
                  target="_blank"
                  rel="noreferrer"
                  aria-label={`Get one from ${keysFrom}`}
                >
                  Get one
                  <DesktopIcon name="openInBrowser" />
                </a>
              ) : null}
            </span>
            <Input
              ref={at === 0 ? first : undefined}
              id={`${id}-${at}`}
              type={shown ? "text" : "password"}
              autoComplete="off"
              spellCheck={false}
              placeholder={hint}
              value={value}
              onChange={(event) => onChange(event.target.value)}
              disabled={busy || resting}
              {...data}
            />
          </div>
        ))}
        {problem ? <DialogAlert>{problem}</DialogAlert> : null}
        <Button
          type="submit"
          size="lg"
          disabled={!whole || busy || resting}
          {...confirmData}
        >
          {busy ? confirming : confirm}
        </Button>
      </form>
    </ServiceDialog>
  )
}
