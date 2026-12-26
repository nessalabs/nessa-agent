import {
  channelOf,
  draftOf,
  entry,
  sessionOf,
  type WorkspaceState,
} from "../../application/workspace-state"
import { knownToSource } from "../../model/revision"
import { parseQualifiedId } from "../../model/gateway-id"
import { channelOnGateway } from "../../model/project-join"
import { agentChoice } from "../../../../onboarding/model/onboarding"
import {
  profileToBind,
  shownProfile,
  type ChatProfile,
} from "../../model/team-chat-profile"
import type { ModelSelection } from "../../model/model-choice"
import type { ModelRef } from "../../model/workspace-index"
import type { AccessMode } from "../../model/access"
import type { WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

const { chatProfilesAsked, chatProfilesAnswered, profilePicked, profileBindingAnswered } =
  workspaceActions

export { profileBindingAnswered }

export function pickProfile({
  sessionId,
  profileId,
}: {
  sessionId: string
  profileId: string
}): WorkspaceCommand {
  return (dispatch, _getState, { newId }) => {
    dispatch(profilePicked({ sessionId, pick: { profileId, requestId: newId() } }))
  }
}

function channelIdOf(state: WorkspaceState, sessionId: string): string | undefined {
  return (draftOf(state, sessionId) ?? sessionOf(state, sessionId))?.channelId
}

export function startsIn(
  state: WorkspaceState,
  project: string,
  sessionId: string,
): string {
  const channel = channelOf(state, project)
  if (!channel) return project
  return channelOnGateway(channel, parseQualifiedId(sessionId).gatewayId) ?? project
}

export function teamProject(state: WorkspaceState, channelId: string): boolean {
  return channelOf(state, channelId)?.owner?.kind === "group"
}

export function teamChat(state: WorkspaceState, sessionId: string): boolean {
  const channelId = channelIdOf(state, sessionId)
  return channelId !== undefined && teamProject(state, channelId)
}

export function profileForNextTurn(
  state: WorkspaceState,
  sessionId: string,
): ChatProfile | undefined {
  const read = entry(state.chatProfiles, sessionId)
  return shownProfile(
    read?.kind === "read" ? read.value : undefined,
    entry(state.profilePicks, sessionId)?.profileId,
  )
}

export function profileToBindNow(
  state: WorkspaceState,
  sessionId: string,
): { profileId: string; requestId?: string } | undefined {
  if (!teamChat(state, sessionId)) return undefined
  const read = entry(state.chatProfiles, sessionId)
  const picked = entry(state.profilePicks, sessionId)
  const profileId = profileToBind(
    read?.kind === "read" ? read.value : undefined,
    picked?.profileId,
  )
  return profileId === undefined ? undefined : { profileId, requestId: picked?.requestId }
}

export function profileTurnNow(
  state: WorkspaceState,
  sessionId: string,
):
  | {
      readonly selection: ModelSelection
      readonly model: ModelRef
      readonly access: AccessMode
    }
  | undefined {
  if (!teamChat(state, sessionId)) return undefined
  const profile = profileForNextTurn(state, sessionId)
  if (!profile) return undefined
  const provider = agentChoice(profile.agent)?.description.catalogProvider
  return provider === undefined
    ? undefined
    : {
        selection: { agent: profile.agent, modelId: profile.model },
        model: { provider, modelId: profile.model },
        access: profile.access,
      }
}

interface ProfileReadFlight {
  readonly read: Promise<boolean>
  readonly byConversation: boolean
}

const readsInFlight = new WeakMap<object, Map<string, ProfileReadFlight>>()

function inFlight(workspace: object): Map<string, ProfileReadFlight> {
  const known = readsInFlight.get(workspace)
  if (known) return known
  const made = new Map<string, ProfileReadFlight>()
  readsInFlight.set(workspace, made)
  return made
}

export function chatProfilesSettled(sessionId: string): WorkspaceCommand<Promise<void>> {
  return async (dispatch, getState, { workspace }) => {
    for (let wait = 0; wait < 8; wait++) {
      const state = getState().workspace
      if (!teamChat(state, sessionId)) return
      const token = entry(state.chatProfileReads, sessionId)
      if (token === undefined && entry(state.chatProfiles, sessionId) !== undefined)
        return
      await (inFlight(workspace).get(`${sessionId}\u{1f}${token ?? ""}`)?.read ??
        dispatch(readChatProfiles(sessionId)))
    }
  }
}

export function readChatProfiles(
  sessionId: string,
  byConversation = false,
): WorkspaceCommand<Promise<boolean>> {
  return (dispatch, getState, { workspace, newId }) => {
    const state = getState().workspace
    if (!workspace.profiles || !teamChat(state, sessionId)) return Promise.resolve(false)
    const session = sessionOf(state, sessionId)
    const channelId =
      byConversation ||
      entry(state.chatProfiles, sessionId)?.bindingAcknowledged ||
      (session && knownToSource(session))
        ? undefined
        : startsIn(state, channelIdOf(state, sessionId) ?? "", sessionId)
    const reads = inFlight(workspace)
    const pendingToken = entry(state.chatProfileReads, sessionId)
    const pending = reads.get(`${sessionId}\u{1f}${pendingToken ?? ""}`)
    if (channelId !== undefined && pending?.byConversation) return pending.read
    const token = newId()
    const key = `${sessionId}\u{1f}${token}`
    const read = dispatch(askChatProfiles(sessionId, token, channelId)).finally(() =>
      reads.delete(key),
    )
    reads.set(key, { read, byConversation: channelId === undefined })
    return read
  }
}

function askChatProfiles(
  sessionId: string,
  token: string,
  channelId: string | undefined,
): WorkspaceCommand<Promise<boolean>> {
  return async (dispatch, getState, { workspace }) => {
    if (!workspace.profiles) return false
    dispatch(chatProfilesAsked({ sessionId, token }))
    try {
      const value = await workspace.profiles(sessionId, channelId)
      const previous = entry(getState().workspace.chatProfiles, sessionId)
      dispatch(
        chatProfilesAnswered({
          sessionId,
          token,
          read: { kind: "read", value },
          ...(channelId === undefined ? {} : { byChannel: true }),
        }),
      )
      return entry(getState().workspace.chatProfiles, sessionId) !== previous
    } catch {
      dispatch(chatProfilesAnswered({ sessionId, token, read: { kind: "failed" } }))
      return false
    }
  }
}
