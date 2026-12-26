import { useCallback, useState, type ReactNode } from "react"
import { modelAccountRefusal, refusalCode } from "@nessa/client/internal"
import {
  ModelKeysSection,
  ProfilesSection,
  useTeamRead,
  type KeyChange,
  type ProfileChange,
} from "../../teams"
import { useWorkspaceSelector } from "../../workspace"
import { gatewayModels } from "../../workspace/application/workspace-state"
import type { TeamsGateway } from "../adapters/teams-gateway"

const keyRefusalCode = (error: unknown): string | undefined =>
  modelAccountRefusal(error) ??
  (refusalCode(error) === "not_allowed" ? "not_allowed" : undefined)

export function useTeamAccounts(
  gateway: TeamsGateway,
  activeWorkspaceId: string,
  teamId: string | undefined,
): { readonly profiles: ReactNode; readonly modelKeys: ReactNode } {
  const catalogue = useWorkspaceSelector((state) =>
    gatewayModels(state.workspace, activeWorkspaceId),
  )
  const [profiles, rereadProfiles] = useTeamRead(
    useCallback(
      () =>
        teamId
          ? gateway.profiles(teamId)
          : Promise.resolve({ revision: 0, profiles: [], models: [] }),
      [gateway, teamId],
    ),
    teamId ?? "",
  )
  const [learnedProfiles, setLearnedProfiles] = useState(0)
  const profilesRevision = Math.max(
    profiles.kind === "read" ? profiles.value.revision : 0,
    learnedProfiles,
  )
  const changeProfile = useCallback(
    async (change: ProfileChange) => {
      if (!teamId) return
      try {
        const left =
          change.kind === "save"
            ? await gateway.saveProfile(profilesRevision, teamId, change.draft)
            : await gateway.removeProfile(profilesRevision, change.id)
        setLearnedProfiles((was) => Math.max(was, left))
      } finally {
        rereadProfiles()
      }
    },
    [gateway, teamId, profilesRevision, rereadProfiles],
  )
  const [modelKeys, rereadModelKeys] = useTeamRead(
    useCallback(
      () =>
        teamId
          ? gateway.modelKeys(teamId)
          : Promise.resolve({ revision: 0, keys: [], fallsBackToOrganization: false }),
      [gateway, teamId],
    ),
    teamId ?? "",
  )
  const [learnedKeys, setLearnedKeys] = useState(0)
  const keysRevision = Math.max(
    modelKeys.kind === "read" ? modelKeys.value.revision : 0,
    learnedKeys,
  )
  const keysRead = modelKeys.kind === "read"
  const changeKey = useCallback(
    async (change: KeyChange) => {
      if (!teamId || !keysRead) throw new Error("Model keys were not read")
      try {
        const left = await gateway.changeKey(keysRevision, teamId, change)
        setLearnedKeys((was) => Math.max(was, left))
      } finally {
        rereadModelKeys()
        rereadProfiles()
      }
    },
    [gateway, teamId, keysRead, keysRevision, rereadModelKeys, rereadProfiles],
  )
  return {
    profiles: (
      <ProfilesSection
        profiles={profiles}
        catalogue={catalogue}
        onChange={changeProfile}
      />
    ),
    modelKeys: (
      <ModelKeysSection
        keys={modelKeys}
        refusalCode={keyRefusalCode}
        onChange={changeKey}
      />
    ),
  }
}
