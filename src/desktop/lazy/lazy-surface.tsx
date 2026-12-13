import {
  Component,
  createContext,
  lazy,
  type ComponentType,
  type ErrorInfo,
  type ReactNode,
} from "react"
import { Button } from "@nessa-ui/react/button"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { CopyErrorDetails } from "../ui/copy-error-details"
import {
  idleSurface,
  surfaceLoadStep,
  type SurfaceLoad,
  type SurfaceLoadEvent,
} from "./surface-load"
import { registerSurface } from "./surface-registry"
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
  let state = idleSurface
  let loaded: ComponentType<P> | undefined
  let pending: Promise<ComponentType<P>> = Promise.reject(
    new Error(`${name} was never asked for`),
  )
  pending.catch(() => {})
  let waiting: ComponentType<P> = lazy(() =>
    pending.then((component) => ({ default: component })),
  )
  const apply = (event: SurfaceLoadEvent) => {
    const step = surfaceLoadStep(state, event)
    state = step.state
    return step.start
  }
  const request = () => {
    const attempt = apply({ type: "request" })
    if (attempt === undefined) return pending
    pending = importModule().then(
      (module) => {
        apply({ type: "resolved", attempt })
        loaded = module.default
        return module.default
      },
      (cause: unknown) => {
        apply({ type: "rejected", attempt })
        throw new SurfaceLoadFailure(name, cause, () => void request())
      },
    )
    pending.catch(() => {})
    const attemptPending = pending
    waiting = lazy(() => attemptPending.then((component) => ({ default: component })))
    return pending
  }
  function Surface(props: P) {
    if (state.kind === "idle") request()
    const Drawn = state.kind === "ready" && loaded ? loaded : waiting
    return <Drawn {...props} />
  }
  Surface.displayName = `LazySurface(${name})`
  const surface: LazySurface<P> = {
    Surface,
    preload: () =>
      request().then(
        () => {},
        () => {},
      ),
    load: () => state,
  }
  registerSurface(surface)
  return surface
}

export class SurfaceLoadFailure extends Error {
  constructor(
    readonly surface: string,
    cause: unknown,
    readonly retry: () => void,
  ) {
    super(`${surface} did not load`, { cause })
  }
}

export type SurfaceBoundaryProps = { readonly children: ReactNode } & (
  | { readonly place: "overlay"; readonly onClose: () => void }
  | { readonly place: "inline"; readonly onClose?: never }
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
    const loading = failure.error instanceof SurfaceLoadFailure ? failure.error : null
    const { onClose } = this.props
    return (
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
        <EmptyState
          title={
            loading
              ? "This part of Nessa didn't load"
              : "This part of Nessa stopped working"
          }
          description={
            loading
              ? "Check the connection to the gateway, then try again."
              : "The rest of the window still works."
          }
          action={
            <div className="desktop-surface-failure-actions">
              <CopyErrorDetails details={failure.details} />
              {onClose ? (
                <Button variant="ghost" size="sm" onClick={() => this.close()}>
                  Close
                </Button>
              ) : null}
              <Button
                variant="outline"
                size="sm"
                onClick={() => {
                  loading?.retry()
                  this.setState({ failure: null })
                }}
              >
                Try again
              </Button>
            </div>
          }
        />
      </div>
    )
  }
}
