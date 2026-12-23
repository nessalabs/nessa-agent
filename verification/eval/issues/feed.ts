import type {
  IssueChangesFrame,
  IssueCountsFrame,
  IssueFeedSubscription,
  NessaClient,
  SubscriptionEnd,
} from "@nessa/client/internal"

export type Followed = {
  readonly subscription: IssueFeedSubscription
  readonly frames: readonly IssueChangesFrame[]
  readonly counts: readonly IssueCountsFrame[]
  ended(): SubscriptionEnd | undefined
  until(holds: () => boolean, abort: AbortSignal, what: string): Promise<void>
}

export async function follow(
  client: NessaClient,
  projectId: string | null,
): Promise<Followed> {
  const frames: IssueChangesFrame[] = []
  const counts: IssueCountsFrame[] = []
  let end: SubscriptionEnd | undefined
  const waiters = new Set<() => void>()
  const changed = () => {
    for (const waiter of [...waiters]) waiter()
  }
  const subscription = await client.subscriptions.issues(projectId, {
    changes(frame) {
      frames.push(frame)
      changed()
    },
    counts(frame) {
      counts.push(frame)
      changed()
    },
    ended(reason) {
      end = reason
      changed()
    },
  })
  return {
    subscription,
    frames,
    counts,
    ended: () => end,
    until(holds, abort, what) {
      return new Promise<void>((resolve, reject) => {
        const check = () => {
          if (holds()) finish(resolve)
          else if (end !== undefined)
            finish(() => reject(new Error(`the feed ended before ${what}`)))
          else if (abort.aborted)
            finish(() => reject(new Error(`stopped waiting for ${what}`)))
        }
        const finish = (settle: () => void) => {
          waiters.delete(check)
          abort.removeEventListener("abort", check)
          settle()
        }
        waiters.add(check)
        abort.addEventListener("abort", check)
        check()
      })
    },
  }
}
