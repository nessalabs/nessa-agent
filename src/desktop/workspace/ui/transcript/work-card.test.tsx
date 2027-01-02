// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, onTestFinished, vi } from "vitest"
import { loadWorkspace, openSession } from "../../adapters/store/commands"
import { selectIsAsking, selectLinkPreview } from "../../adapters/store/selectors"
import { workspaceActions } from "../../adapters/store/slice"
import { changeFeatures } from "../../../app-mode/adapters/app-mode-preference"
import type { ServicesSource } from "../../../services/application/ports"
import { noServers } from "../../../services/model/found-server"
import type { ServiceState } from "../../../services/model/service"
import { sampleTools } from "../../../tools/adapters/sample-tools"
import { toolChoices } from "../../../tools/application/tool-choices"
import { ToolsContext } from "../../../tools/ui/tools-context"
import { ServicesContext } from "../../../services/ui/services-context"
import type { ChangesSource, WorkSource } from "../../application/ports"
import { chatGateway } from "../../application/workspace-state"
import type { ChangeListing } from "../../model/changes"
import type { ChangedTurn } from "../../model/changed-turns"
import type { ChatWork, WorkAnswer, WorkChange } from "../../model/chat-work"
import type { GatewaySnapshot } from "../../model/gateway-id"
import { emptyTranscript, type Message } from "../../model/transcript"
import { fakeSource, settle, testStore } from "../../testing"
import { ChangesProvider } from "../chrome/changes-source"
import { WorkProvider } from "../chrome/work-source"
import { WorkCard } from "./work-card"

vi.mock("../link-preview/use-link-clicks", () => ({ pagesOpenHere: () => true }))

const sessionId = "c"
const notAdded: ChatWork = {
  into: "main",
  canAdd: true,
  canUndo: false,
  combining: false,
  unsolved: [],
}
const added: ChatWork = {
  into: "main",
  canAdd: false,
  canUndo: true,
  combining: false,
  unsolved: [],
}

function listing(count: number): ChangeListing {
  return {
    state: "ready",
    version: `v${count}`,
    root: "/repo",
    repository: {
      name: "repo",
      github: null,
      branch: "work",
      baseRef: "main",
      baseCommit: "c".repeat(40),
    },
    files: Array.from({ length: count }, (_, index) => ({
      path: `${index}.txt`,
      oldPath: null,
      status: "modified" as const,
      additions: 2,
      deletions: 1,
      binary: false,
      oldBlob: "1".repeat(40),
      newBlob: "2".repeat(40),
      largeStamp: null,
    })),
    totals: { files: count, additions: count * 2, deletions: count },
    truncated: false,
  }
}

