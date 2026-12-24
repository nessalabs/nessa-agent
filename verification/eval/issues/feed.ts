import type {
  FollowState,
  IssueCard,
  IssuesFollowed,
  IssuesFollowed,
  WindowClient,
} from "@nessa/client/internal"
import { waitFor } from "../src/index.ts"
import { CLOSED } from "./invariants/cards.ts"

type Counts = NonNullable<IssuesFollowed["counts"]>

export interface Feed {
  readonly held: ReadonlyMap<string, IssueCard>
  readonly told: readonly IssueCard[]
  readonly starts: number
  readonly states: readonly FollowState[]
  readonly counts: Counts | undefined
  readonly following: Promise<void>
  until(holds: () => boolean, what: string): Promise<void>
  stop(): Promise<void>
}

export function follow(
  client: WindowClient,
  what: IssuesFollowed,
  abort: AbortSignal,
): Feed {
  const held = new Map<string, IssueCard>()
  const told: IssueCard[] = []
  const states: FollowState[] = []
  const leaving = new AbortController()
  const signal = AbortSignal.any([abort, leaving.signal])
  let starts = 0
  let counts: Counts | undefined
  const following = (async () => {
    const onState = (state: FollowState) => void states.push(state)
    for await (const { start, changes } of client.issues.follow(what, {
      signal,
      onState,
    })) {
      if (start) {
        starts += 1
        held.clear()
      }
      for (const change of changes) {
        if (change.counts !== undefined) counts = change.counts
        if (change.issue === undefined) continue
        told.push(change.issue)
        held.set(change.issue.issueId, change.issue)
      }
    }
  })()
  following.catch(() => {})
  return {
    held,
    told,
    states,
    following,
    get starts() {
      return starts
    },
    get counts() {
      return counts
    },
    async until(holds, waitingFor) {
      await Promise.race([
        following.then(() => {
          throw new Error(`the follow ended before ${waitingFor}`)
        }),
        waitFor(async () => holds(), Boolean, abort, waitingFor),
      ])
    },
    async stop() {
      leaving.abort()
      await following
    },
  }
}

export function open(cards: Iterable<IssueCard>) {
  return [...cards]
    .filter((card) => !CLOSED.has(card.status))
    .map(({ number, title, status, changeSeq }) => ({ number, title, status, changeSeq }))
    .sort((a, b) => a.number - b.number)
}
