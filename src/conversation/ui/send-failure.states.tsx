import { matrix, type Feature } from "@nessalabs/lightbox"
import { ClipboardProvider, SendFailure } from "./send-failure"

export default {
  title: "Conversation/Send failure",
  about:
    "The card above the composer when a message did not go: why, Copy, Send again and Discard.",
} satisfies Feature

const failures = {
  "Could not confirm": {
    summary: "Nessa couldn’t confirm this just now.",
    code: "unavailable",
  },
  "Agent not signed in": {
    summary: "Claude isn’t signed in where this chat runs.",
    code: "agent_sign_in_required",
  },
  "Comment-only share": {
    summary: "You can comment on this chat but not send to it. Ask Mira for use access.",
    code: "share_comment_only",
  },
  "Answer unconfirmed": {
    heading: "Answer unconfirmed",
    summary: "Check the chat before answering again.",
    code: "unavailable",
  },
} as const

export const Failures = matrix(
  {
    failure: Object.keys(failures) as (keyof typeof failures)[],
    retry: ["offered", "not offered", "sending"] as const,
  },
  ({ failure, retry }) => {
    const shown: { heading?: string; summary: string; code: string } = failures[failure]
    return (
      <ClipboardProvider write={() => Promise.resolve()}>
        <div style={{ padding: 16 }}>
          <SendFailure
            heading={shown.heading}
            summary={shown.summary}
            details={shown.summary}
            code={shown.code}
            pending={retry === "sending"}
            onRetry={retry === "not offered" ? undefined : () => {}}
            onDiscard={() => {}}
          />
        </div>
      </ClipboardProvider>
    )
  },
  { tags: ["error"], widths: [320] },
)
