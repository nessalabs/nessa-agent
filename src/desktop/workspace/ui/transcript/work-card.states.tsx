import type { Feature, State } from "@nessalabs/lightbox"
import { useEffect, useState } from "react"
import { Provider } from "react-redux"
import { workspaceActions } from "../../adapters/store/slice"
import { loadWorkspace, openSession } from "../../adapters/store/commands"
import type { ChangesSource, WorkSource } from "../../application/ports"
import type { ChangeListing } from "../../model/changes"
import type { ChangedTurn } from "../../model/changed-turns"
import type { ChatWork, WorkRefusal } from "../../model/chat-work"
import { emptyTranscript, type Message } from "../../model/transcript"
import { fakeSource, settle, testStore } from "../../testing"
import { ChangesProvider } from "../chrome/changes-source"
import { WorkProvider } from "../chrome/work-source"
import { WorkCard } from "./work-card"

const sessionId = "c"

const replyOf = (turnId: string): Message => ({
  id: `${turnId}/reply`,
  role: "agent",
  at: 1,
  turn: 1,
  parts: [{ kind: "text", text: "Done." }],
})

function changesOf(files: number, turns: readonly ChangedTurn[]): ChangesSource {
  const listing: ChangeListing = {
    state: "ready",
    version: "v1",
    root: "/repo",
    repository: {
      name: "repo",
      github: null,
      branch: "work",
      baseRef: "main",
      baseCommit: "c".repeat(40),
    },
    files: Array.from({ length: files }, (_, index) => ({
      path: `src/${index}.ts`,
      oldPath: null,
      status: "modified",
      additions: 11,
      deletions: 2,
      binary: false,
      oldBlob: "1".repeat(40),
      newBlob: "2".repeat(40),
      largeStamp: null,
    })),
    totals: { files, additions: files * 11, deletions: files * 2 },
    truncated: false,
  }
  return {
    glance: async () => listing,
    turns: async () => ({ turns, isKeeping: false }),
    read: async () => listing,
    file: async () => ({ state: "binary" }),
    guide: async () => null,
  }
}

function Card({
  files,
  turns,
  source,
}: {
  files: number
  turns: readonly ChangedTurn[]
  source: WorkSource
}) {
  const [store, setStore] = useState<ReturnType<typeof testStore>>()
  const latest = turns.at(-1)?.turnId ?? "none"
  useEffect(() => {
    let gone = false
    void (async () => {
      const made = testStore(fakeSource())
      await made.dispatch(loadWorkspace())
      made.dispatch(openSession({ sessionId }))
      await settle()
      made.dispatch(
        workspaceActions.transcriptLoaded({
          transcript: {
            ...emptyTranscript(sessionId),
            revision: 2,
            messages: [replyOf(latest)],
          },
        }),
      )
      if (!gone) setStore(made)
    })()
    return () => {
      gone = true
    }
  }, [latest])
  const [changes] = useState(() => changesOf(files, turns))
  if (!store) return null
  return (
    <Provider store={store}>
      <ChangesProvider source={changes}>
        <WorkProvider source={source}>
          <WorkCard sessionId={sessionId} />
        </WorkProvider>
      </ChangesProvider>
    </Provider>
  )
}

async function shown(canvas: HTMLElement, selector: string): Promise<HTMLElement> {
  for (let tries = 0; tries < 100; tries++) {
    const found = canvas.querySelector<HTMLElement>(selector)
    if (found) return found
    await new Promise((resolve) => setTimeout(resolve, 20))
  }
  throw new Error(`${selector} never appeared`)
}

const notAdded: ChatWork = {
  into: "main",
  canAdd: true,
  canUndo: false,
  combining: false,
  unsolved: [],
}
const lastButton = ".work-card button:last-child"

function state(
  work: ChatWork | null,
  {
    files = 3,
    turns = [],
    refusal,
    held = false,
    until,
    after,
  }: {
    files?: number
    turns?: readonly ChangedTurn[]
    refusal?: WorkRefusal
    held?: boolean
    until?: string
    after?: string
  } = {},
): State {
  const source: WorkSource = {
    read: async () => work,
    change: () => (held ? new Promise(() => {}) : Promise.resolve(refusal ?? "settled")),
  }
  return {
    render: () => <Card files={files} turns={turns} source={source} />,
    play: async ({ canvas }) => {
      const button = await shown(canvas, lastButton)
      if (after) await shown(canvas, after)
      if (!until) return
      button.click()
      await shown(canvas, until)
    },
  }
}

export default {
  title: "Transcript/Work card",
  widths: [320, 480, 720],
  tags: ["work"],
} satisfies Feature

export const NotAdded = state(notAdded)
export const Added = state({
  into: "main",
  canAdd: false,
  canUndo: true,
  combining: false,
  unsolved: [],
})
export const MoreSinceTheLastAdd = state({
  into: "main",
  canAdd: true,
  canUndo: true,
  combining: false,
  unsolved: [],
})
export const WithoutACount = state(notAdded, { files: 0 })
export const Adding = state(notAdded, {
  held: true,
  until: '[data-chat-work-doing="add"]',
})
export const FilesInTheWay = state(notAdded, {
  refusal: {
    why: "conflict",
    files: [
      "src/desktop/workspace/ui/panes/split-panes.tsx",
      "src/desktop/workspace/model/a-very-long-folder-name/that-goes-on/pane-tree.ts",
      "src/desktop/main.tsx",
      "package.json",
    ],
    more: false,
  },
  until: "[data-chat-work-refused]",
})
export const Combining = state(
  { ...notAdded, combining: true },
  { after: "[data-chat-work-combining]" },
)
export const StillOpen = state(
  { ...notAdded, unsolved: ["src/desktop/main.tsx", "package.json"] },
  { after: '[data-chat-work-refused="unsolved"]' },
)
export const AddedToALongBranch = state({
  into: "feature/sign-in-after-a-long-sleep-of-the-laptop",
  canAdd: false,
  canUndo: true,
  combining: false,
  unsolved: [],
})
export const LongBranch = state(
  {
    into: "feature/sign-in-after-a-long-sleep-of-the-laptop",
    canAdd: true,
    canUndo: true,
    combining: false,
    unsolved: [],
  },
  {
    refusal: { why: "branch-in-use", files: [], more: false },
    until: "[data-chat-work-refused]",
  },
)

const turn = (turnId: string, files: number, others = 0): ChangedTurn => ({
  turnId,
  changed: { files, additions: files * 9, deletions: files },
  others,
  isWhole: true,
})
export const LatestTurn = state(notAdded, { turns: [turn("one", 1), turn("two", 3)] })
export const AfterAQuestion = state(notAdded, {
  turns: [turn("one", 2), turn("two", 0)],
})
export const SharedFolder = state(null, { turns: [turn("one", 2, 2)] })
