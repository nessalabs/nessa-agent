import type { ClientGroups, WorktreeSettings } from "@nessa/client/internal"

export interface WorktreeSettingsGateway {
  read(): Promise<WorktreeSettings>
  set(settings: WorktreeSettings): Promise<WorktreeSettings>
}

export function worktreeSettingsGateway(
  connected: () => Promise<Pick<ClientGroups, "machines">>,
): WorktreeSettingsGateway {
  return {
    read: async () => (await connected()).machines.getWorktreeSettings(),
    set: async (settings) => (await connected()).machines.setWorktreeSettings(settings),
  }
}
