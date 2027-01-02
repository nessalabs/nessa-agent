import { Component, type ErrorInfo, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"

interface Props {
  of: unknown
  failed?: (retry: () => void) => ReactNode
  what?: string
  className?: string
  onAgain?: () => void
  children: ReactNode
}

interface State {
  readonly of: unknown
  readonly failed: boolean
}

export class ShownBoundary extends Component<Props, State> {
  override state: State = { of: this.props.of, failed: false }
  private said: string | undefined

  static getDerivedStateFromError() {
    return { failed: true }
  }

  static getDerivedStateFromProps({ of }: Props, state: State): State | null {
    return of === state.of ? null : { of, failed: false }
  }

  override componentDidCatch(error: unknown, info: ErrorInfo) {
    const said = String(error)
    if (said === this.said) return
    this.said = said
    console.error(`[nessa] a ${this.what} in the chat is not shown`, error, info)
  }

  private get what() {
    return this.props.what ?? "message"
  }

  private readonly retry = () => {
    this.props.onAgain?.()
    this.setState({ failed: false })
  }

  override render() {
    if (!this.state.failed) return this.props.children
    if (this.props.failed) return this.props.failed(this.retry)
    return (
      <div
        role="alert"
        data-not-shown={this.what}
        className={`nessa-text-2 flex items-center gap-2 text-muted-foreground ${this.props.className ?? ""}`}
      >
        Couldn’t show this {this.what}
        <Button variant="tinted" size="24" onClick={this.retry}>
          <span className="nessa-text-2">Try again</span>
        </Button>
      </div>
    )
  }
}
