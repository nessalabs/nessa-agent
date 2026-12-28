import { Component, type HTMLAttributes, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { FailureState } from "@nessa-ui/react/failure-art"
import { CopyDetailsButton } from "../ui/copy-error-details"
import type { BrowserBar } from "./browser-view"

export function browserFailureMessage(cause: unknown): string {
  if (typeof cause === "string" && cause) return cause
  const fallback = "The browser could not complete this action."
  try {
    return cause instanceof Error && typeof cause.message === "string" && cause.message
      ? cause.message
      : fallback
  } catch {
    return fallback
  }
}

export function browserFailureHint(message: string): string {
  return /^net::ERR_/.test(message)
    ? "Check the address or your connection."
    : "Something went wrong in the browser."
}

function BrowserFailure({
  message,
  retry,
  bar,
  trailing,
  hidden,
  role,
  id,
  "aria-label": label,
  "aria-labelledby": labelledBy,
}: HTMLAttributes<HTMLElement> & {
  message: string
  retry: () => void
  bar?: BrowserBar
  trailing?: ReactNode
}) {
  return (
    <section
      className="workspace-browser"
      hidden={hidden}
      role={role}
      id={id}
      aria-label={label}
      aria-labelledby={labelledBy}
    >
      {trailing ? (
        <div className="workspace-browser-toolbar workspace-browser-failed-bar" {...bar}>
          {trailing}
        </div>
      ) : null}
      <div
        className="workspace-browser-failure"
        role="alert"
        data-failure-details={message}
      >
        <FailureState
          title="This page didn’t load"
          description={browserFailureHint(message)}
          action={
            <div className="browser-failure-actions">
              <CopyDetailsButton details={message} />
              <Button variant="tinted" size="sm" onClick={retry}>
                Try again
              </Button>
            </div>
          }
        />
      </div>
    </section>
  )
}

export class BrowserBoundary extends Component<
  Omit<HTMLAttributes<HTMLElement>, "children"> & {
    children: (fail: (cause: unknown) => void) => ReactNode
    bar?: BrowserBar
    trailing?: ReactNode
  },
  { message: string | null }
> {
  state = { message: null as string | null }

  static getDerivedStateFromError(error: unknown) {
    return { message: browserFailureMessage(error) }
  }

  private fail = (error: unknown) =>
    this.setState(BrowserBoundary.getDerivedStateFromError(error))

  render() {
    const { children, ...region } = this.props
    return this.state.message === null ? (
      children(this.fail)
    ) : (
      <BrowserFailure
        {...region}
        message={this.state.message}
        retry={() => this.setState({ message: null })}
      />
    )
  }
}
