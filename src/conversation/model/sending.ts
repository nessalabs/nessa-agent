export type Text = {
  readonly sessionId: string
  readonly viewId: string
  readonly version: string
  readonly text: string
}

export const cardOf = ({ viewId, version }: Pick<Text, "viewId" | "version">) =>
  `${viewId}:${version}`

export type NotSentWhy = "changed" | "elsewhere" | "waiting" | "refused" | "failed"

export type SendingEnded =
  | { readonly kind: "sent"; readonly text: string }
  | { readonly kind: "unknown" }
  | { readonly kind: "notSent"; readonly why: NotSentWhy }

export type SendingNow = { readonly kind: "sending" } | SendingEnded

const said: Record<NotSentWhy, string> = {
  changed: "Not sent. The message changed.",
  elsewhere: "Not sent. Texts only go out from your Mac.",
  waiting: "Not sent yet. Allow Nessa to use Messages, then Send.",
  refused: "Not sent. Allow Automation in System Settings.",
  failed: "Not sent. Messages couldn’t send it. Try again.",
}

export function sendingSaid(now: SendingNow | undefined): string | undefined {
  if (now?.kind === "notSent") return said[now.why]
  if (now?.kind === "sent") return "Sent. It won’t go out again."
  if (now?.kind === "unknown") return "It may have gone out. Check Messages."
}
