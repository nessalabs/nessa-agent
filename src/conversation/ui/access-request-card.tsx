import { useEffect, useRef, useState, type ReactNode } from "react"
import { useChatApproval, useChatApprovals } from "./access-approvals"
import {
  atLeast,
  type AnswerOutcome,
  type ApprovalEvent,
  type AccessMode,
  type ApprovalEnding,
  type ApprovalSnapshot,
  type RaiseOutcome,
} from "../model/access-approval"
import { AccessRequest, type AccessRequestState } from "@nessa-ui/react/access-request"

interface AccessAsk {
  readonly askId: string
  readonly question: string
  readonly reason: string
  readonly choices: readonly { readonly label: string }[]
  readonly access: {
    readonly mode: "auto" | "full"
    readonly grants: readonly string[]
  }
}

export interface AccessRequestDrawing {
  readonly ask: AccessAsk
  readonly state: AccessRequestState
  readonly held: string | null
  readonly failure: string | null
  readonly onApprove: () => void
  readonly onDecline: () => void
}

export function AccessRequestCard({
  ask,
  state,
  held,
  failure,
  onApprove,
  onDecline,
}: AccessRequestDrawing) {
  const [approve, decline] = ask.choices
  return (
    <AccessRequest
      className="conversation-access-request"
      data-owner-ask={ask.askId}
      data-access-request={ask.access.mode}
      title={ask.question}
      reason={ask.reason}
      grants={ask.access.grants}
      state={state}
      {...(held ? { held } : {})}
      {...(failure ? { failure } : {})}
      {...(approve ? { approveLabel: approve.label } : {})}
      {...(decline ? { declineLabel: decline.label } : {})}
      onApprove={onApprove}
      onDecline={onDecline}
    />
  )
}

export function isAccessRequest<Ask extends { readonly access?: AccessAsk["access"] }>(
  ask: Ask,
): ask is Ask & { readonly access: AccessAsk["access"] } {
  return ask.access !== undefined
}

export function AccessRequestHost<Ask extends AccessAsk>({
  chat,
  ask,
  runsAt,
  underway,
  working,
  revision,
  raise,
  answer,
  approve = "Approve",
  draw = (drawing) => <AccessRequestCard {...drawing} />,
}: {
  chat: string
  ask: (Omit<Ask, "access"> & { readonly access?: Ask["access"] }) | undefined
  runsAt: AccessMode | undefined
  underway: AccessMode | undefined
  working: boolean
  revision: string | number | undefined
  raise: (mode: "auto" | "full") => Promise<RaiseOutcome>
  answer: (askId: string, text: string) => Promise<AnswerOutcome>
  approve?: string
  draw?: (drawing: AccessRequestDrawing) => ReactNode
}) {
  const approvals = useChatApprovals()
  const approval = useChatApproval<Ask>(chat)
  const dispatch = (event: ApprovalEvent<Ask>) => approvals.step(chat, event)
  const askId = ask?.askId
  const snapshot: ApprovalSnapshot = { askId, runsAt, underway, working, revision }
  const latest = useRef(snapshot)
  latest.current = snapshot
  useEffect(() => {
    approvals.step<Ask>(chat, {
      kind: "snapshot",
      snapshot: { askId, runsAt, underway, working, revision },
    })
  }, [approvals, chat, askId, runsAt, underway, working, revision])
  useEffect(() => {
    approvals.sendAnswer(chat, answer)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [approvals, chat, approval])

  const [decline, setDecline] = useState<{
    askId: string
    outcome: AnswerOutcome | "sending"
  } | null>(null)
  const declineFailed = decline?.outcome === "gone" || decline?.outcome === "failed"
  const shown =
    approval?.ask ?? (ask && isAccessRequest(ask) ? (ask as unknown as Ask) : undefined)
  if (!shown) return null
  const state: AccessRequestState =
    approval?.state === "approved"
      ? "approved"
      : (approval && approval.state !== "ended") ||
          (decline?.askId === shown.askId && !declineFailed)
        ? "approving"
        : "asking"
  const held =
    approval?.state === "raising"
      ? "Changing the access…"
      : approval?.state === "waiting"
        ? working
          ? atLeast(runsAt, approval.mode)
            ? "Access changed. Your answer goes when the agent stops."
            : "Access changes when the agent stops."
          : "Waiting for the access to change."
        : approval?.state === "due" || approval?.state === "answering"
          ? "Sending your answer…"
          : state === "asking" && working
            ? "You can approve once the agent stops."
            : null
  const failure =
    approval?.state === "ended"
      ? endingCopy[approval.ending](approve)
      : decline?.askId === shown.askId && declineFailed
        ? decline.outcome === "gone"
          ? questionGone
          : "Not now was not sent. Press it again, or write your answer."
        : null
  return draw({
    ask: shown,
    state,
    held,
    failure,
    onApprove: () => {
      const mode = shown.access.mode
      dispatch({ kind: "approve", ask: shown, mode })
      const raised = (outcome: RaiseOutcome) =>
        dispatch({ kind: "raised", outcome, snapshot: latest.current })
      if (atLeast(latest.current.runsAt, mode)) return raised("taken")
      raise(mode).then(raised, () => raised("refused"))
    },
    onDecline: () => {
      const label = shown.choices[1]?.label
      if (!label) return
      const askId = shown.askId
      const settled = (outcome: AnswerOutcome) =>
        setDecline((now) => (now?.askId === askId ? { askId, outcome } : now))
      setDecline({ askId, outcome: "sending" })
      answer(askId, label).then(settled, () => settled("failed"))
    },
  })
}

export const questionGone = "This question is no longer waiting."

const endingCopy: Record<ApprovalEnding, (approve: string) => string> = {
  changing: (approve) =>
    `Another change to this chat is on its way. Press ${approve} once it settles.`,
  refused: (approve) =>
    `Access didn’t change. Press ${approve} again, or write your answer.`,
  "changed-elsewhere": (approve) =>
    `Access didn’t change to this. Press ${approve} again, or write your answer.`,
  "not-sent": () =>
    "Access changed, but your answer was not sent. Write it to the agent.",
}
