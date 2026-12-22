import {
  idleSurface,
  surfaceLoadStep,
  type SurfaceLoad,
  type SurfaceLoadEvent,
} from "./surface-load"
import { registerSurface, type Preloadable } from "./surface-registry"

export class SurfaceLoadFailure extends Error {
  constructor(
    readonly surface: string,
    cause: unknown,
  ) {
    super(`${surface} did not load`, { cause })
  }
}

export interface LazyCode<M> extends Preloadable {
  readonly request: () => Promise<M>
  readonly loaded: () => M | undefined
}

export function lazyCode<M>(name: string, importModule: () => Promise<M>): LazyCode<M> {
  let state: SurfaceLoad = idleSurface
  let loaded: M | undefined
  let pending: Promise<M> = Promise.reject(new Error(`${name} was never asked for`))
  pending.catch(() => {})
  const apply = (event: SurfaceLoadEvent) => {
    const step = surfaceLoadStep(state, event)
    state = step.state
    return step.start
  }
  const request = () => {
    if (!apply({ type: "request" })) return pending
    pending = importModule().then(
      (module) => {
        apply({ type: "resolved" })
        loaded = module
        return module
      },
      (cause: unknown) => {
        apply({ type: "rejected" })
        throw new SurfaceLoadFailure(name, cause)
      },
    )
    pending.catch(() => {})
    return pending
  }
  const code: LazyCode<M> = {
    request,
    loaded: () => loaded,
    preload: () =>
      request().then(
        () => {},
        () => {},
      ),
    load: () => state,
  }
  registerSurface(code)
  return code
}
