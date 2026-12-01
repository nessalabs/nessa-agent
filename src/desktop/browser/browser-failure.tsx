import { Component, type HTMLAttributes, type ReactNode } from "react"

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

function BrowserFailure({
  message,
  retry,
  hidden,
  role,
  id,
  "aria-label": label,
  "aria-labelledby": labelledBy,
}: HTMLAttributes<HTMLElement> & { message: string; retry: () => void }) {
  return (
    <section
      className="workspace-browser"
      hidden={hidden}
      role={role}
      id={id}
      aria-label={label}
      aria-labelledby={labelledBy}
    >
      <div className="workspace-browser-failure" role="alert">
        <h3>Browser failed</h3>
        <p>{message}</p>
        <button type="button" onClick={retry}>
          Try again
        </button>
      </div>
    </section>
  )
}

export class BrowserBoundary extends Component<
  Omit<HTMLAttributes<HTMLElement>, "children"> & {
    children: (fail: (cause: unknown) => void) => ReactNode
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
