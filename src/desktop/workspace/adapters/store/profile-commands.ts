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

export { profilePicked as pickProfile, profileBound }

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
    entry(state.profilePicks, sessionId),
  )
}

export function profileToBindNow(
  state: WorkspaceState,
  sessionId: string,
): string | undefined {
  if (!teamChat(state, sessionId)) return undefined
  const read = entry(state.chatProfiles, sessionId)
  return profileToBind(
    read?.kind === "read" ? read.value : undefined,
    entry(state.profilePicks, sessionId),
  )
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

export function readChatProfiles(sessionId: string): WorkspaceCommand<Promise<void>> {
  return async (dispatch, getState, { workspace, newId }) => {
    const state = getState().workspace
    if (!workspace.profiles || !teamChat(state, sessionId)) return
    const session = sessionOf(state, sessionId)
    const channelId =
      session && knownToSource(session)
        ? undefined
        : startsIn(state, channelIdOf(state, sessionId) ?? "", sessionId)
    const token = newId()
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
