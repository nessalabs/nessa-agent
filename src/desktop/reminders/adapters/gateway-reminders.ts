import { Refusal, type ClientFollows, type ClientGroups } from "@nessa/client/internal"
import type { ReminderFollower, RemindersPort } from "../application/reminders"

export interface RemindersClient {
  readonly window: Pick<ClientGroups["window"], "setReminder" | "deleteReminder"> &
    Pick<ClientFollows["window"], "followReminders">
}

export const followedGateways = (
  localId: string,
  known: readonly { readonly gatewayId: string; readonly isLocal: boolean }[],
): readonly string[] => [
  localId,
  ...known.filter(({ isLocal }) => !isLocal).map(({ gatewayId }) => gatewayId),
]

const longestWaitMs = 60_000

export function gatewayReminders(options: {
  readonly gateways: () => readonly string[]
  readonly onGateways: (listener: () => void) => () => void
  readonly clientOf: (gatewayId: string) => Promise<RemindersClient>
  readonly after: (ms: number, run: () => void) => () => void
  readonly retryMs: number
}): RemindersPort {
  const followed = new Map<string, () => void>()

  const followOne = (gatewayId: string, follower: ReminderFollower) => {
    const left = new AbortController()
    let stopWaiting: (() => void) | undefined
    let wait = options.retryMs
    const begin = async (): Promise<void> => {
      try {
        const client = await options.clientOf(gatewayId)
        const following = client.window.followReminders({ signal: left.signal })
        for await (const { changes } of following) {
          const last = changes.at(-1)
          if (!last || left.signal.aborted) continue
          wait = options.retryMs
          follower.told(gatewayId, {
            revision: last.revision,
            items: new Map(
              last.items.map((each) => [each.sessionId, each.untilMs ?? null]),
            ),
          })
        }
      } catch (cause) {
        if (left.signal.aborted) return
        if (cause instanceof Refusal) follower.told(gatewayId, null)
        else console.warn("The reminders could not be followed", cause)
      }
      if (left.signal.aborted) return
      stopWaiting = options.after(wait, () => void begin())
      wait = Math.min(wait * 2, longestWaitMs)
    }
    void begin()
    return () => {
      left.abort()
      stopWaiting?.()
    }
  }

  return {
    follow(follower) {
      const look = () => {
        const now = new Set(options.gateways())
        for (const [gatewayId, leave] of [...followed]) {
          if (now.has(gatewayId)) continue
          followed.delete(gatewayId)
          leave()
          follower.told(gatewayId, null)
        }
        for (const gatewayId of now)
          if (!followed.has(gatewayId))
            followed.set(gatewayId, followOne(gatewayId, follower))
      }
      options.onGateways(look)
      look()
    },
    async change({ requestId, gatewayId, rawId, change }) {
      try {
        const { window } = await options.clientOf(gatewayId)
        const { revision } =
          change.kind === "clear"
            ? await window.deleteReminder({ sessionId: rawId }, { requestId })
            : await window.setReminder(
                {
                  sessionId: rawId,
                  ...(change.until !== null && { untilMs: change.until }),
                },
                { requestId },
              )
        return { kind: "changed", revision }
      } catch (cause) {
        return cause instanceof Refusal && cause.applied === "no"
          ? { kind: "refused", code: cause.code }
          : { kind: "unknown" }
      }
    },
  }
}
