import type { ClientGroups, WorktreeSettings } from "@nessa/client/internal"
import type {
  Removal,
  Restoral,
  WorktreeContents,
  Worktrees,
} from "../model/worktree-list"
import type { RepositorySetup, RepositorySetups } from "../model/worktree-setups"

export interface WorktreeSettingsGateway {
  read(): Promise<WorktreeSettings>
  set(settings: WorktreeSettings): Promise<WorktreeSettings>
  setups(): Promise<RepositorySetups>
  setSetup(setup: RepositorySetup): Promise<void>
  worktrees(): Promise<Worktrees>
  contents(chat: string): Promise<WorktreeContents>
  remove(chat: string): Promise<Removal>
  restore(chat: string): Promise<Restoral>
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
    async worktrees() {
      const { items, truncated } = await (await connected()).machines.listWorktrees()
      return { all: items, areMore: truncated }
    },
    contents: async (chat) => (await connected()).machines.getWorktreeContents({ chat }),
    async remove(chat) {
      const { machines } = await connected()
      return (await machines.removeWorktree({ chat })).outcome
    },
    async restore(chat) {
      const { machines } = await connected()
      return (await machines.restoreWorktree({ chat })).outcome
    },
  }
}
