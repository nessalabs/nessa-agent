import { useMemo } from "react"
import type { OwnedWork } from "../../teams"
import { LOCAL_GATEWAY_ID, useWorkspaceSelector } from "../../workspace"

export function useOwnedWork(
  activeWorkspaceId: string,
): ReadonlyMap<string, readonly OwnedWork[]> {
  const channels = useWorkspaceSelector((state) => state.workspace.channels)
  const sessions = useWorkspaceSelector((state) => state.workspace.sessions)
  return useMemo(() => {
    const byTeam = new Map<string, OwnedWork[]>()
    for (const channel of channels) {
      if ((channel.gatewayId ?? LOCAL_GATEWAY_ID) !== activeWorkspaceId) continue
      if (channel.owner?.kind !== "group") continue
      const chats = Object.values(sessions).filter(
        (session) => session.channelId === channel.id,
      ).length
      const work = { id: channel.id, name: channel.name, chats, issues: 0 }
      byTeam.set(channel.owner.id, [...(byTeam.get(channel.owner.id) ?? []), work])
    }
    return byTeam
  }, [channels, sessions, activeWorkspaceId])
}
