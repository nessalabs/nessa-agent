import type { WorkSource } from "../../application/ports"
import type { ChatWork, WorkRefusal } from "../../model/chat-work"

type Seeds = Readonly<Record<string, { work: ChatWork; refusal?: WorkRefusal }>>

const samples: Seeds = {
  "traffic-lights": { work: { into: "main", canAdd: true, canUndo: false } },
  tint: { work: { into: "main", canAdd: true, canUndo: true } },
  "study-chat-1": { work: { into: "main", canAdd: true, canUndo: true } },
  "page-mode": {
    work: { into: "main", canAdd: true, canUndo: false },
    refusal: {
      why: "conflict",
      files: ["src/desktop/workspace/model/pane-tree.ts", "src/desktop/main.tsx"],
      more: false,
    },
  },
}

export function sampleWork(seeds: Seeds = samples): WorkSource {
  const works = new Map(Object.entries(seeds).map(([id, { work }]) => [id, work]))
  return {
    async read(sessionId) {
      return works.get(sessionId) ?? null
    },
    async change(sessionId, change) {
      const work = works.get(sessionId)
      const refusal = seeds[sessionId]?.refusal
      if (refusal) return refusal
      if (work)
        works.set(sessionId, {
          ...work,
          canAdd: change === "undo",
          canUndo: change === "add",
        })
      return "settled"
    },
  }
}