let host: HTMLDivElement
const tools = toolChoices(sampleTools(), () => () => {})
let root: Root
beforeEach(() => {
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const replyOf = (turnId: string): Message => ({
  id: `${turnId}/reply`,
  role: "agent",
  at: 1,
  turn: 1,
  parts: [{ kind: "text", text: "Done." }],
})

async function shown(work: ChatWork | null, files = 3, services?: ServicesSource) {
  const git = {
    work,
    files,
    turns: [] as readonly ChangedTurn[],
    isKeeping: false,
    latest: null as string | null,
    isBroken: false,
    reads: 0,
    turnReads: 0,
    slow: async () => {},
    counts: 0,
    asked: [] as WorkChange[],
    answer: async (): Promise<WorkAnswer> => "settled",
  }
  const workSource: WorkSource = {
    async read() {
      git.reads += 1
      await git.slow()
      if (git.isBroken) throw new Error("no answer")
      return git.work
    },
    async change(_, change) {
      git.asked.push(change)
      return git.answer()
    },
  }
  const changes: ChangesSource = {
    glance: async () => listing(git.files),
    async turns() {
      git.turnReads += 1
      if (git.isBroken) throw new Error("no answer")
      return { turns: git.turns, isKeeping: git.isKeeping }
    },
    async read() {
      git.counts += 1
      return listing(git.files)
    },
    file: async () => ({ state: "binary" }),
    guide: async () => null,
  }
  const store = testStore(fakeSource())
  await store.dispatch(loadWorkspace())
  store.dispatch(openSession({ sessionId }))
  let revision = 1
  const works = (since: number | null) =>
    act(async () => {
      revision += 1
      store.dispatch(
        workspaceActions.transcriptLoaded({
          transcript: {
            ...emptyTranscript(sessionId),
            revision,
            messages: [replyOf(git.latest ?? git.turns.at(-1)?.turnId ?? "none")],
            activity: since === null ? null : { label: "Thinking", since },
          },
        }),
      )
      await settle()
    })
  await works(null)
  await act(async () => {
    root.render(
      <Provider store={store}>
        <ChangesProvider source={changes}>
          <WorkProvider source={workSource}>
            <ToolsContext.Provider value={tools}>
              <ServicesContext.Provider value={services}>
                <WorkCard sessionId={sessionId} />
              </ServicesContext.Provider>
            </ToolsContext.Provider>
          </WorkProvider>
        </ChangesProvider>
      </Provider>,
    )
    await settle()
  })
  return { git, store, works }
}

const withFakeTimeouts = () => {
  vi.useFakeTimers({
    toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval"],
  })
  onTestFinished(() => void vi.useRealTimers())
}

const card = () => host.querySelector(".work-card")
const button = (name: string) =>
  [...host.querySelectorAll("button")].find((each) => each.textContent === name)
const merged = () =>
  host.querySelector<HTMLButtonElement>('button[data-chat-work-asks="undo"]')
const undoMerge = async () => {
  const items = () => document.querySelectorAll<HTMLElement>('[role="menuitem"]')
  for (let tries = 0; tries < 5 && items().length === 0; tries += 1)
    await act(async () => {
      merged()?.dispatchEvent(
        new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }),
      )
      await settle()
    })
  await act(async () => {
    items()[0]?.click()
    await settle()
  })
}
const press = (name: string) =>
  act(async () => {
    const found = button(name)
    if (!found) throw new Error(`No button ${name}`)
    found.click()
    await settle()
  })

it("[WORKCARD-001|test|nothing-to-do] draws nothing without work of its own", async () => {
  await shown(null)
  expect(card()).toBeNull()
})

it("[WORKCARD-001|test|hidden-while-working][WORKCARD-002|test|asks-when-a-turn-ends] goes while the chat works and asks again after", async () => {
  const { git, works } = await shown(notAdded)
  expect(card()?.textContent).toContain("3 files changed")
  await works(1)
  expect(card()).toBeNull()
  const before = git.reads
  git.work = added
  await works(null)
  expect(git.reads).toBe(before + 1)
  expect(card()?.textContent).toContain("Merged into main")
})

it("[WORKCARD-002|test|asks-again-after-a-change][WORKCARD-004|test|counted-again] says only what is read after the change", async () => {
  const { git } = await shown(notAdded)
  const counted = git.counts
  await press("Merge into main")
  expect(card()?.textContent).toContain("3 files changed")
  expect(card()?.textContent).not.toContain("Merged")
  expect(git.counts).toBe(counted + 1)
  git.work = added
  await press("Merge into main")
  expect(card()?.textContent).toContain("Merged into main")
  expect(button("Merge into main")).toBeUndefined()
  git.work = notAdded
  await undoMerge()
  expect(git.asked).toEqual(["add", "add", "undo"])
  expect(button("Merge into main")).toBeDefined()
})

it("[WORKCARD-002|test|both-shut-on-the-way] shuts both buttons while one is on its way", async () => {
  const { git } = await shown({
    into: "main",
    canAdd: true,
    canUndo: true,
    combining: false,
    unsolved: [],
  })
  let answer: (said: WorkAnswer) => void = () => {}
  git.answer = () =>
    new Promise((resolve) => {
      answer = resolve
    })
  await undoMerge()
  expect(button("Undoing…")?.disabled).toBe(true)
  expect(button("Merge into main")?.disabled).toBe(true)
  await press("Merge into main")
  expect(git.asked).toEqual(["undo"])
  await act(async () => {
    answer("settled")
    await settle()
  })
  expect(merged()?.disabled).toBe(false)
})

it("[WORKCARD-003|test|what-is-in-the-way][WORKCARD-003|test|names-the-files] says what is in the way until the next turn", async () => {
  const { git, works } = await shown(notAdded)
  git.answer = async () => ({
    why: "conflict",
    files: ["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"],
    more: true,
  })
  await press("Merge into main")
  const refused = host.querySelector('[data-chat-work-refused="conflict"]')
  expect(refused?.closest('[role="status"]')).not.toBeNull()
  expect(refused?.querySelector("p")?.textContent).toBe(
    "The same lines were changed on main",
  )
  expect(
    [...(refused?.querySelectorAll("li") ?? [])].map((each) => each.textContent),
  ).toEqual(["a.txt", "b.txt", "c.txt", "2+ more"])
  await works(1)
  await works(null)
  expect(host.querySelector("[data-chat-work-refused]")).toBeNull()
})

