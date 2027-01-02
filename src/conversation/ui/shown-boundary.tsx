import { Component, type ReactNode } from "react"

interface Props {
  of: unknown
  failed?: (retry: () => void) => ReactNode
  what?: "message" | "chat" | "question" | "card"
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

  override componentDidCatch(error: unknown) {
    const said = String(error)
    if (said === this.said) return
    this.said = said
    console.error(`[nessa] a ${this.what} could not be shown`, error)
  }

  private get what() {
    return this.props.what ?? "message"
  }

  private readonly retry = () => this.setState({ failed: false })

  override render() {
    if (!this.state.failed) return this.props.children
    if (this.props.failed) return this.props.failed(this.retry)
    return (
      <p
        role="status"
        data-not-shown={this.what}
        className="m-0 min-w-0 font-sans nessa-text-1 text-muted-foreground"
      >
        Couldn’t show this {this.what}.{" "}
        <button type="button" className="underline" onClick={this.retry}>
          Try again
        </button>
      </p>
    )
  }
}
