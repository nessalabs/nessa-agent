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
  readonly subscribe: (changed: () => void) => () => void
}

export function lazyCode<M>(name: string, importModule: () => Promise<M>): LazyCode<M> {
  let state: SurfaceLoad = idleSurface
  const watching = new Set<() => void>()
  let loaded: M | undefined
  let pending: Promise<M> = Promise.reject(new Error(`${name} was never asked for`))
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
        loaded = module
        apply({ type: "resolved" })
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
    name,
    request,
    loaded: () => loaded,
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
  registerSurface(code)
  return code
}
