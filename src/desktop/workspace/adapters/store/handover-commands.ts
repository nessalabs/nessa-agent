import type { Handovers } from "../../application/ports"
import {
  handoverOf,
  openedOrShut,
  type Handover,
  type HandoverWish,
} from "../../model/handover"
import { loadWorkspace, type WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

const { handoverAnswered, handoverAsksHeard, handoverSaid, handoversHeard } =
  workspaceActions

export const notGoneThrough = "That didn’t go through. Try again."
export const notAnswered = "No answer came. Look again in a moment before you retry."

async function answerOf(
  asked: (handovers: Handovers) => Promise<string | null>,
  handovers: Handovers | undefined,
  isDone: (now: readonly Handover[]) => boolean = () => false,
): Promise<string | null> {
  if (!handovers) return notGoneThrough
  try {
    return await asked(handovers)
  } catch (error) {
    console.error("A step of handing a chat over failed", error)
    const now = await handovers.read().catch(() => null)
    return now && isDone(now) ? null : notAnswered
  }
}

export function followHandovers(): WorkspaceCommand<() => void> {
  return (dispatch, getState, { handovers }) => {
    if (!handovers) return () => {}
    const stopChats = handovers.subscribe((heard) => {
      const before = getState().workspace.handover.chats
      dispatch(handoversHeard({ handovers: heard }))
      if (openedOrShut(before, heard)) void dispatch(loadWorkspace())
    })
    const stopAsks = handovers.asks.follow((asks) =>
      dispatch(handoverAsksHeard({ asks })),
    )
    void handovers.read().catch((error: unknown) => {
      console.warn("Reading what is handed over failed", error)
    })
    return () => {
      stopChats()
      stopAsks()
    }
  }
}

export function lookForAsks(): WorkspaceCommand<Promise<void>> {
  return async (_dispatch, _getState, { handovers }) => handovers?.asks.look()
}

export function handOff({
  sessionId,
  username,
}: {
  sessionId: string
  username: string
}): WorkspaceCommand<Promise<string | null>> {
  return async (_dispatch, _getState, { handovers }) =>
    answerOf(
      (held) => held.start(sessionId, username),
      handovers,
      (now) => now.some((each) => each.sessionId === sessionId),
    )
}

export function endHandover({
  sessionId,
  wish,
}: {
  sessionId: string
  wish: HandoverWish
}): WorkspaceCommand<Promise<void>> {
  return async (dispatch, getState, { handovers }) => {
    const before = handoverOf(getState().workspace.handover.chats, sessionId)?.stage
    dispatch(handoverSaid({ sessionId, said: null }))
    const said = await answerOf(
      (held) => held.end(sessionId, wish),
      handovers,
      (now) => now.find((each) => each.sessionId === sessionId)?.stage !== before,
    )
    if (said !== null) dispatch(handoverSaid({ sessionId, said }))
  }
}

export function askOrEnd({
  sessionId,
  wish,
}: {
  sessionId: string
  wish: HandoverWish
}): WorkspaceCommand {
  return (dispatch) => {
    if (wish === "take_back")
      dispatch(workspaceActions.handoverAsked({ sessionId, asks: "take-back" }))
    else void dispatch(endHandover({ sessionId, wish }))
  }
}

export function acceptHandover({
  invitationId,
  projectId,
}: {
  invitationId: string
  projectId: string | null
}): WorkspaceCommand<Promise<string | null>> {
  return async (dispatch, getState, { handovers }) => {
    const { chats, asks } = getState().workspace.handover
    const from = asks.items.find((ask) => ask.invitationId === invitationId)?.username
    let taken: string | null = null
    const said = await dispatch(
      answering(invitationId, async () =>
        answerOf(
          async (held) => {
            const { sessionId, stays } = await held.accept(invitationId, projectId)
            taken = sessionId
            return sessionId === null ? stays : null
          },
          handovers,
          (now) => {
            const came = now.find(
              ({ sessionId, side, username }) =>
                side === "received" &&
                username === from &&
                handoverOf(chats, sessionId) === undefined,
            )
            taken = came?.sessionId ?? null
            return came !== undefined
          },
        ),
      ),
    )
    if (said !== null) return null
    void dispatch(loadWorkspace())
    return taken
  }
}

export function declineHandover(invitationId: string): WorkspaceCommand<Promise<void>> {
  return async (dispatch, _getState, { handovers }) => {
    await dispatch(
      answering(invitationId, () =>
        answerOf((held) => held.decline(invitationId), handovers),
      ),
    )
  }
}

function answering(
  invitationId: string,
  answered: () => Promise<string | null>,
): WorkspaceCommand<Promise<string | null>> {
  return async (dispatch) => {
    dispatch(handoverAnswered({ invitationId, answer: { isWaiting: true, said: null } }))
    const said = await answered()
    const answer = said === null ? null : { isWaiting: false, said }
    dispatch(handoverAnswered({ invitationId, answer }))
    return said
  }
}