it("[WORKCARD-006|test|says-that-it-combines][WORKCARD-006|test|looks-until-it-is-over] says that both are combined and looks until it is over", async () => {
  withFakeTimeouts()
  const { git, works } = await shown({ ...notAdded, canUndo: true, combining: true })
  expect(card()?.querySelector('[role="status"]')?.textContent).toBe(
    "The same lines were changed on main",
  )
  expect(button("Combining…")?.disabled).toBe(true)
  expect(merged()?.disabled).toBe(true)
  const passes = (ms: number) =>
    act(async () => {
      vi.advanceTimersByTime(ms)
      await settle()
    })
  const before = git.reads
  await passes(1_000)
  await passes(1_000)
  expect(git.reads).toBe(before + 2)
  await works(1)
  const hidden = git.reads
  await passes(2_000)
  expect(git.reads).toBe(hidden)
  git.work = added
  await works(null)
  expect(card()?.textContent).toContain("Merged into main")
  const over = git.reads
  await passes(2_000)
  expect(git.reads).toBe(over)
})

it("[WORKCARD-006|test|looks-until-it-is-over] waits for a slow read before it looks again", async () => {
  withFakeTimeouts()
  const { git } = await shown({ ...notAdded, combining: true })
  const answers: (() => void)[] = []
  git.slow = () => new Promise((resolve) => answers.push(resolve))
  const before = git.reads
  for (let second = 0; second < 5; second += 1)
    await act(async () => {
      vi.advanceTimersByTime(1_000)
      await settle()
    })
  expect(git.reads).toBe(before + 1)
  git.work = added
  await act(async () => {
    answers[0]?.()
    await settle()
  })
  expect(card()?.textContent).toContain("Merged into main")
})

it("[WORKCARD-006|test|names-what-is-open] names the files that still hold both", async () => {
  const { git } = await shown({ ...notAdded, unsolved: ["a.txt", "b.txt"] })
  const open = host.querySelector('[data-chat-work-refused="unsolved"]')
  expect(open?.querySelector("p")?.textContent).toBe(
    "Both versions are still in these files",
  )
  expect(
    [...(open?.querySelectorAll("li") ?? [])].map((each) => each.textContent),
  ).toEqual(["a.txt", "b.txt"])
  await press("Combine again")
  expect(git.asked).toEqual(["add"])
})

it("[WORKCARD-004|test|opens-the-changes] opens the chat's changes view", async () => {
  const { store } = await shown(notAdded)
  await act(async () => {
    host.querySelector<HTMLButtonElement>("[data-chat-work-files]")?.click()
    await settle()
  })
  expect(store.getState().workspace.chatDetails.view).toMatchObject({
    kind: "changes",
    sessionId,
    mode: "diff",
  })
})

it("[WORKCARD-004|test|no-count] says where the work isn't yet without a count", async () => {
  await shown(notAdded, 0)
  expect(card()?.textContent).toContain("Not in main yet")
  expect(host.querySelector("[data-chat-work-files]")).toBeNull()
  expect(button("Merge into main")).toBeDefined()
})

it("[WORKCARD-002|test|asks-when-the-gateway-is-back] asks once when the gateway is connected again", async () => {
  const { git, store } = await shown(notAdded)
  const gatewayId = chatGateway(store.getState().workspace, sessionId)
  const goes = (status: GatewaySnapshot["status"]) =>
    act(async () => {
      store.dispatch(
        workspaceActions.gatewaysUpdated({
          gateways: [
            {
              gatewayId,
              label: "My box",
              url: "wss://box.example.com/",
              isLocal: false,
              status,
              updatedAtMs: 0,
            },
          ],
        }),
      )
      await settle()
    })
  await goes("connected")
  const before = git.reads
  await goes("disconnected")
  await goes("reconnecting")
  await goes("connecting")
  expect(git.reads).toBe(before)
  git.work = added
  await goes("connected")
  expect(git.reads).toBe(before + 1)
  expect(card()?.textContent).toContain("Merged into main")
})

