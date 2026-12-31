import { Component, type ErrorInfo, type KeyboardEvent, type ReactNode } from "react"
import { X } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import type { SelectionPlace } from "./selection-place"

const HALF_WIDTH = 132

interface Props {
  place: SelectionPlace
  onFailed: () => void
  onDismiss: () => void
  children: ReactNode
}

export class QuotePillBoundary extends Component<Props, { failed: boolean }> {
  override state = { failed: false }

  static getDerivedStateFromError() {
    return { failed: true }
  }

  override componentDidCatch(error: unknown, info: ErrorInfo) {
    console.error("[nessa] commenting on selected words stopped", error, info)
    this.props.onFailed()
  }

  private readonly dismissOnEscape = (event: KeyboardEvent) => {
    if (event.key !== "Escape") return
    event.preventDefault()
    this.props.onDismiss()
  }

  override render() {
    if (!this.state.failed) return this.props.children
    const { place, onDismiss } = this.props
    return (
      <div
        role="alert"
        data-quote-selection=""
        data-quote-failed=""
        className="absolute z-[4] flex items-center gap-1 rounded-full bg-popover py-1 ps-3.5 pe-1 font-sans nessa-text-1 whitespace-nowrap text-popover-foreground shadow-md ring-1 ring-border/50 ring-inset"
        style={{
          left: `clamp(${HALF_WIDTH}px, ${place.left}px, calc(100% - ${HALF_WIDTH}px))`,
          top: place.top,
          transform: place.below
            ? "translate(-50%, 8px)"
            : "translate(-50%, calc(-100% - 8px))",
        }}
        onKeyDown={this.dismissOnEscape}
      >
        Couldn’t open the reply
        <Button
          variant="ghost"
          size="sm"
          onClick={() => this.setState({ failed: false })}
        >
          Try again
        </Button>
        <Button variant="plain" size="icon-sm" aria-label="Close" onClick={onDismiss}>
          <X className="size-3.5" />
        </Button>
      </div>
    )
  }
}
