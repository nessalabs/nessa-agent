import type { Following } from "../application/following.js"
import type {
  ConversationViewCursor,
  ConversationViewFollowed,
} from "../generated/product.js"

export function neverBack(
  views: Following<ConversationViewFollowed>,
  shown: ConversationViewCursor | undefined,
): Following<ConversationViewFollowed> {
  let whole = shown
  return {
    [Symbol.asyncIterator]() {
      return this
    },
    async next() {
      for (;;) {
        const step = await views.next()
        const newest = step.done ? undefined : step.value.changes.at(-1)
        if (!newest) return step
        if (!whole || !isBehind(newest.cursor, whole)) {
          if (!step.value.more) whole = newest.cursor
          return step
        }
        if (!step.value.more) return { value: { ...step.value, changes: [] } }
      }
    },
    return: () => views.return(),
    throw: (error) => views.throw(error),
  }
}

function isBehind(
  cursor: ConversationViewCursor,
  shown: ConversationViewCursor,
): boolean {
  return (
    cursor.incarnation === shown.incarnation &&
    BigInt(cursor.position) < BigInt(shown.position)
  )
}