it("[WORKCARD-002|test|asks-when-the-person-is-back][WORKCARD-003|test|a-read-fails] asks when the person comes back and says when it couldn't", async () => {
  const warned = vi.spyOn(console, "warn").mockImplementation(() => {})
  const { git } = await shown(notAdded)
  const comesBack = () =>
    act(async () => {
      window.dispatchEvent(new Event("focus"))
      await settle()
    })
  git.isBroken = true
  await press("Merge into main")
  expect(host.querySelector('[role="status"]')?.textContent).toBe(
    "Couldn’t check where this stands",
  )
  expect(document.activeElement).toBe(button("Merge into main"))
  button("Merge into main")?.blur()
  git.isBroken = false
  git.work = added
  await comesBack()
  expect(host.querySelector("[data-chat-work-refused]")).toBeNull()
  expect(card()?.textContent).toContain("Merged into main")
  expect(document.activeElement).toBe(document.body)
  expect(warned).toHaveBeenCalledOnce()
  warned.mockRestore()
})

it("[WORKCARD-003|test|neither-is-possible] never says added when nothing can be added or undone", async () => {
  const { git } = await shown(notAdded, 0)
  git.answer = async () => {
    git.work = {
      into: "main",
      canAdd: false,
      canUndo: false,
      combining: false,
      unsolved: [],
    }
    return { why: "branch-gone", files: [], more: false }
  }
  await press("Merge into main")
  expect(card()?.textContent).toBe("Nothing to mergeThe branch main is gone")
})

it("[WORKCARD-005|test|added-is-announced][WORKCARD-005|test|focus-stays-on-the-card] announces the add and moves the focus to the button that is left", async () => {
  const { git } = await shown(notAdded)
  git.work = added
  button("Merge into main")?.focus()
  await press("Merge into main")
  expect(host.querySelector('[role="status"]')?.textContent).toBe("Merged into main")
  expect(document.activeElement).toBe(merged())
  git.work = { into: "main", canAdd: true, canUndo: true, combining: false, unsolved: [] }
  git.answer = async () => ({ why: "conflict", files: [], more: false })
  await act(async () => {
    window.dispatchEvent(new Event("focus"))
    await settle()
  })
  button("Merge into main")?.focus()
  await press("Merge into main")
  expect(document.activeElement).toBe(button("Merge into main"))
  git.answer = async () => "settled"
  git.work = notAdded
  const files = host.querySelector<HTMLButtonElement>("[data-chat-work-files]")
  files?.focus()
  await press("Merge into main")
  expect(document.activeElement).toBe(files)
})

it("[WORKCARD-005|test|focus-stays-on-the-card][WORKCARD-006|test|nothing-is-asked-meanwhile] gives the focus back when both are combined", async () => {
  const { git, works } = await shown(notAdded)
  git.work = { ...notAdded, combining: true }
  git.answer = async () => "settled"
  button("Merge into main")?.focus()
  await press("Merge into main")
  expect(button("Combining…")?.disabled).toBe(true)
  await works(1)
  expect(card()).toBeNull()
  git.work = { ...notAdded, unsolved: ["a.txt"] }
  await works(null)
  expect(document.activeElement).toBe(button("Combine again"))
})

async function withShop(isThere = true) {
  changeFeatures({ kind: "mode", mode: "advanced" })
  onTestFinished(() => changeFeatures({ kind: "mode", mode: "simple" }))
  const shop = {
    serviceId: "shop",
    name: "Shop",
    command: "pnpm dev",
    port: 3000,
    run: 1,
    state: "starting" as ServiceState,
    leftOver: false,
    startedAtMs: 1,
  }
  const inWindow = await shown(notAdded, 3, {
    list: async () => ({ ok: true, value: isThere ? [{ ...shop }] : [] }),
    log: async () => ({ ok: false, why: "gone" }),
    find: async () => ({ ok: true, value: noServers }),
    act: async () => ({ ok: true, value: undefined }),
  })
  return { ...inWindow, shop }
}

it("[RUNAPP-002|test|stays-where-it-is] keeps the focus while it says what it waits for", async () => {
  await withShop()
  const run = button("Run app")
  run?.focus()
  await press("Run app")
  expect(run?.textContent).toBe("Starting…")
  expect(run?.getAttribute("aria-disabled")).toBe("true")
  expect(document.activeElement).toBe(run)
  expect(host.querySelector("[role=status]")?.textContent).toBe("Starting the app")
  expect(button("Merge into main")?.disabled).toBe(false)
})

