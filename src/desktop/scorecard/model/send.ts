import type { Refusal } from "./latest"
import type { SteerSend } from "./scorecard"

export interface Sending {
  readonly state: "closed" | "writing" | "sending"
  readonly requestId: string | null
  readonly refused: Refusal | null
  readonly unanswered: ReadonlyMap<string, string>
}

export type SendEvent =
  | { readonly kind: "opened" | "cancelled" }
  | { readonly kind: "sent"; readonly content: string; readonly newId: string }
  | { readonly kind: "started"; readonly requestId: string }
  | { readonly kind: "refused"; readonly requestId: string; readonly why: Refusal }

export const notSending: Sending = {
  state: "closed",
  requestId: null,
  refused: null,
  unanswered: new Map(),
}

export const reopened = (unanswered: Sending["unanswered"]): Sending => ({
  ...notSending,
  unanswered,
})

export const sentAs = ({ steerIds, prompt, agentId }: Omit<SteerSend, "requestId">) =>
  JSON.stringify([[...steerIds].sort(), prompt, agentId])

export const requestIdFor = ({ unanswered }: Sending, content: string, newId: string) =>
  unanswered.get(content) ?? newId

const without = ({ unanswered }: Sending, requestId: string) =>
  new Map([...unanswered].filter(([, id]) => id !== requestId))

export function stepSend(now: Sending, event: SendEvent): Sending {
  switch (event.kind) {
    case "opened":
      return now.state === "closed" ? { ...now, state: "writing" } : now
    case "cancelled":
      return now.state === "writing" ? { ...now, state: "closed", refused: null } : now
    case "sent": {
      if (now.state !== "writing") return now
      const requestId = requestIdFor(now, event.content, event.newId)
      return {
        state: "sending",
        requestId,
        refused: null,
        unanswered: new Map(now.unanswered).set(event.content, requestId),
      }
    }
    case "started":
      return now.state === "sending" && now.requestId === event.requestId
        ? { ...notSending, unanswered: without(now, event.requestId) }
        : now
    case "refused":
      return now.state === "sending" && now.requestId === event.requestId
        ? {
            state: "writing",
            requestId: null,
            refused: event.why,
            unanswered:
              event.why === "unanswered" ? now.unanswered : without(now, event.requestId),
          }
        : now
  }
}
