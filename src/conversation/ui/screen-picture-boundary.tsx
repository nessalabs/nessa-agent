import { Component, type ErrorInfo, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"

interface Props {
  words: ReactNode
  onAgain: () => void
  children: ReactNode
}

export class ScreenPictureBoundary extends Component<Props, { failed: boolean }> {
  override state = { failed: false }

  static getDerivedStateFromError() {
    return { failed: true }
  }

  override componentDidCatch(error: unknown, info: ErrorInfo) {
    console.error("[nessa] a screen block in the chat is not shown", error, info)
  }

  private readonly again = () => {
    this.props.onAgain()
    this.setState({ failed: false })
  }

  override render() {
    if (!this.state.failed) return this.props.children
    return (
      <div className="my-2 flex max-w-68 flex-col gap-2">
        <div
          role="alert"
          className="nessa-text-2 flex items-center gap-2 text-muted-foreground"
        >
          Couldn’t show this part
          <Button variant="tinted" size="24" onClick={this.again}>
            <span className="nessa-text-2">Try again</span>
          </Button>
        </div>
        {this.props.words}
      </div>
    )
  }
}
