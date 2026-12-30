import { permissionTargets } from "@nessa/client/internal"
import { useMemo, useReducer } from "react"
import type { Conversation } from "../model"
import { allowedTogether, askChoices } from "../model/permission-choices"
import type { PermissionAsk, PermissionChoice } from "../model/permission-ask"
import {
  answerable,
  askKey,
  coveredByAll,
  deskAfter,
  deskListing,
  emptyDesk,
  turnedDownByWords,
  type AskDesk,
  type AskEvent,
} from "../model/panel-asks"
import {
  controlConversation,
  refollowConversation,
  type PermissionAnswer,
} from "../adapters/store/slice"
import { useSettling } from "./use-settling"
import { useConversationDispatch } from "../adapters/store/hooks"

export interface PermissionAsks {
  readonly desk: AskDesk
  readonly front?: PermissionAsk
  readonly asks: readonly PermissionAsk[]
  readonly covered: readonly PermissionAsk[]
  readonly total: number
  readonly loading: boolean
  readonly failed: boolean
  readonly pending: boolean
  readonly ready: boolean
  readonly answer: (choice: PermissionChoice | undefined) => void
  readonly allowCovered: () => void
  readonly turnDown: () => readonly PermissionAnswer[]
  readonly toggleDetails: () => void
  readonly toggleChoices: () => void
  readonly tryAgain: () => void
}

type Remote = NonNullable<Conversation["remote"]>

export type AskingConversation = Pick<
  Conversation,
  "id" | "serverConversationId" | "controlPending"
> & {
  readonly remote?:
    | (Pick<Remote, "permissions" | "reviewsWaiting"> & {
        readonly capabilities: Pick<Remote["capabilities"], "permissions">
      })
    | undefined
}

type Step = AskEvent | { readonly kind: "listed"; readonly listed: readonly string[] }

const step = (desk: AskDesk, event: Step): AskDesk =>
  event.kind === "listed" ? deskListing(desk, event.listed) : deskAfter(desk, event)

export function usePermissionAsks(
  conversation: AskingConversation,
  { gatewayAvailable, drawn }: { gatewayAvailable: boolean; drawn: boolean },
): PermissionAsks {
  const dispatch = useConversationDispatch()
  const remote = conversation.remote
  const serverId = conversation.serverConversationId
  const asks = useMemo(
    () => (serverId ? (remote?.permissions ?? []) : []),
    [serverId, remote?.permissions],
  )
  const listed = useMemo(() => asks.map(askKey), [asks])
  const [held, send] = useReducer(step, emptyDesk)
  const desk = deskListing(held, listed)
  if (desk !== held) send({ kind: "listed", listed })

  const key = desk.front
  useSettling(
    drawn ? key : undefined,
    (seen) => send({ kind: "settled", key: seen }),
    () => send({ kind: "hidden" }),
  )

  const answers = (
    keys: readonly string[],
    choose: (ask: PermissionAsk) => PermissionChoice | undefined,
  ): readonly PermissionAnswer[] => {
    if (!serverId) return []
    const targets = permissionTargets({
      sessionId: serverId,
      permissions: asks.map((ask) => ({ ...ask })),
    })
    return asks.flatMap((ask, index) => {
      const target = targets[index]
      if (!target || !keys.includes(askKey(ask))) return []
      const choice = choose(ask)
      return [choice ? { target, optionId: choice.id } : { target }]
    })
  }
  const settle = (given: readonly PermissionAnswer[]) => {
    if (given.length === 0) return
    void dispatch(
      controlConversation({
        id: conversation.id,
        control: { kind: "answer", answers: given },
      }),
    )
  }
  const pending = conversation.controlPending === true
  const ready =
    answerable(desk) !== undefined &&
    gatewayAvailable &&
    !pending &&
    remote?.capabilities.permissions === true
  const coveredKeys = coveredByAll(desk, listed)
  const waiting = serverId ? (remote?.reviewsWaiting ?? []) : []

  return {
    desk,
    asks,
    front: asks.find((ask) => askKey(ask) === desk.front),
    covered: asks.filter(
      (ask) => desk.covers?.includes(askKey(ask)) && allowedTogether(ask),
    ),
    total: asks.length + waiting.length,
    loading: asks.length === 0 && waiting.length > 0,
    failed: waiting.some((review) => review.failed),
    pending,
    ready,
    answer: (choice) => {
      const front = answerable(desk)
      if (ready && front !== undefined) settle(answers([front], () => choice))
    },
    allowCovered: () => {
      if (!ready) return
      const allowed = asks
        .filter((ask) => coveredKeys.includes(askKey(ask)) && allowedTogether(ask))
        .map(askKey)
      settle(answers(allowed, (ask) => askChoices(ask).allow))
    },
    turnDown: () =>
      answers(turnedDownByWords(desk, listed), (ask) => askChoices(ask).deny),
    toggleDetails: () => send({ kind: "details" }),
    toggleChoices: () => send({ kind: "choices", listed }),
    tryAgain: () => void dispatch(refollowConversation(conversation.id)),
  }
}
