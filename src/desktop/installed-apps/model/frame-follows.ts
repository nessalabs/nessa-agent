export const stopMethod = "follows.stop"

const longestName = 16
const nameShape = /^[A-Za-z0-9_-]+$/

export interface FollowLimits {
  readonly unheard: number
  readonly kept: number
  readonly keptBytes: number
}

export const followLimits: FollowLimits = {
  unheard: 64,
  kept: 1_024,
  keptBytes: 8 * 1024 * 1024,
}

export interface FrameFollow {
  readonly name: string
  readonly asked: string | number
}

export interface FollowTold {
  readonly name: string
  readonly ended: boolean
  readonly payload: object
}

interface KeptTold {
  readonly told: FollowTold
  readonly bytes: number
}

export interface FrameFollows {
  readonly open: readonly FrameFollow[]
  readonly unheard: number
  readonly kept: readonly KeptTold[]
}

export type FollowStep = readonly [
  follows: FrameFollows,
  posts: readonly FollowTold[],
  overrun: readonly string[],
]

export const noFollows: FrameFollows = { open: [], unheard: 0, kept: [] }

const utf8 = new TextEncoder()

export function followNameOf(params: unknown): string | undefined {
  if (typeof params !== "object" || params === null) return undefined
  const { followId } = params as { readonly followId?: unknown }
  return typeof followId === "string" &&
    followId.length <= longestName &&
    nameShape.test(followId)
    ? followId
    : undefined
}

export const isOpen = (follows: FrameFollows, name: string): boolean =>
  follows.open.some((follow) => follow.name === name)

export function without(follows: FrameFollows, name: string): FrameFollows {
  const open = follows.open.filter((follow) => follow.name !== name)
  const kept = follows.kept.filter(({ told }) => told.name !== name)
  return open.length === follows.open.length && kept.length === follows.kept.length
    ? follows
    : { ...follows, open, kept }
}

const endedAgain = (name: string): FollowTold => ({
  name,
  ended: true,
  payload: { again: true },
})

export const standing = ({ open, kept }: FrameFollows): number =>
  open.length + kept.filter(({ told }) => told.ended).length

export function told(
  follows: FrameFollows,
  each: FollowTold,
  limits: FollowLimits,
): FollowStep {
  if (!isOpen(follows, each.name)) return [follows, [], []]
  const open = each.ended
    ? follows.open.filter((follow) => follow.name !== each.name)
    : follows.open
  if (follows.unheard < limits.unheard) {
    return [{ ...follows, open, unheard: follows.unheard + 1 }, [each], []]
  }
  const bytes = each.ended ? 0 : utf8.encode(JSON.stringify(each.payload)).length
  const kept = [...follows.kept, { told: each, bytes }]
  const changes = kept.filter(({ told }) => !told.ended)
  const heldBytes = changes.reduce((total, one) => total + one.bytes, 0)
  if (each.ended || (changes.length <= limits.kept && heldBytes <= limits.keptBytes)) {
    return [{ ...follows, open, kept }, [], []]
  }
  const less = without(follows, each.name)
  return [
    { ...less, kept: [...less.kept, { told: endedAgain(each.name), bytes: 0 }] },
    [],
    [each.name],
  ]
}

export function endsAll(
  follows: FrameFollows,
  names: readonly string[],
  limits: FollowLimits,
): readonly [FrameFollows, readonly FollowTold[]] {
  let now = follows
  const posts: FollowTold[] = []
  for (const name of names) {
    const [next, posted] = told(now, endedAgain(name), limits)
    now = next
    posts.push(...posted)
  }
  return [now, posts]
}

export function heardOne(
  follows: FrameFollows,
): readonly [FrameFollows, readonly FollowTold[]] {
  if (follows.unheard === 0) return [follows, []]
  const [first, ...kept] = follows.kept
  return first
    ? [{ ...follows, kept }, [first.told]]
    : [{ ...follows, unheard: follows.unheard - 1 }, []]
}
