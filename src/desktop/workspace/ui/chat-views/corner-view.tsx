import { useLayoutEffect, type ReactNode, type WheelEvent } from "react"
import { IconButton } from "../../../ui/icon-button"
import "./corner-view.css"

const around = 28

export function CornerView({
  title,
  isShown,
  size: { height, round },
  onOpen,
  onHide,
  onWheel,
  onHeight,
  children,
}: {
  title: string
  isShown: boolean
  size: { readonly height: number; readonly round: number }
  onOpen: () => void
  onHide: () => void
  onWheel: (event: WheelEvent) => void
  onHeight: (height: number) => void
  children: ReactNode
}) {
  const taken = isShown ? height + around : 0
  useLayoutEffect(() => {
    onHeight(taken)
    return () => onHeight(0)
  }, [taken, onHeight])
  return (
    <section
      className="corner-view"
      data-shown={isShown || undefined}
      aria-label={`${title}, live`}
      onWheel={onWheel}
    >
      <div className="corner-view-bar">
        <span className="corner-view-title">{title}</span>
        <IconButton
          icon="maximize"
          label="Open beside the chat"
          size="sm"
          tooltipSide="above"
          onClick={onOpen}
        />
        <IconButton
          icon="close"
          label="Hide"
          size="sm"
          tooltipSide="above"
          onClick={onHide}
        />
      </div>
      <div className="corner-view-picture">
        <div inert>{children}</div>
        <button
          type="button"
          className="corner-view-open"
          style={{ borderRadius: round }}
          aria-label={`Open ${title} beside the chat`}
          onClick={onOpen}
        />
      </div>
    </section>
  )
}
