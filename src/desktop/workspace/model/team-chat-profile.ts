import type { ModelRef } from "./workspace-index"

export type ProfileAgent = "claude" | "codex"

export interface ChatProfile {
  readonly id: string
  readonly name: string
  readonly agent: ProfileAgent
  readonly model: string
}

export interface ChatProfiles {
  readonly profiles: ChatProfile[]
  readonly bound?: string
}

export type ChatProfilesRead =
  { readonly kind: "read"; readonly value: ChatProfiles } | { readonly kind: "failed" }

const refusals: ReadonlySet<string> = new Set(["profile_required", "profile_not_usable"])

export function isProfileRefusal(code: string | undefined): boolean {
  return code !== undefined && refusals.has(code)
}

export function shownProfile(
  read: ChatProfiles | undefined,
  picked: string | undefined,
): ChatProfile | undefined {
  if (!read) return undefined
  const find = (id: string | undefined) =>
    id === undefined ? undefined : read.profiles.find((profile) => profile.id === id)
  return (
    find(picked) ??
    find(read.bound) ??
    (read.bound === undefined && read.profiles.length === 1
      ? read.profiles[0]
      : undefined)
  )
}

export function pickAfterRead(
  picked: string | undefined,
  read: ChatProfiles,
): string | undefined {
  if (picked === undefined) return undefined
  return read.profiles.some((profile) => profile.id === picked) ? picked : undefined
}

export function profileToBind(
  read: ChatProfiles | undefined,
  picked: string | undefined,
): string | undefined {
  if (picked !== undefined) return picked
  const shown = shownProfile(read, undefined)
  return shown && shown.id !== read?.bound ? shown.id : undefined
}

export function readByChannel(
  prior: ChatProfiles | undefined,
  answer: ChatProfiles,
): ChatProfiles {
  return prior?.bound === undefined || answer.bound !== undefined
    ? answer
    : { ...answer, bound: prior.bound }
}

export function boundBySend(read: ChatProfiles, profileId: string): ChatProfiles {
  return { ...read, bound: profileId }
}

const profileProviders: Record<ProfileAgent, string> = {
  claude: "anthropic",
  codex: "openai",
}

export function profileModel(profile: ChatProfile): ModelRef {
  return { provider: profileProviders[profile.agent], modelId: profile.model }
}
