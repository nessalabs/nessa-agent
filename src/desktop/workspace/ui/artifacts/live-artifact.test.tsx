// @vitest-environment jsdom
import { act, useEffect, useImperativeHandle, useState } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { HeldFilesProvider } from "../../../../conversation"
import type { DocSessionListener, LiveDocs } from "../../../live-docs/application/ports"
import type { NotSaved } from "../../../live-docs"
import { makeDesktopStore } from "../../../store"
import { createToasts, ToastsProvider } from "../../../toasts"
import { inMemoryArtifacts } from "../../adapters/in-memory/in-memory-artifacts"
import { createQuestionFlights } from "../../application/question-flights"
import type { ArtifactDrafts } from "../../application/ports"
import type { DraftState } from "../../model/artifact-draft"
import { firstArtifactChoices, type ArtifactChoices } from "../../model/chat-details"
import type { FilePart } from "../../model/transcript"
import { fakeSource, keptFilter, roomyGrid } from "../../testing"
import { ArtifactDocument } from "./artifact-document"

const editors = vi.hoisted(() => ({ write: (_: string) => {} }))

vi.mock("@nessa-ui/react/lazy/live-document-editor", () => ({
  LiveDocumentEditor: function Live({
    session,
    markdown,
    readOnly,
    onMarkdownChange,
    ref,
  }: {
    session: { open: (listener: DocSessionListener) => { leave: () => void } }
    markdown: string
    readOnly: boolean
    onMarkdownChange: (text: string) => void
    ref: React.Ref<object>
  }) {
    const [text, setText] = useState(markdown)
    useImperativeHandle(ref, () => ({
      getMarkdown: () => text,
      getSelectionSource: () => undefined,
      getSourceDomRange: () => undefined,
    }))
    editors.write = (next) => {
      setText(next)
      onMarkdownChange(next)
    }
    useEffect(() => {
      const connection = session.open({
        have: () => undefined,
        joined: () => {},
        changed: () => {},
        people: () => {},
        access: () => {},
        status: () => {},
        ended: () => {},
      })
      return () => connection.leave()
    }, [session])
    return (
      <div data-editor="live" data-read-only={readOnly}>
        Written here
      </div>
    )
  },
}))
vi.mock("@nessa-ui/react/lazy/document-editor", () => ({
  DocumentEditor: ({ readOnly }: { readOnly: boolean }) => (
    <div data-editor="plain" data-read-only={readOnly} />
  ),
}))

const key = { sessionId: "local:chat", artifactId: "notes" }
const file: FilePart = {
  kind: "file",
  artifactId: "notes",
  version: 1,
  name: "notes.md",
  digest: "notes-1",
  mimeType: "text/markdown",
  size: 9,
}
const words = "# One\n\n## Two\n"

let host: HTMLDivElement
let root: Root

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

async function shown({ draft }: { draft?: DraftState } = {}) {
  const gateway = {
    listener: undefined as DocSessionListener | undefined,
    notSaved: (_: NotSaved) => {},
    left: 0,
  }
  const liveDocs: LiveDocs = {
    session: (_, notSaved) => ({
      open: (listener) => {
        Object.assign(gateway, { listener, notSaved })
        return { change: () => {}, presence: () => {}, leave: () => (gateway.left += 1) }
      },
    }),
  }
  const held = { draft }
  const followers = new Set<() => void>()
  const drafts: ArtifactDrafts = {
    current: () => held.draft,
    loaded: () => true,
    follow: (_, listener) => {
      followers.add(listener)
      return () => followers.delete(listener)
    },
    edit: () => {},
    settle: () => {},
    commit: async () => ({ kind: "unchanged" }),
    discard: async () => {},
  }
  const artifacts = inMemoryArtifacts({
    seeds: [{ sessionId: key.sessionId, file, text: words, comments: [] }],
    now: () => 0,
    digestOf: (id, version) => `${id}-${version}`,
  })
  const store = makeDesktopStore({
    workspace: fakeSource(),
    now: () => 0,
    newId: () => "id",
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    artifacts,
    artifactChanges: artifacts,
    artifactDrafts: drafts,
    liveDocs,
  })
  const toasts = createToasts({ now: () => 0, after: () => () => {} })
  function Window() {
    const [choices, setChoices] = useState<ArtifactChoices>(firstArtifactChoices)
    return (
      <ArtifactDocument
        {...key}
        file={file}
        choices={choices}
        onChoices={(next) => setChoices((before) => ({ ...before, ...next }))}
      >
        {({ actions, body, leading, note }) => (
          <>
            {leading}
            {note}
            {actions}
            {body}
          </>
        )}
      </ArtifactDocument>
    )
  }
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ToastsProvider toasts={toasts}>
          <HeldFilesProvider read={async () => new Blob([words])}>
            <Window />
          </HeldFilesProvider>
        </ToastsProvider>
      </Provider>,
    ),
  )
  await act(async () => {})
  const editor = () => host.querySelector<HTMLElement>("[data-editor]")?.dataset
  const press = (action: string) =>
    act(async () =>
      host.querySelector<HTMLElement>(`[data-artifact-action="${action}"]`)?.click(),
    )
  const tell = (run: (listener: DocSessionListener) => void) =>
    act(async () => {
      if (!gateway.listener) throw new Error("The document was not opened live")
      run(gateway.listener)
    })
  const joins = (canWrite = true) =>
    tell((to) =>
      to.joined({ writer: 1, canWrite, startOver: false, update: new Uint8Array() }),
    )
  return { gateway, held, followers, toasts, editor, press, tell, joins }
}

