export interface ChatLook<Told> {
  readonly snapshot: () => boolean
  readonly subscribe: (listener: () => void) => () => void
  readonly look: () => Promise<Told>
}

export function chatLooks<Told>(
  find: (sessionId: string) => Promise<Told>,
  has: (told: Told) => boolean | undefined,
): (sessionId: string) => ChatLook<Told> {
  const chats = new Map<string, ChatLook<Told>>()

  const newChat = (sessionId: string): ChatLook<Told> => {
    const watching = new Set<() => void>()
    let known = false
    let going: Promise<Told> | undefined
    let next: Promise<Told> | undefined
    const finds = async () => {
      const told = await find(sessionId)
      going = undefined
      const now = has(told) ?? known
      if (now !== known) {
        known = now
        for (const listener of watching) listener()
      }
      return told
    }
    const look = (): Promise<Told> => {
      if (going === undefined) return (going = finds())
      next ??= going.then(() => {
        next = undefined
        return look()
      })
      return next
    }
    return {
      snapshot: () => known,
      look,
      subscribe: (listener) => {
        watching.add(listener)
        if (watching.size === 1) void look()
        return () => void watching.delete(listener)
      },
    }
  }

  return (sessionId) => {
    const one = chats.get(sessionId) ?? newChat(sessionId)
    chats.set(sessionId, one)
    return one
  }
}
