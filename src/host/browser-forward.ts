import { startBrowserForward, stopBrowserForward, onBrowserForwardClosed } from "./window"
type UnlistenFn = () => void

type Grant = { endpoint: string; ticket: string }
type Lease = {
  local: Promise<number>
  key: string
  holders: Set<() => void>
  unlisten?: UnlistenFn
}
const forwards = new Map<string, Lease>()

/** Share one native listener across tabs and dispose of late opens after the last release. */
export function acquireForward(
  target: string,
  port: number,
  authorize: () => Promise<Grant>,
) {
  let held = forwards.get(target)
  if (!held) {
    const key = crypto.randomUUID()
    const holders = new Set<() => void>()
    let stopListening: UnlistenFn | undefined
    const local = (async () => {
      const grant = await authorize()
      const unlisten = await onBrowserForwardClosed((closedKey) => {
        if (closedKey !== key) return
        if (forwards.get(target)?.key === key) forwards.delete(target)
        for (const notify of holders) notify()
        unlisten()
      })
      try {
        const local = await startBrowserForward(key, port, grant)
        stopListening = unlisten
        return local
      } catch (error) {
        unlisten()
        throw error
      }
    })()
    const lease: Lease = {
      key,
      local,
      holders,
      unlisten: () => stopListening?.(),
    }
    held = lease
    forwards.set(target, held)
  }
  const lease = held
  let notify!: () => void
  const closed = new Promise<void>((resolve) => {
    notify = resolve
  })
  lease.holders.add(notify)
  let released = false
  return {
    local: lease.local,
    closed,
    release() {
      if (released) return
      released = true
      lease.holders.delete(notify)
      notify()
      if (lease.holders.size !== 0) return
      if (forwards.get(target) === lease) forwards.delete(target)
      void lease.local
        .then(() => {
          lease.unlisten?.()
          return stopBrowserForward(lease.key)
        })
        .catch(() => {})
    },
  }
}
