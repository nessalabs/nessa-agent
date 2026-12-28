type AsyncFunction = (...args: never[]) => Promise<unknown>

type NonAsyncKeys<T> = {
  [K in keyof T]-?: Exclude<T[K], undefined> extends AsyncFunction ? never : K
}[keyof T]

export type RequiredGatewayOverrides<T> = {
  [K in NonAsyncKeys<T>]: T[K]
}

type GatewayOverrides<T> = RequiredGatewayOverrides<T> & Partial<T>

export function cachedLoad<T>(load: () => Promise<T>): () => Promise<T> {
  let loading: Promise<T> | undefined
  return () =>
    (loading ??= load().catch((cause: unknown) => {
      loading = undefined
      throw cause
    }))
}

export function lazySubscription<Args extends readonly unknown[]>(
  attach: (...args: Args) => Promise<() => void>,
): (...args: Args) => () => void {
  return (...args: Args) => {
    let disposed = false
    let stop: (() => void) | undefined
    void attach(...args).then(
      (unsubscribe) => {
        if (disposed) unsubscribe()
        else stop = unsubscribe
      },
      () => {},
    )
    return () => {
      disposed = true
      const current = stop
      stop = undefined
      current?.()
    }
  }
}

export function lazyAsyncGateway<T extends object>(
  load: () => Promise<T>,
  ...rest: NonAsyncKeys<T> extends never
    ? [overrides?: NoInfer<Partial<T>>]
    : [overrides: NoInfer<GatewayOverrides<T>>]
): T {
  const ready = cachedLoad(load)
  const overrides = rest[0]
  return new Proxy({} as T, {
    get(_target, key) {
      if (key === "then" || typeof key === "symbol") return undefined
      if (overrides && Object.hasOwn(overrides, key))
        return (overrides as Record<string, unknown>)[key]
      return (...args: unknown[]) =>
        ready().then((gateway) => {
          if (!Object.hasOwn(gateway, key))
            throw new Error(`Missing lazy gateway method ${key}`)
          const member = (gateway as Record<string, unknown>)[key]
          if (typeof member !== "function")
            throw new Error(`Lazy gateway member ${key} is not callable`)
          return (member as (...callArgs: unknown[]) => unknown).apply(gateway, args)
        })
    },
  })
}
