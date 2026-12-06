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
import { agentForProvider, composerModels } from "../../../model/composer-options"
import {
  profileToBind,
  shownProfile,
  type ChatProfile,
} from "../../model/team-chat-profile"
import type { ModelRef } from "../../model/workspace-index"
import type { AccessMode } from "../../model/access"
import type { WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

const { chatProfilesAsked, chatProfilesAnswered, profilePicked, profileBound } =
  workspaceActions

export { profileBound }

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

export function teamChat(state: WorkspaceState, sessionId: string): boolean {
  const channelId = channelIdOf(state, sessionId)
  return channelId !== undefined && channelOf(state, channelId)?.owner?.kind === "group"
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

export function profileStartNow(
  state: WorkspaceState,
  sessionId: string,
): { readonly model: ModelRef; readonly access: AccessMode } | undefined {
  if (!teamChat(state, sessionId)) return undefined
  const profile = profileForNextTurn(state, sessionId)
  if (!profile) return undefined
  const listed = composerModels.find(
    (model) =>
      model.modelId === profile.model &&
      agentForProvider(model.provider) === profile.agent,
  )
  const provider =
    listed?.provider ??
    composerModels.find((model) => agentForProvider(model.provider) === profile.agent)
      ?.provider
  return provider === undefined
    ? undefined
    : { model: { provider, modelId: profile.model }, access: profile.access }
}

const readsInFlight = new WeakMap<object, Map<string, Promise<void>>>()

function inFlight(workspace: object): Map<string, Promise<void>> {
  const known = readsInFlight.get(workspace)
  if (known) return known
  const made = new Map<string, Promise<void>>()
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
      await (inFlight(workspace).get(`${sessionId}\u{1f}${token ?? ""}`) ??
        dispatch(readChatProfiles(sessionId)))
    }
  }
}

export function readChatProfiles(
  sessionId: string,
  byConversation = false,
): WorkspaceCommand<Promise<void>> {
  return (dispatch, getState, { workspace, newId }) => {
    const state = getState().workspace
    if (!workspace.profiles || !teamChat(state, sessionId)) return Promise.resolve()
    const token = newId()
    const reads = inFlight(workspace)
    const key = `${sessionId}\u{1f}${token}`
    const read = dispatch(askChatProfiles(sessionId, token, byConversation)).finally(() =>
      reads.delete(key),
    )
    reads.set(key, read)
    return read
  }
}

function askChatProfiles(
  sessionId: string,
  token: string,
  byConversation: boolean,
): WorkspaceCommand<Promise<void>> {
  return async (dispatch, getState, { workspace }) => {
    const state = getState().workspace
    if (!workspace.profiles) return
    const session = sessionOf(state, sessionId)
    const channelId =
      byConversation || (session && knownToSource(session))
        ? undefined
        : startsIn(state, channelIdOf(state, sessionId) ?? "", sessionId)
    dispatch(chatProfilesAsked({ sessionId, token }))
    try {
      const value = await workspace.profiles(sessionId, channelId)
      dispatch(
        chatProfilesAnswered({
          sessionId,
          token,
          read: { kind: "read", value },
          ...(channelId === undefined ? {} : { byChannel: true }),
        }),
      )
    } catch {
      dispatch(chatProfilesAnswered({ sessionId, token, read: { kind: "failed" } }))
    }
  }
}
