import {
  Component,
  createContext,
  lazy,
  type ComponentType,
  type ErrorInfo,
  type ReactNode,
} from "react"
import { Button } from "@nessa-ui/react/button"
import { FailureState } from "@nessa-ui/react/failure-art"
import { CopyErrorDetails } from "../ui/copy-error-details"
import { createPortal } from "react-dom"
import type { SurfaceLoad } from "./surface-load"
import { reloadWindow } from "../../host/window"
import { lazyCode, SurfaceLoadFailure } from "./lazy-code"
import "./lazy-surface.css"

export type SurfaceModule<P> = Promise<{ readonly default: ComponentType<P> }>

export interface LazySurface<P> {
  readonly Surface: ComponentType<P>
  readonly preload: () => Promise<void>
  readonly load: () => SurfaceLoad
}

export function lazySurface<P extends object>(
  name: string,
  importModule: () => SurfaceModule<P>,
): LazySurface<P> {
  const code = lazyCode(name, importModule)
  const Waiting: ComponentType<P> = lazy(code.request)
  function Surface(props: P) {
    const Drawn = code.loaded()?.default ?? Waiting
    return <Drawn {...props} />
  }
  Surface.displayName = `LazySurface(${name})`
  return { Surface, preload: code.preload, load: code.load }
}

export { SurfaceLoadFailure }

export const WindowReload = createContext<() => void>(reloadWindow)

export type SurfaceBoundaryProps = { readonly children: ReactNode } & (
  | {
      readonly place: "overlay"
      readonly onClose: () => void
      readonly container?: HTMLElement | null
    }
  | { readonly place: "inline"; readonly onClose?: never; readonly container?: never }
  | {
      readonly place: "decoration"
      readonly fallback: ReactNode
      readonly onClose?: never
      readonly container?: never
    }
)

export interface WindowFailure {
  readonly message: string
  readonly details: string
}

export type RecordWindowFailure = (failure: WindowFailure) => Promise<void>

export const WindowFailureLog = createContext<RecordWindowFailure>(() =>
  Promise.resolve(),
)

type Failure = { readonly error: unknown; readonly details: string }

const MOST_CAUSES = 5

function said(value: unknown): string {
  try {
    return value instanceof Error ? `${value.name}: ${value.message}` : String(value)
  } catch {
    return "(a value that cannot be written as text)"
  }
}

function written(value: unknown): string[] {
  const first = said(value)
  const stack =
    value instanceof Error && typeof value.stack === "string" ? value.stack : ""
  if (!stack) return [first]
  return stack.startsWith(first) ? [stack] : [first, stack]
}

export function windowFailure(
  error: unknown,
  componentStack?: string | null,
): WindowFailure {
  let message: string
  try {
    message = String(error instanceof Error ? error.message : error)
  } catch {
    message = said(error)
  }
  const lines = written(error)
  if (componentStack) lines.push(`Drawn in:${componentStack}`)
  const seen = new Set<unknown>([error])
  let cause = error instanceof Error ? error.cause : undefined
  for (let depth = 0; cause !== undefined && depth < MOST_CAUSES; depth++) {
    if (seen.has(cause)) break
    seen.add(cause)
    lines.push(`Caused by: ${written(cause).join("\n")}`)
    cause = cause instanceof Error ? cause.cause : undefined
  }
  return { message, details: lines.join("\n") }
}

export class SurfaceBoundary extends Component<
  SurfaceBoundaryProps,
  { failure: Failure | null }
> {
  static contextType = WindowFailureLog
  declare context: RecordWindowFailure
  state = { failure: null as Failure | null }

  static getDerivedStateFromError(error: unknown) {
    return { failure: { error, details: windowFailure(error).details } }
  }

  componentDidCatch(error: unknown, info: ErrorInfo) {
    const failure = windowFailure(error, info.componentStack)
    console.error(`[nessa] ${failure.message}`, error)
    this.setState((state) =>
      state.failure?.error === error
        ? { failure: { error, details: failure.details } }
        : state,
    )
    void this.context(failure).catch((cause: unknown) =>
      console.error("[nessa] the host did not keep the window failure", cause),
    )
  }

  componentDidMount() {
    this.listenForEscape()
  }

  componentDidUpdate() {
    this.listenForEscape()
  }

  componentWillUnmount() {
    window.removeEventListener("keydown", this.closeOnEscape)
  }

  private listenForEscape() {
    if (this.state.failure && this.props.onClose)
      window.addEventListener("keydown", this.closeOnEscape)
    else window.removeEventListener("keydown", this.closeOnEscape)
  }

  private readonly closeOnEscape = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || !this.props.onClose) return
    event.preventDefault()
    this.close()
  }

  private close() {
    window.removeEventListener("keydown", this.closeOnEscape)
    this.setState({ failure: null })
    this.props.onClose?.()
  }

  render() {
    const { failure } = this.state
    if (!failure) return this.props.children
    if (this.props.place === "decoration") return this.props.fallback
    const loading = failure.error instanceof SurfaceLoadFailure
    const { onClose, container } = this.props
    const drawn = (
      <div
        className={
          this.props.place === "overlay"
            ? "desktop-surface-failure desktop-surface-failure-overlay"
            : "desktop-surface-failure"
        }
        data-surface-place={this.props.place}
        data-surface-load={loading ? "failed" : "crashed"}
        role="alert"
      >
        <FailureState
          title={loading ? "Couldn’t load this part" : "This part stopped working"}
          description={loading ? "Check the gateway connection." : undefined}
          copy={<CopyErrorDetails details={failure.details} />}
          action={
            <div className="desktop-surface-failure-actions">
              {onClose ? (
                <Button variant="ghost" size="sm" onClick={() => this.close()}>
                  Close
                </Button>
              ) : null}
              <WindowReload.Consumer>
                {(reload) => (
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() =>
                      loading ? reload() : this.setState({ failure: null })
                    }
                  >
                    Try again
                  </Button>
                )}
              </WindowReload.Consumer>
            </div>
          }
        />
      </div>
    )
    return container ? createPortal(drawn, container) : drawn
  }
}
