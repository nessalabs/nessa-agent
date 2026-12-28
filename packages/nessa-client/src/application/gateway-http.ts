export type RequestTimer = (ms: number, elapsed: () => void) => () => void

function sessionAddress(sessionUrl: string): URL {
  const url = new URL(sessionUrl)
  if (url.protocol !== "ws:" && url.protocol !== "wss:")
    throw new TypeError("Session URL must use ws: or wss:")
  return url
}

export function gatewayHttpOrigin(sessionUrl: string): string {
  const { protocol, host } = sessionAddress(sessionUrl)
  return `${protocol === "wss:" ? "https:" : "http:"}//${host}`
}

export function liveFeedUrl(sessionUrl: string): string {
  const { protocol, host } = sessionAddress(sessionUrl)
  return `${protocol}//${host}/live`
}

export type RequestEndings = {
  aborted: () => Error
  timeout: () => Error
  unreachable: (cause: unknown) => Error
}

export function requestWithin<T>(
  send: (signal: AbortSignal) => Promise<T>,
  caller: AbortSignal | undefined,
  timer: RequestTimer,
  deadlineMs: number,
  endings: RequestEndings,
): Promise<T> {
  return new Promise((resolve, reject) => {
    const request = new AbortController()
    let settled = false
    let stopTimer = () => {}
    const finish = (settle: () => void) => {
      if (settled) return
      settled = true
      stopTimer()
      caller?.removeEventListener("abort", onCallerAbort)
      settle()
    }
    const stop = (error: Error) =>
      finish(() => {
        request.abort()
        reject(error)
      })
    const onCallerAbort = () => stop(endings.aborted())
    stopTimer = timer(deadlineMs, () => stop(endings.timeout()))
    if (settled) return stopTimer()
    if (caller?.aborted) return onCallerAbort()
    caller?.addEventListener("abort", onCallerAbort, { once: true })
    send(request.signal).then(
      (reply) => finish(() => resolve(reply)),
      (cause: unknown) => finish(() => reject(endings.unreachable(cause))),
    )
  })
}
