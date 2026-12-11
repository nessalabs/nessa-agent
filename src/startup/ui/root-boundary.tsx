import { Component, type ErrorInfo, type ReactNode } from "react"
import { quitNessa, restartNessa } from "../../host"
import { startupCode } from "../../host/startup-refusals"
import { StartupMounted } from "./mounted-signal"
import { describeRenderError } from "./render-error"
import { StartupScreen } from "./startup-screen"

interface Failed {
  readonly details: string | null
}

export class RootBoundary extends Component<{ children: ReactNode }, Failed> {
  override state: Failed = { details: null }

  static getDerivedStateFromError(error: unknown): Failed {
    return { details: error instanceof Error ? error.message : String(error) }
  }

  override componentDidCatch(error: unknown, info: ErrorInfo) {
    const details = describeRenderError(error, info)
    console.error(`[nessa] The window stopped: ${details}`, error)
    this.setState({ details })
  }

  override render() {
    if (this.state.details === null) return this.props.children
    return (
      <>
        <StartupMounted />
        <StartupScreen
          code={startupCode("runtime")}
          details={this.state.details}
          onRestart={() => void restartNessa()}
          onQuit={() => void quitNessa()}
        />
      </>
    )
  }
}
