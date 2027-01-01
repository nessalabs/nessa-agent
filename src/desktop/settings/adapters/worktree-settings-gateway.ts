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
  set(change: Partial<WorktreeSettings>): Promise<WorktreeSettings>
  setups(): Promise<RepositorySetups>
  setSetup(setup: RepositorySetup): Promise<void>
  worktrees(): Promise<Worktrees>
  contents(sessionId: string): Promise<WorktreeContents>
  remove(sessionId: string): Promise<Removal>
  restore(sessionId: string): Promise<Restoral>
}

export function worktreeSettingsGateway(
  connected: () => Promise<Pick<ClientGroups, "machines">>,
): WorktreeSettingsGateway {
  return {
    read: async () => (await connected()).machines.getWorktreeSettings(),
    set: async (change) => (await connected()).machines.setWorktreeSettings(change),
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
    contents: async (sessionId) =>
      (await connected()).machines.getWorktreeContents({ sessionId }),
    async remove(sessionId) {
      const { machines } = await connected()
      return (await machines.removeWorktree({ sessionId })).outcome
    },
    async restore(sessionId) {
      const { machines } = await connected()
      return (await machines.restoreWorktree({ sessionId })).outcome
    },
  }
}
