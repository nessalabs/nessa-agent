import { Component, type ErrorInfo, type KeyboardEvent, type ReactNode } from "react"
import { X } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import type { SelectionPlace } from "./selection-place"
import "./quote-pill.css"

const HALF_WIDTH = 152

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
        data-below={place.below || undefined}
        className="nessa-quote-pill flex items-center gap-1 rounded-full bg-popover p-1 ps-4 font-sans nessa-text-4 whitespace-nowrap text-popover-foreground"
        style={{
          left: `clamp(${HALF_WIDTH}px, ${place.left}px, calc(100% - ${HALF_WIDTH}px))`,
          top: place.top,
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
