/**
 * One device in the Devices list: its figure, its name with a dot and a word
 * for how it stands, and what it is underneath. A tile that opens something
 * is a button.
 */
import { DeviceFigure, type DeviceFigureKind } from "@nessa-ui/react/device-figure"
import type { ReactNode } from "react"
import { statusWord, type DeviceStatus } from "../model/devices"

export function Dot({ status }: { status: DeviceStatus }) {
  return <i className="devices-dot" data-status={status} aria-hidden="true" />
}

export function Tile({
  art,
  figure,
  afloat,
  name,
  kind,
  status,
  said = statusWord(status),
  footer,
  onClick,
  ...data
}: {
  art?: DeviceFigureKind
  /** Drawn in place of `art`: a picture of its own, such as a cloud's mark. */
  figure?: ReactNode
  /** A boat bobs on its water while it is not dimmed. */
  afloat?: boolean
  name: string
  kind: string
  status: DeviceStatus
  /** The status in words, when the device's own word says more than `status`'s. */
  said?: string
  footer?: ReactNode
  onClick?: () => void
  [data: `data-${string}`]: string
}) {
  const body = (
    <>
      <div className="devices-stage">
        {figure ?? (
          <DeviceFigure
            kind={art ?? "server"}
            afloat={afloat}
            dimmed={status === "offline"}
            className="devices-tile-figure"
          />
        )}
      </div>
      <div className="devices-tile-body">
        <div className="devices-tile-row">
          <span className="devices-tile-name">{name}</span>
          <span className="devices-status">
            <Dot status={status} />
            {said}
          </span>
        </div>
        <span className="devices-muted">{kind}</span>
        {footer !== undefined ? <div className="devices-tile-foot">{footer}</div> : null}
      </div>
    </>
  )
  return onClick ? (
    <button
      type="button"
      className="devices-tile"
      onClick={onClick}
      aria-label={`${name}, ${said}`}
      {...data}
    >
      {body}
    </button>
  ) : (
    <div className="devices-tile" {...data}>
      {body}
    </div>
  )
}
