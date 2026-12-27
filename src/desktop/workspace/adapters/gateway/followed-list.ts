type OfChat = { readonly sessionId: string }

export interface FollowedList<Item extends OfChat> {
  current(): readonly Item[]
  read(): Promise<readonly Item[]>
  subscribe(listener: (items: readonly Item[]) => void): () => void
  answered(item: Item | null): Promise<void>
}

export interface Listed<Item> {
  readonly items: readonly Item[]
  readonly complete: boolean
}

export function followedList<Item extends OfChat>({
  ask,
  pause,
  after,
  onAttention,
  keepsUnnamed,
}: {
  readonly ask: () => Promise<Listed<Item>>
  readonly pause: (held: readonly Item[]) => number
  readonly after: (ms: number, run: () => void) => () => void
  readonly onAttention: (run: () => void) => () => void
  readonly keepsUnnamed: boolean
}): FollowedList<Item> {
  const listeners = new Set<(items: readonly Item[]) => void>()
  let held: readonly Item[] = []
  let reading: Promise<readonly Item[]> | undefined
  let again = false
  let answers = 0
  let stop = () => {}
  let unattend = () => {}
  const look = () => void read().catch(() => {})

  const next = () => {
    stop()
    if (listeners.size > 0) stop = after(pause(held), look)
  }
  const hear = (items: readonly Item[]) => {
    if (JSON.stringify(items) === JSON.stringify(held)) return
    held = items
    for (const listener of [...listeners]) listener(held)
  }
  const listed = async () => {
    do {
      again = false
      const since = answers
      const { items, complete } = await ask()
      if (since !== answers) {
        again = true
        continue
      }
      const named = new Set(items.map((item) => item.sessionId))
      const unnamed = held.filter((item) => !named.has(item.sessionId))
      hear(complete || !keepsUnnamed ? items : [...items, ...unnamed])
    } while (again)
    return held
  }
  const read = () => {
    if (reading) {
      again = true
      return reading
    }
    reading = listed().finally(() => {
      reading = undefined
      next()
    })
    return reading
  }

  return {
    current: () => held,
    read,
    subscribe(listener) {
      listeners.add(listener)
      if (listeners.size === 1) {
        unattend = onAttention(look)
        next()
      }
      return () => {
        listeners.delete(listener)
        if (listeners.size > 0) return
        stop()
        unattend()
      }
    },
    async answered(item) {
      answers += 1
      if (item)
        hear([...held.filter(({ sessionId }) => sessionId !== item.sessionId), item])
      await read().catch(() => held)
    },
  }
}
