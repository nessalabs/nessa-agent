import { placeOfChat, type ChatPlace } from "../../model/chat-place"
import { parseQualifiedId } from "../../model/gateway-id"
import {
  chatRoute,
  placeTransition,
  settledPlace,
  type Place,
  type PlaceEffect,
  type PlaceEvent,
  type PlaceSwitch,
} from "../../model/project-place"
import type { WorkspaceState } from "../../application/workspace-state"
import { takeCloudStep } from "./cloud-steps"
import { loadWorkspace, type WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

const { chatMoveChanged } = workspaceActions

const chatOf = (sessionId: string) => parseQualifiedId(sessionId).rawId

export function chatMoveOf(
  state: Pick<WorkspaceState, "chatMoves">,
  sessionId: string,
): PlaceSwitch {
  const chat = chatOf(sessionId)
  return Object.hasOwn(state.chatMoves, chat) ? state.chatMoves[chat] : settledPlace
}

export function chatHeadsFor(
  state: Pick<WorkspaceState, "chatPlaces">,
  sessionId: string,
): Place {
  return headsFor(placeOfChat(state.chatPlaces, sessionId))
}

export function headsFor(place: ChatPlace | undefined): Place {
  return place?.work === "going" || place?.work === "there" ? "cloud" : "here"
}

function moveEvent(chat: string, event: PlaceEvent): WorkspaceCommand {
  return (dispatch, getState) => {
    const now = chatMoveOf(getState().workspace, chat)
    const { state, effect } = placeTransition(now, event, chatRoute)
    dispatch(chatMoveChanged({ sessionId: chat, move: state }))
    if (effect) void dispatch(runStep(chat, effect))
  }
}

export function moveChat({
  sessionId,
  to,
}: {
  sessionId: string
  to: Place
}): WorkspaceCommand {
  return (dispatch, getState) => {
    const state = getState().workspace
    const home = chatHeadsFor(state, sessionId)
    dispatch(
      moveEvent(chatOf(sessionId), { kind: "pick", target: to, home, working: [] }),
    )
  }
}

export function retryChatMove(sessionId: string): WorkspaceCommand {
  return (dispatch) => dispatch(moveEvent(chatOf(sessionId), { kind: "retry" }))
}

function runStep(chat: string, effect: PlaceEffect): WorkspaceCommand<Promise<void>> {
  return async (dispatch, getState, { cloudPlaces, chatPlaces }) => {
    const { v, step, target, cloud } = effect
    if (step !== "commit") {
      const wanted = () => {
        const now = chatMoveOf(getState().workspace, chat)
        return now.phase === "moving" && now.v === v
      }
      const answer = await takeCloudStep({
        effect: { ...effect, step },
        cloudPlaces,
        wanted,
      })
      if (answer) dispatch(moveEvent(chat, answer))
      return
    }
    let outcome: "ok" | "refused" | "lost" = "lost"
    let said: string | undefined
    try {
      if (chatPlaces) {
        const boxId =
          target === "cloud" && cloudPlaces && cloud
            ? (await cloudPlaces.box(cloud)).boxId
            : null
        if (target === "here" || boxId !== null) {
          said = (await chatPlaces.move(chat, boxId)) ?? undefined
          outcome = said === undefined ? "ok" : "refused"
        }
      }
    } catch (error) {
      console.error("Moving a chat failed", error)
    }
    await dispatch(loadWorkspace())
    const heads = chatHeadsFor(getState().workspace, chat)
    if (outcome === "lost" && heads === target) outcome = "ok"
    const home = outcome === "lost" ? undefined : heads
    dispatch(moveEvent(chat, { kind: "committed", v, outcome, home, said }))
  }
}
