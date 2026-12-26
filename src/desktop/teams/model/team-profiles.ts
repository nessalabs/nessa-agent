import {
  agentForProvider,
  defaultComposerModel,
  type ComposerModel,
} from "../../model/composer-options"

import { agentChoice, teamProfileAgents } from "../../../onboarding/model/onboarding"
import type { AccessMode } from "../../workspace/model/access"
import type { ProfileAgent } from "../../workspace/model/team-chat-profile"

export type { ProfileAgent }
export type ProfileAccess = AccessMode

export const profileAgents = (): readonly ProfileAgent[] => teamProfileAgents()

export interface TeamProfile {
  readonly id: string
  readonly name: string
  readonly agent: ProfileAgent
  readonly model: string
  readonly access: ProfileAccess
  readonly bound: number
}

export interface TeamModel {
  readonly agent: ProfileAgent
  readonly modelId: string
  readonly displayName: string
}

export interface TeamProfiles {
  readonly revision: number
  readonly profiles: readonly TeamProfile[]
  readonly models: readonly TeamModel[]
}

export interface ProfileDraft {
  readonly id?: string
  readonly name: string
  readonly agent: ProfileAgent
  readonly model: string
  readonly access: ProfileAccess
}

export type ProfileChange =
  | { readonly kind: "save"; readonly draft: ProfileDraft }
  | { readonly kind: "remove"; readonly id: string }

export type ProfilesState = { readonly seq: number } & (
  | { readonly kind: "idle"; readonly refusal?: ProfileRefusal }
  | {
      readonly kind: "editing"
      readonly draft: ProfileDraft
      readonly refusal?: ProfileRefusal
    }
  | { readonly kind: "sending"; readonly change: ProfileChange }
)

export interface ProfileRefusal {
  readonly code: string | undefined
  readonly change: ProfileChange["kind"]
}

export type ProfilesEvent =
  | { readonly type: "add"; readonly models: readonly ComposerModel[] }
  | {
      readonly type: "edit"
      readonly profile: TeamProfile
      readonly models: readonly TeamModel[]
    }
  | { readonly type: "draft"; readonly draft: ProfileDraft }
  | { readonly type: "cancel" }
  | { readonly type: "save" }
  | { readonly type: "remove"; readonly id: string }
  | { readonly type: "settled"; readonly seq: number }
  | { readonly type: "refused"; readonly seq: number; readonly code: string | undefined }

export const initialProfiles: ProfilesState = { kind: "idle", seq: 0 }

export function pickable(models: readonly TeamModel[]): readonly ComposerModel[] {
  return models.flatMap(({ agent, modelId, displayName }) => {
    const provider = agentChoice(agent)?.description.catalogProvider
    return provider === undefined
      ? []
      : [
          {
            provider,
            modelId,
            displayName,
            reasoning: null,
            fastMode: false,
            maxContextWindowTokens: 0,
          },
        ]
  })
}

export function modelsFor(
  agent: ProfileAgent,
  models: readonly ComposerModel[],
): readonly ComposerModel[] {
  return models.filter((model) => agentForProvider(model.provider) === agent)
}

export function withAgent(
  draft: ProfileDraft,
  agent: ProfileAgent,
  models: readonly ComposerModel[],
): ProfileDraft {
  if (agent === draft.agent) return draft
  return {
    ...draft,
    agent,
    model: defaultComposerModel(modelsFor(agent, models))?.modelId ?? "",
  }
}

export function modelRefOf(
  draft: ProfileDraft,
  models: readonly ComposerModel[],
): { readonly provider: string; readonly modelId: string } | undefined {
  const listed = modelsFor(draft.agent, models).find(
    (model) => model.modelId === draft.model,
  )
  return listed && { provider: listed.provider, modelId: listed.modelId }
}

export function withModel(
  draft: ProfileDraft,
  model: { readonly provider: string; readonly modelId: string },
): ProfileDraft {
  const agent = agentForProvider(model.provider)
  return agent !== undefined && profileAgents().includes(agent)
    ? { ...draft, agent, model: model.modelId }
    : draft
}

export function newDraft(models: readonly ComposerModel[]): ProfileDraft {
  return withAgent(
    { name: "", agent: "", model: "", access: "ask" },
    profileAgents()[0] ?? "",
    models,
  )
}

export function runnable(
  profile: Pick<TeamProfile, "agent" | "model">,
  models: readonly TeamModel[],
): boolean {
  return models.some(
    (each) => each.agent === profile.agent && each.modelId === profile.model,
  )
}

export function draftOf(
  profile: TeamProfile,
  models: readonly TeamModel[],
): ProfileDraft {
  return {
    id: profile.id,
    name: profile.name,
    agent: profile.agent,
    model: runnable(profile, models) ? profile.model : "",
    access: profile.access,
  }
}

export function draftReady(draft: ProfileDraft): boolean {
  return draft.name.trim().length > 0 && draft.model.length > 0
}

function send(state: ProfilesState, change: ProfileChange): ProfilesState {
  return { kind: "sending", change, seq: state.seq + 1 }
}

export function profilesReducer(
  state: ProfilesState,
  event: ProfilesEvent,
): ProfilesState {
  const { seq } = state
  switch (event.type) {
    case "add":
      return state.kind === "sending"
        ? state
        : { kind: "editing", draft: newDraft(event.models), seq }
    case "edit":
      return state.kind === "sending"
        ? state
        : { kind: "editing", draft: draftOf(event.profile, event.models), seq }
    case "draft":
      return state.kind === "editing"
        ? { kind: "editing", draft: event.draft, seq }
        : state
    case "cancel":
      return state.kind === "editing" ? { kind: "idle", seq } : state
    case "save":
      return state.kind === "editing" && draftReady(state.draft)
        ? send(state, {
            kind: "save",
            draft: { ...state.draft, name: state.draft.name.trim() },
          })
        : state
    case "remove":
      return state.kind === "sending"
        ? state
        : send(state, { kind: "remove", id: event.id })
    case "settled":
      return state.kind === "sending" && seq === event.seq ? { kind: "idle", seq } : state
    case "refused": {
      if (state.kind !== "sending" || seq !== event.seq) return state
      const refusal = { code: event.code, change: state.change.kind }
      return state.change.kind === "save"
        ? { kind: "editing", draft: state.change.draft, refusal, seq }
        : { kind: "idle", refusal, seq }
    }
  }
}