it("[RUNAPP-002|test|stays-where-it-is] says that it asks the agent", async () => {
  const { store } = await withShop(false)
  const heard: (string | null | undefined)[] = []
  const status = host.querySelector("[role=status]")
  const watch = new MutationObserver(() => heard.push(status?.textContent))
  if (status) watch.observe(status, { childList: true, subtree: true })
  await press("Run app")
  watch.disconnect()
  expect(heard).toContain("Asking the agent")
  expect(selectIsAsking(store.getState(), sessionId)).toBe(true)
})

it("[RUNAPP-004|test|forgotten-when-the-card-goes] opens nothing when the card is back", async () => {
  const { store, works, shop } = await withShop()
  await press("Run app")
  await works(1)
  expect(card()).toBeNull()
  shop.state = "answering"
  await works(null)
  expect(button("Open app")).toBeDefined()
  expect(selectLinkPreview(store.getState())).toBeNull()
})

const changedTurn = (turnId: string, files: number, others = 0): ChangedTurn => ({
  turnId,
  changed: { files, additions: files * 4, deletions: files },
  others,
  isWhole: true,
})

it("[TURNCARD-001|test|counts-the-latest-turn][TURNCARD-003|test|opens-that-turn] counts the latest turn, not the whole chat, and opens it", async () => {
  const { git, store, works } = await shown(notAdded)
  git.turns = [changedTurn("one", 2), changedTurn("two", 1)]
  await works(1)
  await works(null)
  const counted = host.querySelector<HTMLButtonElement>("[data-chat-work-files]")
  expect(counted?.textContent).toContain("1 file changed")
  expect(button("Merge into main")).toBeDefined()
  await act(async () => {
    counted?.click()
    await settle()
  })
  expect(store.getState().workspace.chatDetails.view).toMatchObject({
    kind: "changes",
    turnId: "two",
    mode: "diff",
    sidebarHidden: true,
  })
})

it("[TURNCARD-001|test|shared-folder][TURNCARD-001|test|others-are-counted-apart][TURNCARD-001|test|hidden-while-working] shows a card without merging in a shared folder", async () => {
  const { git, works } = await shown(null)
  git.turns = [changedTurn("one", 2, 2)]
  await works(1)
  expect(card()).toBeNull()
  await works(null)
  expect(card()?.textContent).toContain("2 files changed")
  expect(card()?.textContent).toContain("2 others")
  expect(host.querySelector(".work-card-acts")).toBeNull()
})

it("[TURNCARD-001|test|a-question-only-turn][TURNCARD-001|test|not-tracked] says when the count is an earlier turn's, and counts the chat when the latest was not tracked", async () => {
  const { git, works } = await shown(notAdded)
  git.turns = [changedTurn("one", 2), changedTurn("two", 0)]
  await works(1)
  await works(null)
  expect(card()?.textContent).toContain("2 files changed")
  expect(card()?.textContent).toContain("earlier turn")
  git.turns = [
    changedTurn("one", 2),
    { turnId: "two", changed: null, others: 0, isWhole: true },
  ]
  await works(1)
  await works(null)
  expect(card()?.textContent).toContain("3 files changed")
  expect(card()?.textContent).not.toContain("earlier turn")
})

it("[TURNCARD-001|test|not-listed-yet] counts no older turn while the latest is still being kept, and asks again", async () => {
  const { git, works } = await shown(null)
  git.turns = [changedTurn("one", 2)]
  git.latest = "two"
  git.isKeeping = true
  await works(1)
  withFakeTimeouts()
  await works(null)
  expect(card()).toBeNull()
  const second = () =>
    act(async () => {
      vi.advanceTimersByTime(1_000)
      await settle()
    })
  const warned = vi.spyOn(console, "warn").mockImplementation(() => {})
  git.isBroken = true
  await second()
  git.isBroken = false
  expect(warned).toHaveBeenCalled()
  warned.mockRestore()
  git.turns = [changedTurn("one", 2), changedTurn("two", 1)]
  git.isKeeping = false
  await second()
  expect(card()?.textContent).toContain("1 file changed")
  const settled = git.turnReads
  await second()
  expect(git.turnReads).toBe(settled)
})
