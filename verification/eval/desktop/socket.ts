function abortError(abort: AbortSignal): Error {
  return abort.reason instanceof Error
    ? abort.reason
    : new Error(String(abort.reason ?? "aborted"))
}

export type SocketEvent = {
  readonly event: string
  readonly payload: unknown
}

export async function openSocket(options: {
  readonly url: string
  readonly credential: string
  readonly clientId: string
  readonly surfaceKind: "web" | "desktop"
  readonly abort: AbortSignal
}) {
  if (options.abort.aborted) {
    throw abortError(options.abort)
  }
  const socket = new WebSocket(options.url)
  const events: SocketEvent[] = []
  const pending = new Map<
    string,
    {
      readonly resolve: (value: Record<string, unknown>) => void
      readonly reject: (reason: Error) => void
    }
  >()
  let closedReason: Error | undefined
  let resolveOpen: (() => void) | undefined
  let rejectOpen: ((reason: Error) => void) | undefined
  const opened = new Promise<void>((resolve, reject) => {
    resolveOpen = resolve
    rejectOpen = reject
  })
  let resolveChallenge: ((nonce: string) => void) | undefined
  let rejectChallenge: ((reason: Error) => void) | undefined
  const challenge = new Promise<string>((resolve, reject) => {
    resolveChallenge = resolve
    rejectChallenge = reject
  })
  const fail = (reason: Error) => {
    if (closedReason) return
    closedReason = reason
    options.abort.removeEventListener("abort", onAbort)
    rejectOpen?.(reason)
    rejectOpen = undefined
    resolveOpen = undefined
    rejectChallenge?.(reason)
    rejectChallenge = undefined
    resolveChallenge = undefined
    for (const waiter of pending.values()) {
      waiter.reject(reason)
    }
    pending.clear()
    if (
      socket.readyState === WebSocket.CONNECTING ||
      socket.readyState === WebSocket.OPEN
    ) {
      socket.close()
    }
  }
  const onAbort = () => fail(abortError(options.abort))
  options.abort.addEventListener("abort", onAbort, { once: true })

  socket.addEventListener(
    "open",
    () => {
      resolveOpen?.()
      resolveOpen = undefined
      rejectOpen = undefined
    },
    { once: true },
  )
  socket.addEventListener("error", () => {
    fail(new Error(`${options.clientId}: socket error`))
  })
  socket.addEventListener("close", (event) => {
    fail(
      new Error(
        `${options.clientId}: socket closed (${event.code}${event.reason ? `: ${event.reason}` : ""})`,
      ),
    )
  })
  socket.addEventListener("message", (event) => {
    const frame = JSON.parse(String(event.data)) as Record<string, unknown>
    if (frame.type === "event" && frame.event === "connection.challenged") {
      const payload = frame.payload as { readonly nonce?: string } | undefined
      if (payload?.nonce) {
        resolveChallenge?.(payload.nonce)
        resolveChallenge = undefined
        rejectChallenge = undefined
      }
      return
    }
    if (frame.type === "event") {
      events.push({ event: String(frame.event), payload: frame.payload })
      return
    }
    if (frame.type === "res" && typeof frame.id === "string") {
      const waiter = pending.get(frame.id)
      if (!waiter) return
      pending.delete(frame.id)
      if (frame.ok === true) {
        waiter.resolve((frame.payload as Record<string, unknown>) ?? {})
      } else {
        const error = frame.error as { readonly code?: string } | undefined
        waiter.reject(
          new Error(
            `${options.clientId}: gateway refused ${frame.id}: ${error?.code ?? "unknown"}`,
          ),
        )
      }
    }
  })

  await opened
  let nextId = 1
  const request = (method: string, params: Record<string, unknown>) => {
    if (closedReason) return Promise.reject(closedReason)
    if (options.abort.aborted) return Promise.reject(abortError(options.abort))
    const id = `r-${nextId++}`
    return new Promise<Record<string, unknown>>((resolve, reject) => {
      pending.set(id, { resolve, reject })
      socket.send(JSON.stringify({ type: "req", id, method, params }))
    })
  }
  const nonce = await challenge
  const ready = await request("connection.authenticate", {
    minVersion: 1,
    maxVersion: 1,
    nonce,
    credential: options.credential,
    client: { id: options.clientId },
    surface: { kind: options.surfaceKind, instance: `eval-${options.clientId}` },
  })
  return {
    principalId: String(ready.principalId ?? ""),
    events: events as readonly SocketEvent[],
    request,
    close: () => fail(new Error(`${options.clientId}: closed by caller`)),
  }
}
