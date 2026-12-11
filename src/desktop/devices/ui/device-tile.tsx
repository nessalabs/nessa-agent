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
  figure?: ReactNode
  afloat?: boolean
  name: string
  kind: string
  status: DeviceStatus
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
