export type Unlisten = () => void

export function attachThenAsk({
  listeners,
  ask,
  ready,
  failed,
}: {
  listeners: ((live: () => boolean) => Promise<Unlisten>)[]
  ask: (live: () => boolean) => Promise<void>
  ready?: () => void
  failed?: (reason: unknown) => void
}): Unlisten {
  let cancelled = false
  const attached: Unlisten[] = []
  const live = () => !cancelled

  const release = () => {
    for (const unlisten of attached.splice(0)) unlisten()
  }

  void (async () => {
    try {
      await Promise.all(
        listeners.map(async (attach) => {
          const unlisten = await attach(live)
          if (cancelled) unlisten()
          else attached.push(unlisten)
        }),
      )
    } catch (reason) {
      failed?.(reason)
      cancelled = true
      release()
      return
    }
    if (cancelled) return

    ready?.()

    try {
      await ask(live)
    } catch (reason) {
      failed?.(reason)
    }
  })()

  return () => {
    cancelled = true
    release()
  }
}
