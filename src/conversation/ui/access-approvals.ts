import { useSyncExternalStore } from "react"
import {
  stepApproval,
  type AccessApproval,
  type ApprovalEvent,
} from "../model/access-approval"

const records = new Map<string, AccessApproval<{ readonly askId: string }>>()
const answering = new Set<string>()
const listeners = new Set<() => void>()

function subscribe(listener: () => void): () => void {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

export function stepChatApproval<Ask extends { readonly askId: string }>(
  chat: string,
  event: ApprovalEvent<Ask>,
): void {
  const now = records.get(chat) as AccessApproval<Ask> | undefined
  const next = stepApproval<Ask>(now, event)
  if (next === now) return
  if (next) records.set(chat, next)
  else records.delete(chat)
  listeners.forEach((listener) => listener())
}

export function useChatApproval<Ask extends { readonly askId: string }>(
  chat: string,
): AccessApproval<Ask> | undefined {
  return useSyncExternalStore(
    subscribe,
    () => records.get(chat) as AccessApproval<Ask> | undefined,
  )
}

export function sendChatAnswer(chat: string, answer: (text: string) => Promise<boolean>) {
  const record = records.get(chat)
  if (record?.state !== "due" || answering.has(chat)) return
  answering.add(chat)
  stepChatApproval(chat, { kind: "answering" })
  const label = (record.ask as { choices?: readonly { label: string }[] }).choices?.[0]
    ?.label
  const done = (sent: boolean) => {
    answering.delete(chat)
    stepChatApproval(chat, { kind: "answered", sent })
  }
  if (!label) return done(false)
  answer(label).then(done, () => done(false))
}

export function forgetChatApprovals(): void {
  records.clear()
  answering.clear()
  listeners.forEach((listener) => listener())
}
