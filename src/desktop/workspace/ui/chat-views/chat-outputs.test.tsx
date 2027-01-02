// @vitest-environment jsdom
import { act, StrictMode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { HeldFilesProvider } from "../../../../conversation"
import { makeDesktopStore } from "../../../store"
import type { ArtifactSource } from "../../application/ports"
import { createQuestionFlights } from "../../application/question-flights"
import { firstArtifactChoices, type FileTabs } from "../../model/chat-details"
import type { FilePart } from "../../model/transcript"
import {
  fakeSource,
  keptFilter,
  roomyGrid,
  silentChatActs,
  testIndex,
} from "../../testing"
import { publishedKeys } from "../chrome/chat-context"
import { versionOfFile } from "../artifacts/use-artifact"
import { ChatOutputs, useOwnedReads } from "./chat-outputs"

let host: HTMLDivElement
let root: Root
let reads: ReturnType<typeof useOwnedReads>

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(() => host.remove())

function Probe({ tabs }: { tabs: FileTabs }) {
  reads = useOwnedReads(tabs)
  return null
}

const pending = () => {
  const signals: AbortSignal[] = []
  const start = (signal: AbortSignal) => {
    signals.push(signal)
    return new Promise<never>(() => {})
  }
  return { signals, start }
}

it("aborts a read once its file is neither open nor in front, and every read when the view goes", async () => {
  await act(async () => root.render(<Probe tabs={{ open: ["a", "b"], active: "a" }} />))
  const { signals, start } = pending()
  void reads.run("a", start)
  void reads.run("b", start)
  await act(async () => root.render(<Probe tabs={{ open: ["a"], active: "a" }} />))
  expect(signals.map((signal) => signal.aborted)).toEqual([false, true])
  await act(async () => root.unmount())
  await new Promise((resolve) => setTimeout(resolve))
  expect(signals.map((signal) => signal.aborted)).toEqual([true, true])
})

it("keeps its reads through a remount in strict mode", async () => {
  await act(async () =>
    root.render(
      <StrictMode>
        <Probe tabs={{ open: ["a"], active: "a" }} />
      </StrictMode>,
    ),
  )
  const { signals, start } = pending()
  void reads.run("a", start)
  await act(async () =>
    root.render(
      <StrictMode>
        <Probe tabs={{ open: ["a"], active: "a" }} />
      </StrictMode>,
    ),
  )
  await new Promise((resolve) => setTimeout(resolve))
  expect(signals[0]?.aborted).toBe(false)
  await act(async () => root.unmount())
})

it("aborts the earlier read of the same file when it is read again", async () => {
  await act(async () => root.render(<Probe tabs={{ open: ["a"], active: "a" }} />))
  const { signals, start } = pending()
  void reads.run("a", start)
  void reads.run("a", start)
  expect(signals.map((signal) => signal.aborted)).toEqual([true, false])
  await act(async () => root.unmount())
})

const pageFile = {
  kind: "file",
  artifactId: "mock",
  version: 1,
  name: "mock.html",
  digest: "d",
  mediaType: "text/html",
  size: 1,
} as unknown as FilePart

const openPage = async (
  read: () => Promise<Blob>,
  save: (bytes: Blob, name: string) => Promise<never>,
) => {
  const store = makeDesktopStore({
    workspace: fakeSource(testIndex()),
    now: () => 1000,
    newId: () => "id",
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    chatActs: silentChatActs,
    artifacts: {
      newest: async () => ({
        version: versionOfFile(pageFile),
        named: false,
        edits: [],
        change: 1,
        editable: true,
      }),
      comments: () => Promise.reject(new Error("not kept")),
    } as Partial<ArtifactSource> as ArtifactSource,
  })
  const held = store.getState()
  const transcripts = { a: { published: [pageFile], publishedTotal: 1 } }
  const state = {
    ...held,
    workspace: { ...held.workspace, transcripts },
  } as unknown as typeof held
  const key = publishedKeys([pageFile])[0]?.key ?? ""
  await act(async () =>
    root.render(
      <Provider store={{ ...store, getState: () => state }}>
        <HeldFilesProvider read={read} save={save}>
          <ChatOutputs
            sessionId="a"
            tabs={{ open: [key], active: key }}
            choices={firstArtifactChoices}
            frame={{
              onClose: () => {},
              sidebarHidden: false,
              onSidebarHiddenChange: () => {},
              sideChat: undefined,
              container: host,
            }}
          />
        </HeldFilesProvider>
      </Provider>,
    ),
  )
}

const savers = () =>
  [...document.querySelectorAll<HTMLElement>(".artifact-toolbar button")].filter(
    (button) => button.querySelector(".lucide-download, .lucide-share"),
  )

const openMenu = async () => {
  await act(async () => {
    savers()[0]?.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
    )
  })
  return [...document.querySelectorAll<HTMLElement>("[role=menuitem]")]
}

it("[ARTIFACT-025|test|one-button] offers one button that copies or saves an open page, and says there when a save failed", async () => {
  const save = vi.fn().mockRejectedValue(new Error("disk full"))
  await openPage(async () => new Blob(["<p>Mock</p>"]), save)
  await vi.waitFor(async () => {
    await act(async () => {})
    expect(savers()).toHaveLength(1)
  })
  const items = await vi.waitFor(async () => {
    const found = await openMenu()
    expect(found.map((item) => item.textContent)).toEqual(["Copy HTML", "Save as file…"])
    return found
  })
  await act(async () => items[1]?.click())
  await vi.waitFor(() =>
    expect(savers()[0]?.getAttribute("aria-label")).toBe("Not saved · Try again"),
  )
  expect(save).toHaveBeenCalledWith(expect.anything(), "mock.html")
  await act(async () => root.unmount())
})

it("[ARTIFACT-025|test|before-it-is-read] can save a page whose text is not read yet", async () => {
  await openPage(() => new Promise<Blob>(() => {}), vi.fn())
  await vi.waitFor(async () =>
    expect((await openMenu()).map((item) => item.textContent)).toEqual(["Save as file…"]),
  )
  await act(async () => root.unmount())
})