it("[LIVEUI-001|test|refused-first] goes back to drafts when the first join is refused", async () => {
  const { editor, tell, press, gateway } = await shown()
  expect(editor()).toMatchObject({ editor: "live", readOnly: "true" })
  await tell((to) => to.ended("failed"))
  expect(editor()?.editor).toBe("plain")
  expect(gateway.left).toBe(1)
  await press("edit")
  expect(editor()).toMatchObject({ editor: "plain", readOnly: "false" })
})

it("[LIVEUI-002|test|read-only] offers no Edit to someone who may only read, and takes it back when that changes", async () => {
  const { editor, joins, press, tell } = await shown()
  await joins()
  await press("edit")
  expect(editor()).toMatchObject({ editor: "live", readOnly: "false" })
  await tell((to) => to.access(false))
  expect(editor()?.readOnly).toBe("true")
  expect(host.querySelector('[data-artifact-action="edit"]')).toBeNull()
  await tell((to) => to.access(true))
  expect(editor()?.readOnly).toBe("false")
})

it("[LIVEUI-002|test|typing-while-away] stays open for typing while the connection is lost", async () => {
  const { editor, joins, press, tell } = await shown()
  await joins()
  await press("edit")
  await tell((to) => to.status("away"))
  expect(editor()?.readOnly).toBe("false")
  expect(host.textContent).toContain("Reconnecting…")
  await tell((to) => to.status("together"))
  expect(host.textContent).not.toContain("Reconnecting…")
})

it("[LIVEUI-003|test|a-draft-first] finishes a draft on this device before it opens live", async () => {
  const draft: DraftState = {
    key,
    mimeType: "text/markdown",
    baseVersion: 1,
    baseText: words,
    text: `${words}mine\n`,
    kept: [],
    merge: undefined,
    phase: "editing",
    sent: undefined,
    refusal: undefined,
    unsaved: false,
  }
  const { editor, gateway, held, followers } = await shown({ draft })
  expect(editor()?.editor).toBe("plain")
  expect(gateway.listener).toBeUndefined()
  held.draft = undefined
  await act(async () => followers.forEach((follow) => follow()))
  expect(editor()?.editor).toBe("live")
})

it("[LIVEUI-005|test|told-after-closing] says that typing was not saved, also once the document is closed", async () => {
  const { gateway, joins, toasts } = await shown()
  await joins()
  await act(async () => root.render(null))
  expect(gateway.left).toBe(1)
  gateway.notSaved("unreachable")
  expect(toasts.state().toasts).toMatchObject([
    { title: "Your last typing in Notes wasn’t saved" },
  ])
})

it.each([
  ["access-ends", "no_access", "You can’t open this document any more."],
  ["deleted", "deleted", "This was deleted."],
] as const)(
  "[LIVEUI-006|test|%s] shows the reason and none of the text",
  async (_, reason, said) => {
    const { editor, joins, tell } = await shown()
    await joins()
    await tell((to) => to.ended(reason))
    expect(editor()).toBeUndefined()
    expect(host.textContent).toBe(said)
    expect(host.querySelector("[data-artifact-action]")).toBeNull()
  },
)

it("[LIVEUI-007|test|outline-follows] lists the headings of the live text", async () => {
  const { joins } = await shown()
  await joins()
  await act(async () => editors.write("# One\n\n## Two\n\n## Three, just typed\n"))
  expect(host.querySelector(".artifact-outline-list")?.textContent).toBe(
    "OneTwoThree, just typed",
  )
})

it("[LIVEUI-007|test|comment-on-the-saved-text] offers a comment on a passage only while the text is the saved version", async () => {
  const { joins } = await shown()
  await joins()
  Range.prototype.getBoundingClientRect = () => new DOMRect(0, 0, 10, 10)
  const offered = async () => {
    const editor = host.querySelector("[data-editor]")
    if (editor) document.getSelection()?.selectAllChildren(editor)
    await act(async () => {
      editor?.dispatchEvent(new Event("pointerup", { bubbles: true }))
    })
    return host.querySelector(".artifact-selection-actions") !== null
  }
  expect(await offered()).toBe(true)
  await act(async () => editors.write(`${words}more\n`))
  expect(await offered()).toBe(false)
  await act(async () => editors.write(words))
  expect(await offered()).toBe(true)
})
