import type { WorkSource } from "../../application/ports"
import type { ChatWork } from "../../model/chat-work"

type Seeds = Readonly<Record<string, { work: ChatWork; stillOpen?: readonly string[] }>>

const plain: ChatWork = {
  into: "main",
  canAdd: true,
  canUndo: false,
  combining: false,
  unsolved: [],
}

const samples: Seeds = {
  "traffic-lights": { work: plain },
  tint: { work: { ...plain, canUndo: true } },
  "study-chat-1": { work: { ...plain, canUndo: true } },
  "page-mode": {
    work: plain,
    stillOpen: ["src/desktop/workspace/model/pane-tree.ts", "src/desktop/main.tsx"],
  },
}

const looksWhileItCombines = 3

export function sampleWork(seeds: Seeds = samples): WorkSource {
  const works = new Map(Object.entries(seeds).map(([id, { work }]) => [id, work]))
  const looks = new Map<string, number>()
  return {
    async read(sessionId) {
      const work = works.get(sessionId) ?? null
      if (!work?.combining) return work
      const seen = (looks.get(sessionId) ?? 0) + 1
      looks.set(sessionId, seen)
      if (seen <= looksWhileItCombines) return work
      const unsolved = seeds[sessionId]?.stillOpen ?? []
      const over = { ...work, combining: false, unsolved }
      works.set(sessionId, over)
      return over
    },
    async change(sessionId, change) {
      const work = works.get(sessionId)
      if (!work) return "settled"
      const combines = Boolean(seeds[sessionId]?.stillOpen) && !looks.has(sessionId)
      works.set(
        sessionId,
        combines
          ? { ...work, combining: true }
          : {
              ...work,
              canAdd: change === "undo",
              canUndo: change === "add",
              unsolved: [],
            },
      )
      return "settled"
    },
  }
}
