import type { ChangesSource } from "../../../workspace/application/ports"
import type { ChatCode, ChatPull, PullAnswer } from "../../model/chat-facts"
import type { ChatFactsSource } from "../chat-facts-reads"

const github = "nessalabs/nessa-agent"

function repository(branch: string, files: number, additions: number, deletions: number) {
  return {
    kind: "repository",
    name: "nessa-agent",
    github,
    branch,
    files,
    additions,
    deletions,
    whole: true,
  } as const satisfies ChatCode
}

function pull(number: number, more: Partial<ChatPull>): PullAnswer {
  return {
    kind: "found",
    pull: {
      number,
      url: `https://github.com/${github}/pull/${number}`,
      state: "open",
      review: "approved",
      checks: "pass",
      runs: [{ name: "Unit tests", status: "pass" }],
      checksComplete: true,
      mergeable: "ready",
      ...more,
    },
  }
}

const checks = (done: number, total: number): ChatPull["runs"] =>
  Array.from({ length: total }, (_, at) => ({
    name: `Check ${at + 1}`,
    status: at < done ? "pass" : "pending",
  }))

const none: PullAnswer = { kind: "none" }

const chats: Readonly<Record<string, readonly [ChatCode, PullAnswer]>> = {
  "reconnect-storm": [
    repository("claude/reconnect-storm", 6, 212, 38),
    pull(214, { checks: "pending", runs: checks(9, 14), mergeable: "blocked" }),
  ],
  "trace-ids": [
    repository("claude/trace-ids", 11, 340, 96),
    pull(209, {
      checks: "fail",
      runs: [
        { name: "Safari tests", status: "fail" },
        { name: "Unit tests", status: "pass" },
      ],
      mergeable: "blocked",
    }),
  ],
  backpressure: [repository("claude/backpressure", 4, 88, 12), pull(203, {})],
  "rate-limit": [
    repository("claude/rate-limit-for-every-gateway-and-its-clients", 2, 31, 4),
    pull(216, { state: "draft", mergeable: "blocked" }),
  ],
  "gpt6-catalog": [
    repository("claude/gpt6-catalog", 0, 0, 0),
    pull(198, { state: "merged", mergeable: "blocked", checksComplete: false }),
  ],
  "session-docs": [repository("main", 0, 0, 0), none],
  "quiet-chips": [repository("claude/quiet-chips", 3, 42, 40), { kind: "signedOut" }],
}

export function sampleChatFacts(
  changes: Pick<ChangesSource, "glance">,
  after: (ms: number, run: () => void) => () => void,
): ChatFactsSource {
  const wait = () => new Promise<void>((done) => after(120, done))
  const of = (chat: string) => (Object.hasOwn(chats, chat) ? chats[chat] : undefined)
  return {
    placed: (chat) => ({
      gateway: "sample",
      async code() {
        await wait()
        const held = of(chat)?.[0]
        if (held) return held
        const seen = await changes.glance({ gatewayId: "sample", rawId: chat })
        return seen.state === "ready"
          ? {
              kind: "repository",
              ...seen.repository,
              ...seen.totals,
              whole: !seen.truncated,
            }
          : { kind: "none" }
      },
      async pull() {
        await wait()
        return of(chat)?.[1] ?? none
      },
    }),
  }
}
