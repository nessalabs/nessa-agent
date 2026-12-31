import type { SettingsPageShape } from "../settings-shape"

export const chatPage = {
  id: "chat",
  label: "Chat",
  scope: "general",
  kind: "workspace",
  tabs: [
    {
      id: "decisions",
      label: "Decisions",
      keywords: "ask questions choices recommended wait",
      settings: [
        {
          id: "auto-pick",
          label: "Easy-to-undo choices",
          detail: "Who settles them when you have not. Projects can set their own.",
          keywords: "autopick auto-pick recommended answer default timeout helper",
        },
        {
          id: "auto-pick-after",
          label: "Pick after",
          keywords: "wait minutes hours",
        },
      ],
    },
    {
      id: "replies",
      label: "Replies",
      keywords: "reply style plain coordinator custom tone how agents talk",
      settings: [
        {
          id: "reply-style",
          label: "Reply style",
          detail: "How agents talk in new chats.",
          keywords: "replies plain coordinator custom tone style",
        },
      ],
    },
    {
      id: "worktrees",
      label: "Worktrees",
      keywords: "git worktree copy folder branch",
      gate: "worktrees",
      settings: [
        {
          id: "share-disk-space",
          label: "Share disk space",
          detail: "New worktrees share files with the project until they change.",
          keywords: "copy on write clone size storage git worktree",
        },
        {
          id: "clear-old-worktrees",
          label: "Clear up old ones",
          detail:
            "A week after its chat was deleted, if nothing in it changed. Its work is saved first, but not files Git ignores.",
          keywords: "remove delete automatic old worktree disk space clean up",
        },
        {
          id: "worktree-setup",
          label: "Get projects ready",
          detail: "These run once in each new worktree.",
          keywords: "setup script install commands dependencies pnpm npm uv worktree",
        },
        {
          id: "worktree-list",
          label: "Worktrees on disk",
          detail: "Removing one saves its work first, but not files Git ignores.",
          keywords: "worktree list size space clean up remove restore bring back deleted",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
