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
import {
  idleSurface,
  surfaceLoadStep,
  type SurfaceLoad,
  type SurfaceLoadEvent,
} from "./surface-load"
import { reloadWindow } from "../../host/window"
import { registerSurface } from "./surface-registry"
import "./lazy-surface.css"

export type SurfaceModule<P> = Promise<{ readonly default: ComponentType<P> }>

export interface LazySurface<P> {
  readonly name: string
  readonly Surface: ComponentType<P>
  readonly preload: () => Promise<void>
  readonly load: () => SurfaceLoad
  readonly subscribe: (changed: () => void) => () => void
}

export function lazySurface<P extends object>(
  name: string,
  importModule: () => SurfaceModule<P>,
): LazySurface<P> {
  let state = idleSurface
  const watching = new Set<() => void>()
  let loaded: ComponentType<P> | undefined
  let pending: Promise<ComponentType<P>> = Promise.reject(
    new Error(`${name} was never asked for`),
  )
  pending.catch(() => {})
  const apply = (event: SurfaceLoadEvent) => {
    const step = surfaceLoadStep(state, event)
    if (step.state === state) return step.start
    state = step.state
    for (const changed of [...watching]) changed()
    return step.start
  }
  const request = () => {
    if (!apply({ type: "request" })) return pending
    pending = importModule().then(
      (module) => {
        loaded = module.default
        apply({ type: "resolved" })
        return module.default
      },
      (cause: unknown) => {
        apply({ type: "rejected" })
        throw new SurfaceLoadFailure(name, cause)
      },
    )
    pending.catch(() => {})
    return pending
  }
  const Waiting: ComponentType<P> = lazy(() =>
    request().then((component) => ({ default: component })),
  )
  function Surface(props: P) {
    const Drawn = state.kind === "ready" && loaded ? loaded : Waiting
    return <Drawn {...props} />
  }
  Surface.displayName = `LazySurface(${name})`
  const surface: LazySurface<P> = {
    name,
    Surface,
    preload: () =>
      request().then(
        () => {},
        () => {},
      ),
    load: () => state,
    subscribe: (changed) => {
      watching.add(changed)
      return () => watching.delete(changed)
    },
  }
  registerSurface(surface)
  return surface
}

export class SurfaceLoadFailure extends Error {
  constructor(
    readonly surface: string,
    cause: unknown,
  ) {
    super(`${surface} did not load`, { cause })
  }
}

export const WindowReload = createContext<() => void>(reloadWindow)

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
    const loading = failure.error instanceof SurfaceLoadFailure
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
  }
}
