import {
  createContext,
  createElement,
  useContext,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import {
  stepApproval,
  type AccessApproval,
  type AnswerOutcome,
  type ApprovalEvent,
} from "../model/access-approval"

export interface ChatApprovals {
  subscribe(listener: () => void): () => void
  read<Ask extends { readonly askId: string }>(
    chat: string,
  ): AccessApproval<Ask> | undefined
  step<Ask extends { readonly askId: string }>(
    chat: string,
    event: ApprovalEvent<Ask>,
  ): void
  sendAnswer(
    chat: string,
    answer: (askId: string, text: string) => Promise<AnswerOutcome>,
  ): void
}

export function createChatApprovals(): ChatApprovals {
  const records = new Map<string, AccessApproval<{ readonly askId: string }>>()
  const answering = new Set<string>()
  const listeners = new Set<() => void>()

  function subscribe(listener: () => void): () => void {
    listeners.add(listener)
    return () => {
      listeners.delete(listener)
    }
  }

  function step<Ask extends { readonly askId: string }>(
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

  function read<Ask extends { readonly askId: string }>(
    chat: string,
  ): AccessApproval<Ask> | undefined {
    return records.get(chat) as AccessApproval<Ask> | undefined
  }

  function sendAnswer(
    chat: string,
    answer: (askId: string, text: string) => Promise<AnswerOutcome>,
  ) {
    const record = records.get(chat)
    if (record?.state !== "due" || answering.has(chat)) return
    answering.add(chat)
    step(chat, { kind: "answering" })
    const label = (record.ask as { choices?: readonly { label: string }[] }).choices?.[0]
      ?.label
    const done = (sent: boolean) => {
      answering.delete(chat)
      step(chat, { kind: "answered", sent })
    }
    if (!label) return done(false)
    answer(record.ask.askId, label).then(
      (outcome) => done(outcome === "sent"),
      () => done(false),
    )
  }

  return { subscribe, read, step, sendAnswer }
}

const AccessApprovalsContext = createContext<ChatApprovals>(createChatApprovals())

export function AccessApprovalsProvider({
  approvals,
  children,
}: {
  approvals?: ChatApprovals
  children: ReactNode
}) {
  const [owned] = useState(() => approvals ?? createChatApprovals())
  return createElement(
    AccessApprovalsContext.Provider,
    { value: approvals ?? owned },
    children,
  )
}

export function useChatApprovals(): ChatApprovals {
  return useContext(AccessApprovalsContext)
}

export function useChatApproval<Ask extends { readonly askId: string }>(
  chat: string,
): AccessApproval<Ask> | undefined {
  const approvals = useChatApprovals()
  return useSyncExternalStore(approvals.subscribe, () => approvals.read<Ask>(chat))
}
