import type { Handovers } from "../../application/ports"
import {
  isHandedTo,
  isWishDone,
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

function unanswered(error: unknown): string {
  console.error("A step of handing a chat over got no answer", error)
  return notAnswered
}

async function answerOf(
  asked: (handovers: Handovers) => Promise<string | null>,
  handovers: Handovers | undefined,
  isDone: (now: readonly Handover[]) => boolean,
): Promise<string | null> {
  if (!handovers) return notGoneThrough
  try {
    return await asked(handovers)
  } catch (error) {
    const now = await handovers.read().catch(() => null)
    return now && isDone(now) ? null : unanswered(error)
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
      (now) =>
        isHandedTo(
          username,
          now.find((each) => each.sessionId === sessionId),
        ),
    )
}

export function endHandover({
  sessionId,
  wish,
}: {
  sessionId: string
  wish: HandoverWish
}): WorkspaceCommand<Promise<void>> {
  return async (dispatch, _getState, { handovers }) => {
    dispatch(handoverSaid({ sessionId, said: null }))
    const said = await answerOf(
      (held) => held.end(sessionId, wish),
      handovers,
      (now) =>
        isWishDone(
          wish,
          now.find((each) => each.sessionId === sessionId),
        ),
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
  return async (dispatch, _getState, { handovers }) => {
    let taken: string | null = null
    const take = async () => {
      if (!handovers) return notGoneThrough
      const { sessionId, stays } = await handovers.accept(invitationId, projectId)
      taken = sessionId
      return sessionId === null ? stays : null
    }
    const said = await dispatch(
      answering(invitationId, () =>
        take()
          .catch((error: unknown) => {
            console.warn("Accepting a chat got no answer, asking again", error)
            return take()
          })
          .catch(unanswered),
      ),
    )
    if (said !== null) return null
    void dispatch(loadWorkspace())
    return taken
  }
}

export function declineHandover(invitationId: string): WorkspaceCommand<Promise<void>> {
  return async (dispatch, getState, { handovers }) => {
    const isAnswered = async () => {
      await handovers?.asks.look()
      const { isSignedIn, items, trouble } = getState().workspace.handover.asks
      const isListed = items.some((ask) => ask.invitationId === invitationId)
      return isSignedIn && trouble === null && !isListed
    }
    await dispatch(
      answering(invitationId, async () => {
        if (!handovers) return notGoneThrough
        try {
          return await handovers.decline(invitationId)
        } catch (error) {
          return (await isAnswered()) ? null : unanswered(error)
        }
      }),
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
