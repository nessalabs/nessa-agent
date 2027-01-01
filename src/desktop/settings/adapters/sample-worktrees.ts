import type { Worktree, WorktreeContents } from "../model/worktree-list"
import type { WorktreeSettingsGateway } from "./worktree-settings-gateway"

const MB = 1024 ** 2

const made = (
  sessionId: string,
  branch: string,
  stands: Worktree["stands"],
): Worktree => ({
  sessionId,
  branch,
  stands,
  project: "/Users/sam/code/desktop-app",
  folder: `/Users/sam/.nessa/own-copies/folders/${sessionId}`,
  ...(stands === "removed" ? { removedAtMs: Date.UTC(2026, 11, 28, 12) } : {}),
  ...(stands === "kept" ? { goesAtMs: Date.UTC(2027, 0, 7, 12) } : {}),
})

const sampleList: readonly Worktree[] = [
  made("split-panes", "nessa/split-panes-for-the-chat-7c1e90ab", "used"),
  made("frost", "nessa/frosted-sidebar-loses-blur-2b6d41f0", "used"),
  made("page-mode", "nessa/composer-page-mode-threshold-e05a9c37", "used"),
  made("old-drag", "nessa/drag-tabs-between-windows-91fd3c20", "kept"),
  made("old-print", "nessa/print-a-chat-4408be1d", "kept"),
  made("old-zoom", "nessa/zoom-with-the-keyboard-a7723e5c", "removed"),
]

const sampleContents: Readonly<Record<string, WorktreeContents>> = {
  "split-panes": { freesBytes: 1840 * MB },
  frost: { freesBytes: 312 * MB },
  "page-mode": { freesBytes: 96 * MB },
  "old-drag": { freesBytes: 745 * MB },
  "old-print": { freesBytes: 128 * MB, heldBy: "git_at_work" },
  "old-zoom": { freesBytes: 54 * MB },
}

export function sampleWorktrees(
  list: readonly Worktree[] = sampleList,
): WorktreeSettingsGateway {
  let all = list
  const stand = (sessionId: string, stands: Worktree["stands"]) => {
    all = all.map((each) =>
      each.sessionId === sessionId
        ? { ...made(sessionId, each.branch, stands), project: each.project }
        : each,
    )
    return "done" as const
  }
  const settings = { shareDiskSpace: true, clearOldWorktrees: true }
  return {
    read: async () => settings,
    set: async (change) => ({ ...settings, ...change }),
    setups: async () => ({ setups: [], areMore: false }),
    setSetup: async () => {},
    worktrees: async () => ({ all, areMore: false }),
    contents: async (sessionId) =>
      Object.hasOwn(sampleContents, sessionId) ? (sampleContents[sessionId] ?? {}) : {},
    remove: async (sessionId) => stand(sessionId, "removed"),
    restore: async (sessionId) => stand(sessionId, "kept"),
  }
}
