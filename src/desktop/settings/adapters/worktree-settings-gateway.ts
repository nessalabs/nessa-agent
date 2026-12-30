import type { ClientGroups, WorktreeSettings } from "@nessa/client/internal"
import type { RepositorySetup, RepositorySetups } from "../model/worktree-setups"

export interface WorktreeSettingsGateway {
  read(): Promise<WorktreeSettings>
  set(settings: WorktreeSettings): Promise<WorktreeSettings>
  setups(): Promise<RepositorySetups>
  setSetup(setup: RepositorySetup): Promise<void>
}

export function worktreeSettingsGateway(
  connected: () => Promise<Pick<ClientGroups, "machines">>,
): WorktreeSettingsGateway {
  return {
    read: async () => (await connected()).machines.getWorktreeSettings(),
    set: async (settings) => (await connected()).machines.setWorktreeSettings(settings),
    async setups() {
      const { items, truncated } = await (await connected()).machines.listWorktreeSetups()
      return { setups: items, areMore: truncated }
    },
    async setSetup({ folder, commands, isOn }) {
      const { machines } = await connected()
      await machines.setWorktreeSetup({
        folder,
        commands: [...commands],
        isOn,
      })
    },
  }
}
