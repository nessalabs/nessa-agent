// @vitest-environment jsdom
import { act, useEffect, useImperativeHandle, useState } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import * as Y from "yjs"
import { HeldFilesProvider } from "../../../../conversation"
import type {
  DocSessionListener,
  LiveDocHost,
  LiveDocs,
  SavedVersion,
} from "../../../live-docs/application/ports"
import { makeDesktopStore } from "../../../store"
import { createToasts, ToastsProvider } from "../../../toasts"
import { followWorkspace, loadWorkspace } from "../../adapters/store/commands"
import { inMemoryArtifacts } from "../../adapters/in-memory/in-memory-artifacts"
import { createQuestionFlights } from "../../application/question-flights"
import type { ArtifactDrafts } from "../../application/ports"
import type { DraftState } from "../../model/artifact-draft"
import type { ArtifactCommitOutcome } from "../../model/artifacts"
import { firstArtifactChoices, type ArtifactChoices } from "../../model/chat-details"
import type { FilePart } from "../../model/transcript"
import {
  fakeSource,
  keptFilter,
  roomyGrid,
  summary,
  testIndex,
  silentChatActs,
} from "../../testing"
import { ArtifactDocument } from "./artifact-document"

const editors = vi.hoisted(() => ({
  write: (_: string) => {},
  plainWrite: (_: string) => {},
  selected: undefined as { start: number; end: number } | undefined,
  domSpans: [] as { start: number; end: number }[],
}))

vi.mock("@nessa-ui/react/lazy/live-document-editor", () => ({
  LiveDocumentEditor: function Live({
    session,
    markdown,
    readOnly,
    onMarkdownChange,
    toolbarEnd,
    outlineWriter,
    ref,
  }: {
    session: { open: (listener: DocSessionListener) => { leave: () => void } }
    markdown: string
    readOnly: boolean
    onMarkdownChange: (text: string) => void
    toolbarEnd: React.ReactNode
    outlineWriter?: string
    ref: React.Ref<object>
  }) {
    const [text, setText] = useState(markdown)
    useImperativeHandle(ref, () => ({
      getMarkdown: () => text,
      getSelectionSource: () => editors.selected,
      getSourceDomRange: (span: { start: number; end: number }) => {
        editors.domSpans.push(span)
        return undefined
      },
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
      <div
        data-editor="live"
        data-read-only={readOnly}
        data-text={text}
        data-asks={toolbarEnd !== undefined}
        data-writer={outlineWriter}
      >
        Written here
      </div>
    )
  },
}))
vi.mock("@nessa-ui/react/lazy/document-editor", () => ({
  DocumentEditor: function Plain({
    readOnly,
    defaultMarkdown,
    toolbarEnd,
    ref,
  }: {
    readOnly: boolean
    defaultMarkdown: string
    toolbarEnd?: React.ReactNode
    ref: React.Ref<object>
  }) {
    const [text, setText] = useState(defaultMarkdown)
    editors.plainWrite = setText
    useImperativeHandle(ref, () => ({
      getMarkdown: () => text,
      replaceMarkdown: (next: string) => setText(next),
      getSelectionSource: () => editors.selected,
      getSourceDomRange: () => undefined,
    }))
    return (
      <div data-editor="plain" data-read-only={readOnly} data-text={text}>
        mine
        {toolbarEnd}
      </div>
    )
  },
}))

const key = { gatewayId: "local", sessionId: "local:chat", artifactId: "notes" }
const file: FilePart = {
  kind: "file",
  artifactId: "notes",
  version: 1,
  name: "notes.md",
  digest: "notes-1",
  mediaType: "text/markdown",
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
  editors.selected = undefined
  editors.domSpans.length = 0
  await act(async () => root.unmount())
  host.remove()
})

async function shown({
  draft,
  mode = "viewing",
  chat = key.sessionId,
  isAway = false,
  live = true,
  isRunning = false,
  isNewerHeldBack = false,
}: {
  draft?: DraftState
  mode?: ArtifactChoices["mode"]
  chat?: string | null
  isAway?: boolean
  live?: boolean
  isRunning?: boolean
  isNewerHeldBack?: boolean
} = {}) {
  const gateway = {
    listener: undefined as DocSessionListener | undefined,
    host: undefined as LiveDocHost | undefined,
    left: 0,
    saveVersion: async (): Promise<SavedVersion> => ({ refused: "away" }),
  }
  const named: object[] = []
  const liveDocs: LiveDocs = {
    keepName: async (of, about) => void named.push({ ...of, about }),
    kept: async () => [
      {
        gatewayId: key.gatewayId,
        artifactId: key.artifactId,
        about: {
          ...file,
          name: "Kept notes.md",
          recordedAtMs: 1,
          openedAt: 2,
          publisher: "agent",
        },
      },
    ],
    session: (_, host) => ({
      open: (listener) => {
        Object.assign(gateway, { listener, host })
        return {
          change: () => {},
          presence: () => {},
          saveVersion: () => gateway.saveVersion(),
          leave: () => (gateway.left += 1),
        }
      },
    }),
  }
  const held = {
    draft,
    commit: (): ArtifactCommitOutcome => ({
      kind: held.draft ? "unknown" : "unchanged",
    }),
  }
  const edited: {
    readonly base: { readonly version: number; readonly text: string }
    readonly text: string
  }[] = []
  const followers = new Set<() => void>()
  const drafts: ArtifactDrafts = {
    current: () => held.draft,
    loaded: () => true,
    follow: (_, listener) => {
      followers.add(listener)
      return () => followers.delete(listener)
    },
    edit: (_key, base, text) => {
      edited.push({ base: { version: base.version, text: base.text }, text })
    },
    settle: () => {},
    commit: async () => held.commit(),
    discard: async () => {},
  }
  const artifacts = inMemoryArtifacts({
    seeds: [{ sessionId: key.sessionId, file, text: words, comments: [] }],
    now: () => 0,
    digestOf: (id, version) => `${id}-${version}`,
  })
  let ids = 0
  if (isAway)
    vi.spyOn(artifacts, "newest").mockRejectedValue(new Error("This gateway is away"))
  const index = testIndex()
  const remove = () => act(async () => artifacts.unpublish(key))
  const workspace = fakeSource({
    ...index,
    sessions: [
      {
        ...summary(key.sessionId, "desktop", 1),
        ...(isRunning
          ? { running: true as const, runningSince: 600_000, runningSinceOnGateway: 0 }
          : {}),
      },
    ],
  })
  const store = makeDesktopStore({
    workspace,
    now: () => 0,
    newId: () => `id-${(ids += 1)}`,
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    chatActs: silentChatActs,
    artifacts,
    artifactChanges: artifacts,
    artifactDrafts: drafts,
    ...(live ? { liveDocs } : {}),
  })
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  const kept: string[] = []
  const toasts = createToasts({ now: () => 0, after: () => () => {} })
  function Window() {
    const [choices, setChoices] = useState<ArtifactChoices>({
      ...firstArtifactChoices,
      mode,
    })
    return (
      <ArtifactDocument
        artifact={key}
        chat={chat ?? undefined}
        file={isAway ? undefined : file}
        choices={choices}
        onChoices={(next) => setChoices((before) => ({ ...before, ...next }))}
      >
        {({ title, actions, body, leading, note }) => (
          <>
            <span data-title={title} />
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
          <HeldFilesProvider
            read={async (_, { digest }) => {
              if (isNewerHeldBack && digest !== file.digest)
                return new Promise<Blob>(() => {})
              return new Blob([
                digest === file.digest ? words : (artifacts.text("notes") ?? ""),
              ])
            }}
            save={async (bytes) => {
              kept.push(await bytes.text())
              return "saved"
            }}
          >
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
  return {
    artifacts,
    named,
    workspace,
    remove,
    gateway,
    held,
    edited,
    followers,
    kept,
    toasts,
    editor,
    press,
    tell,
    joins,
  }
}

async function chooseInShare(label: string) {
  const item = await vi.waitFor(async () => {
    const menu = host.querySelector('[data-artifact-action="share"]')
    await act(async () => {
      menu?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
    })
    const found = [...document.querySelectorAll<HTMLElement>("[role=menuitem]")].find(
      ({ textContent }) => textContent?.startsWith(label),
    )
    if (!found) throw new Error(`No "${label}" in the menu`)
    return found
  })
  await act(async () => item.click())
}

it("[LIVEUI-001|test|refused-first] goes back to drafts when the first join is refused", async () => {
  const { editor, press, gateway } = await shown()
  expect(editor()).toMatchObject({ editor: "live", readOnly: "true" })
  await act(async () => gateway.host?.notLive())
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

it("[LIVEUI-002|test|no-chat] is typed in without its chat, and offers no question to an agent there", async () => {
  const { editor, joins, press } = await shown({ chat: null })
  await joins()
  await press("edit")
  expect(editor()).toMatchObject({ editor: "live", readOnly: "false", asks: "false" })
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

it("[LIVEUI-001|test|a-draft-from-elsewhere] stays live when a draft of the same document appears", async () => {
  const { editor, gateway, held, followers, joins } = await shown()
  await joins()
  const { left } = gateway
  held.draft = draft
  await act(async () => followers.forEach((follow) => follow()))
  expect(editor()?.editor).toBe("live")
  expect(gateway.left).toBe(left)
})

it("[LIVEUI-003|test|saved-while-typing] keeps the editor when the draft is saved while someone types, until Done", async () => {
  const { editor, held, followers, press } = await shown({ draft, mode: "editing" })
  held.draft = undefined
  await act(async () => followers.forEach((follow) => follow()))
  expect(editor()).toMatchObject({ editor: "plain", readOnly: "false" })
  await press("edit")
  await vi.waitFor(() => expect(editor()?.editor).toBe("live"))
})

it("[LIVEUI-003|test|a-draft-first] finishes a draft on this device before it opens live", async () => {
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
  const seen = vi.fn()
  const lost = { id: "one", reason: "unreachable", words: "See you there" } as const
  void gateway.host?.notSaved(lost).then(seen)
  const [toast] = toasts.state().toasts
  expect(toast).toMatchObject({
    title: "Your last typing in One wasn’t saved",
    details: "See you there",
  })
  expect(toast?.body).toContain("See you there")
  await act(async () => {})
  expect(seen).not.toHaveBeenCalled()
  await act(async () => toasts.close(toast?.id ?? ""))
  expect(seen).toHaveBeenCalledOnce()
})

it("[LIVEUI-006|test|access-ends-while-opening] shows no text when access ends before the first join is read", async () => {
  const { editor, tell } = await shown()
  await tell((to) => to.ended("no_access"))
  expect(editor()).toBeUndefined()
  expect(host.textContent).toBe("You can’t open this document any more.")
})

it("[LIVEUI-001|test|newest-while-opening] shows a version that comes while the document opens", async () => {
  const { artifacts, editor, joins, gateway } = await shown()
  await act(async () => void artifacts.publish(key, "# New\n", "agent"))
  await vi.waitFor(() => expect(editor()?.text).toBe("# New\n"))
  await joins()
  const { left } = gateway
  await act(async () => void artifacts.publish(key, "# Newer\n", "agent"))
  await act(async () => {})
  expect(gateway.left).toBe(left)
})

it.each([
  ["access-ends", "no_access", "You can’t open this document any more."],
  ["deleted", "deleted", "This was deleted."],
] as const)(
  "[LIVEUI-006|test|%s] shows the reason and none of the text",
  async (_, reason, said) => {
    const { editor, joins, remove, tell } = await shown()
    await joins()
    await tell((to) => to.ended(reason))
    expect(editor()).toBeUndefined()
    expect(host.textContent).toBe(said)
    expect(host.querySelector("[data-artifact-action]")).toBeNull()
    await remove()
    expect(host.textContent).toBe("DeletedThis was deleted.")
    expect(host.querySelector("[data-artifact-action]")).toBeNull()
  },
)

it("[LIVEUI-005|test|a-refusal-that-passed] says nothing of an old save once the draft is gone", async () => {
  const { editor, held, followers, joins, press, tell } = await shown({ draft })
  await press("edit")
  expect(host.textContent).toContain("Not saved yet")
  held.draft = undefined
  await act(async () => followers.forEach((follow) => follow()))
  expect(editor()?.editor).toBe("live")
  await joins()
  await tell((to) => to.status("away"))
  expect(host.textContent).not.toContain("Not saved yet")
  expect(host.textContent).toContain("Reconnecting…")
})

it("[LIVEUI-007|test|outline-follows] lists the headings of the live text", async () => {
  const { joins } = await shown()
  await joins()
  await act(async () => editors.write("# One\n\n## Two\n\n## Three, just typed\n"))
  expect(host.querySelector(".artifact-outline-list")?.textContent).toBe(
    "OneTwoThree, just typed",
  )
})

it("[LIVEUI-007|test|copies-what-is-shown] saves the live text as a file, and the stored file when they are the same", async () => {
  const { artifacts, joins, kept } = await shown()
  await joins()
  const save = () => chooseInShare("Save as file")
  await act(async () => editors.write("# One, just typed\n"))
  await save()
  await vi.waitFor(() => expect(kept).toEqual(["# One, just typed\n"]))
  await act(async () => editors.write(words))
  await save()
  await vi.waitFor(() => expect(kept).toEqual(["# One, just typed\n", words]))
  await act(async () => void artifacts.publish(key, "# One, just typed\n", "agent"))
  await act(async () => editors.write("# One, just typed\n"))
  await save()
  await vi.waitFor(() => expect(kept).toHaveLength(3))
  expect(kept[2]).toBe("# One, just typed\n")
})

it("[LIVEUI-007|test|a-copy-that-failed] says that it couldn't copy until a copy works", async () => {
  const { joins, toasts } = await shown()
  await joins()
  const writeText = vi.fn().mockRejectedValueOnce(new Error("denied"))
  vi.stubGlobal("navigator", { ...navigator, clipboard: { writeText } })
  const copy = () => chooseInShare("Copy as Markdown")
  const told = () => toasts.state().toasts.map(({ title }) => title)
  await copy()
  await vi.waitFor(() => expect(told()).toEqual(["Couldn’t copy it"]))
  writeText.mockResolvedValue(undefined)
  await copy()
  await vi.waitFor(() => expect(told()).toEqual([]))
  expect(writeText).toHaveBeenLastCalledWith(words)
  vi.unstubAllGlobals()
})

const selectionActions = async () => {
  Range.prototype.getBoundingClientRect = () => new DOMRect(0, 0, 10, 10)
  const surface = host.querySelector("[data-editor]")
  if (surface) document.getSelection()?.selectAllChildren(surface)
  await act(async () => {
    surface?.dispatchEvent(new Event("pointerup", { bubbles: true }))
  })
  return [...host.querySelectorAll<HTMLElement>(".artifact-selection-actions button")]
}

async function startComment(text: string, passage: string, on: "Comment" | "Ask agent") {
  const start = text.indexOf(passage)
  editors.selected = { start, end: start + passage.length }
  await chooseAction(on)
}

async function chooseAction(on: "Comment" | "Ask agent") {
  const chosen = (await selectionActions()).find(({ textContent }) => textContent === on)
  if (!chosen) throw new Error(`No "${on}" on the selected text`)
  await act(async () => chosen.click())
}

const composer = () => {
  const field = host.querySelector<HTMLTextAreaElement>("[aria-label=Comment]")
  if (!field) throw new Error("No composer")
  return field
}

async function send(text: string) {
  const field = composer()
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")?.set?.call(
      field,
      text,
    )
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await act(async () => {
    field.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", metaKey: true, bubbles: true }),
    )
  })
}

const typed = `${words}\nJust typed here.\n`

it("[LIVEUI-007|test|comment-while-typing] comments on text that was just typed, about a version that has it", async () => {
  const { artifacts, joins, press, gateway, workspace } = await shown()
  await joins()
  await press("edit")
  await act(async () => editors.write(typed))
  const saveVersion = vi.fn(async () => ({
    version: artifacts.publish(key, typed, "person"),
  }))
  gateway.saveVersion = saveVersion
  await startComment(typed, "Just typed", "Ask agent")
  expect(saveVersion).not.toHaveBeenCalled()
  await send("Is this right?")
  expect(saveVersion).toHaveBeenCalledOnce()
  const { comments } = await artifacts.comments(key)
  expect(comments[0]).toMatchObject({ version: 2, anchor: { quote: "Just typed" } })
  await vi.waitFor(() =>
    expect(workspace.calls).toContainEqual([
      "send",
      expect.objectContaining({
        artifact: expect.objectContaining({ version: 2, quote: "Just typed" }),
      }),
    ]),
  )
})

it("[LIVEUI-007|test|comment-while-typing] saves no version for a passage that the saved one has", async () => {
  const { artifacts, joins, press, gateway } = await shown()
  await joins()
  await press("edit")
  await act(async () => editors.write(typed))
  gateway.saveVersion = vi.fn(gateway.saveVersion)
  await startComment(typed, "One", "Comment")
  await send("Good title")
  expect(gateway.saveVersion).not.toHaveBeenCalled()
  const { comments } = await artifacts.comments(key)
  expect(comments[0]).toMatchObject({ version: 1, anchor: { quote: "One" } })
})

it.each([
  ["as it was", draft.text],
  ["with other words beside it", draft.text.replace("mine", "mine, and more")],
])(
  "[LIVEUI-007|test|comment-while-typing] comments on text of a draft, about the version that the draft becomes, %s",
  async (_how, becomes) => {
    const { artifacts, held } = await shown({ draft, mode: "editing" })
    held.commit = () => ({
      kind: "committed",
      version: artifacts.publish(key, becomes, "person"),
    })
    await startComment(draft.text, "mine", "Comment")
    editors.selected = undefined
    await send("Yours?")
    await vi.waitFor(async () => {
      const [comment] = (await artifacts.comments(key)).comments
      expect(comment).toMatchObject({ version: 2, anchor: { quote: "mine" } })
      const { prefix = "", quote = "", suffix = "" } = comment?.anchor ?? {}
      expect(becomes).toContain(prefix + quote + suffix)
    })
  },
)

it.each([
  ["read_only", "This text isn’t saved yet. Try again in a few minutes."],
  ["full", "This document has as many versions as it can hold."],
  ["away", "Not sent. Try again."],
] as const)(
  "[LIVEUI-007|test|comment-not-sent] keeps the words of a comment when no version could be saved (%s)",
  async (refused, said) => {
    const { artifacts, joins, press, gateway } = await shown()
    await joins()
    await press("edit")
    await act(async () => editors.write(typed))
    gateway.saveVersion = async () => ({ refused })
    await startComment(typed, "Just typed", "Comment")
    await send("Is this right?")
    expect(host.textContent).toContain(said)
    expect(composer().value).toBe("Is this right?")
    expect((await artifacts.comments(key)).comments).toEqual([])
  },
)

it("[LIVEUI-007|test|comment-not-sent] saves no version when the passage changed before the comment was sent", async () => {
  const { joins, press, gateway } = await shown()
  await joins()
  await press("edit")
  await act(async () => editors.write(typed))
  gateway.saveVersion = vi.fn(gateway.saveVersion)
  await startComment(typed, "Just typed", "Comment")
  await act(async () => editors.write(`${words}\nGone.\n`))
  await send("Is this right?")
  expect(host.textContent).toContain("The text you selected has changed.")
  expect(composer().value).toBe("Is this right?")
  expect(gateway.saveVersion).not.toHaveBeenCalled()
})

it("[LIVEUI-007|test|comment-not-sent] sends nothing about a passage of a draft that stands there twice", async () => {
  const text = `${words}mine and mine\n`
  const { artifacts } = await shown({ draft: { ...draft, text }, mode: "editing" })
  editors.selected = undefined
  await chooseAction("Comment")
  await send("Which one?")
  expect(host.textContent).toContain(
    "Nessa can’t tell which part of the document you mean.",
  )
  expect((await artifacts.comments(key)).comments).toEqual([])
})

it("[LIVEUI-007|test|comment-while-typing] finds the passage in the version that was saved, when the text around it changed meanwhile", async () => {
  const { artifacts, joins, press, gateway } = await shown()
  await joins()
  await press("edit")
  await act(async () => editors.write(typed))
  const later = `${words}\nJust typed, and more.\n`
  gateway.saveVersion = async () => ({
    version: artifacts.publish(key, later, "person"),
  })
  await startComment(typed, "Just typed", "Comment")
  await send("Is this right?")
  await vi.waitFor(async () =>
    expect((await artifacts.comments(key)).comments).toMatchObject([
      {
        version: 2,
        anchor: { quote: "Just typed", suffix: expect.stringContaining(", and more.") },
      },
    ]),
  )
})

it("[LIVEUI-007|test|comment-while-typing] asks about a whole document that has typing no version holds", async () => {
  const { artifacts } = await shown({ draft, mode: "editing" })
  const ask = [...host.querySelectorAll("button")].find(
    ({ textContent }) => textContent === "Ask agent",
  )
  if (!ask) throw new Error("No way to ask")
  await act(async () => ask.click())
  await send("What is missing?")
  expect(host.textContent).not.toContain("Nessa can’t tell which part")
  expect((await artifacts.comments(key)).comments).toMatchObject([
    { version: 1, text: "What is missing?" },
  ])
})

it.each([
  ["the document is closed", async () => act(async () => root.render(null))],
  [
    "its comments are closed and opened again",
    async (press: (tool: string) => Promise<void>) => {
      await press("comments")
      await press("comments")
      expect(composer().value).toBe("")
    },
  ],
])(
  "[LIVEUI-007|test|comment-not-sent] tells the words of a comment that was not sent once %s",
  async (_when, leave) => {
    const { joins, press, gateway, toasts } = await shown()
    await joins()
    await press("edit")
    await act(async () => editors.write(typed))
    let answer = (_: SavedVersion) => {}
    gateway.saveVersion = () => new Promise((resolve) => (answer = resolve))
    await startComment(typed, "Just typed", "Comment")
    await send("Is this right?")
    await leave(press)
    expect(toasts.state().toasts).toEqual([])
    await act(async () => answer({ refused: "away" }))
    expect(toasts.state().toasts[0]).toMatchObject({
      title: "Your comment on One wasn’t sent",
      details: "Is this right?",
    })
  },
)

it.each([
  ["sent", { version: 2 } as SavedVersion],
  ["refused", { refused: "away" } as SavedVersion],
])(
  "[LIVEUI-007|test|comment-not-sent] keeps a second comment started while the first one is %s",
  async (_how, saved) => {
    const { artifacts, joins, press, gateway, toasts } = await shown()
    await joins()
    await press("edit")
    await act(async () => editors.write(typed))
    let answer = (_: SavedVersion) => {}
    gateway.saveVersion = () => new Promise((resolve) => (answer = resolve))
    await startComment(typed, "Just typed", "Comment")
    await send("First")
    await startComment(typed, "Two", "Comment")
    await act(async () => {
      artifacts.publish(key, typed, "person")
      answer(saved)
    })
    expect(composer().value).toBe("")
    expect(toasts.state().toasts.map(({ details }) => details)).toEqual(
      "refused" in saved ? ["First"] : [],
    )
    await vi.waitFor(() => expect(host.textContent).not.toContain("Sending"))
    gateway.saveVersion = async () => ({ version: 2 })
    await send("Second")
    await vi.waitFor(async () =>
      expect((await artifacts.comments(key)).comments).toContainEqual(
        expect.objectContaining({
          text: "Second",
          anchor: expect.objectContaining({ quote: "Two" }),
        }),
      ),
    )
  },
)

it("[LIVEUI-007|test|comment-not-sent] takes back what it said once another passage is selected", async () => {
  const { joins, press } = await shown()
  await joins()
  await press("edit")
  await act(async () => editors.write(typed))
  await startComment(typed, "Just typed", "Comment")
  await act(async () => editors.write(`${words}\nOther.\n`))
  await send("Is this right?")
  expect(host.textContent).toContain("The text you selected has changed.")
  await startComment(`${words}\nOther.\n`, "Other", "Comment")
  expect(host.textContent).not.toContain("The text you selected has changed.")
  expect(composer().value).toBe("Is this right?")
})

it("[LIVEUI-007|test|the-version-it-was-started-on] sends a comment and its question about the version that was selected", async () => {
  const { artifacts, joins, workspace } = await shown()
  await joins()
  await startComment(words, "Two", "Ask agent")
  await act(async () => void artifacts.publish(key, `${words}more\n`, "agent"))
  await send("Is this right?")
  const { comments } = await artifacts.comments(key)
  expect(comments[0]).toMatchObject({ version: 1, anchor: { quote: "Two" } })
  await vi.waitFor(() =>
    expect(workspace.calls).toContainEqual([
      "send",
      expect.objectContaining({
        artifact: expect.objectContaining({ version: 1, quote: "Two" }),
      }),
    ]),
  )
})

const title = () => host.querySelector<HTMLElement>("[data-title]")?.dataset.title

it("[LIVEUI-008|test|as-it-is-typed] is titled by the first line on screen, before any version is saved", async () => {
  const { joins, press, named } = await shown()
  await joins()
  await press("edit")
  expect(title()).toBe("One")
  await act(async () => editors.write("Encryption test\n\n# One\n"))
  expect(title()).toBe("Encryption test")
  expect(named.at(-1)).toMatchObject({ about: { title: "Encryption test" } })
  await act(async () => editors.write("\n"))
  expect(title()).toBe("Notes")
})

it("[LIVEUI-008|test|a-given-name] keeps the name someone gave it over what is typed", async () => {
  const { artifacts, joins, press } = await shown()
  await joins()
  await act(async () => {
    artifacts.rename(key, "notes.md", "Roadmap.md")
    artifacts.publish(key, "# Two\n", "agent")
  })
  await press("edit")
  await act(async () => editors.write("Encryption test\n"))
  expect(title()).toBe("Roadmap")
})

it("[DOCAWAY-005|test|listed-while-away] keeps a document's name once it is open together with its gateway", async () => {
  const { named, joins, tell } = await shown()
  expect(named).toEqual([])
  await joins()
  expect(named).toEqual([
    {
      gatewayId: "local",
      artifactId: "notes",
      about: {
        name: "notes.md",
        title: "One",
        mediaType: "text/markdown",
        size: words.length,
        version: 1,
        digest: "notes-1",
        recordedAtMs: expect.any(Number),
        publisher: "agent",
        conversationId: "local:chat",
      },
    },
  ])
  await tell((to) => to.status("away"))
  expect(named).toHaveLength(1)
})

it("[DOCAWAY-001|test|opened-while-away] opens under its kept name while its gateway is away, and is typed in", async () => {
  const { named, editor, joins, press, tell } = await shown({ isAway: true })
  await joins()
  await tell((to) => to.status("away"))
  expect(host.querySelector<HTMLElement>("[data-title]")?.dataset.title).toBe(
    "Kept notes",
  )
  expect(host.textContent).toContain("Reconnecting…")
  await press("edit")
  expect(editor()).toMatchObject({ editor: "live", readOnly: "false" })
  expect(named).toEqual([])
})

it.each([
  [key.sessionId, 1],
  ["local:not-listed", 0],
])(
  "[DOCAWAY-001|test|opened-while-away] offers to ask the agent only in a chat that is listed (%s)",
  async (chat, asks) => {
    const { press } = await shown({ chat })
    await press("comments")
    expect(host.querySelectorAll(".artifact-ask-chip")).toHaveLength(asks)
  },
)

it("[ARTIFACT-006|test|flush-keeps-frozen-base] commits against the editor's frozen v1 base when an agent publishes v2 before debounce flushes", async () => {
  const { artifacts, edited, press } = await shown({ live: false, mode: "editing" })
  await act(async () => void artifacts.publish(key, "# One, agent\n\nTwo\n", "agent"))
  await act(async () => {})
  await act(async () => editors.plainWrite("# One\n\nTwo mine\n"))
  await press("edit")
  expect(edited).toEqual([
    {
      base: { version: 1, text: words },
      text: "# One\n\nTwo mine\n",
    },
  ])
})

it("[ARTIFACT-006|test|merge-retry-does-not-overwrite] does not overwrite a merged draft with stale editor text during the post-merge retry", async () => {
  const { artifacts, held, followers, edited, press } = await shown({
    live: false,
    mode: "editing",
  })
  await act(async () => void artifacts.publish(key, "# One, agent\n\nTwo\n", "agent"))
  await act(async () => {})
  await act(async () => editors.plainWrite("# One\n\nTwo mine\n"))
  let commits = 0
  held.commit = () => {
    commits += 1
    if (commits === 1) {
      held.draft = {
        key,
        mimeType: file.mediaType,
        baseVersion: 2,
        baseText: "# One, agent\n\nTwo\n",
        text: "# One, agent\n\nTwo mine\n",
        kept: [],
        merge: undefined,
        phase: "editing",
        sent: undefined,
        refusal: undefined,
        unsaved: false,
      }
      followers.forEach((listener) => listener())
      return { kind: "merged" }
    }
    return { kind: "committed", version: 3 }
  }
  await press("edit")
  expect(commits).toBe(2)
  expect(edited).toEqual([
    {
      base: { version: 1, text: words },
      text: "# One\n\nTwo mine\n",
    },
  ])
})

it("[OUTLINE-003|test|no-turn-running] names no writer when the chat is at rest", async () => {
  const { editor, joins } = await shown()
  await joins()
  expect(editor()?.editor).toBe("live")
  expect(editor()?.writer).toBeUndefined()
})

it("[OUTLINE-003|test|turn-running] names the agent whose turn wrote the newest version, whatever the window's clock says", async () => {
  const { editor, joins } = await shown({ isRunning: true })
  await joins()
  expect(editor()?.writer).toBe("Claude")
})

it("[OUTLINE-003|test|newer-version-still-loading] stops naming the agent when a person's version arrives, before its text does", async () => {
  const { editor, joins, artifacts } = await shown({
    isRunning: true,
    isNewerHeldBack: true,
  })
  await joins()
  expect(editor()?.writer).toBe("Claude")
  await act(async () => void artifacts.publish(key, "# Mine\n", "person"))
  expect(editor()?.editor).toBe("live")
  expect(editor()?.writer).toBeUndefined()
})

it("keeps the non-live editor mounted and preserves scroll position across Edit and Done toggles", async () => {
  const { artifacts, press } = await shown({ live: false, mode: "viewing" })
  const scroller = host.querySelector<HTMLDivElement>(".artifact-markdown")
  const editorBefore = host.querySelector<HTMLElement>("[data-editor='plain']")
  if (!scroller || !editorBefore) throw new Error("expected scroller and plain editor")
  expect(editorBefore.dataset.readOnly).toBe("true")

  scroller.scrollTop = 320
  await press("edit")
  expect(host.querySelector(".artifact-markdown")).toBe(scroller)
  expect(host.querySelector("[data-editor='plain']")).toBe(editorBefore)
  expect(editorBefore.dataset.readOnly).toBe("false")
  expect(scroller.scrollTop).toBe(320)

  await press("edit")
  expect(host.querySelector(".artifact-markdown")).toBe(scroller)
  expect(host.querySelector("[data-editor='plain']")).toBe(editorBefore)
  expect(editorBefore.dataset.readOnly).toBe("true")
  expect(scroller.scrollTop).toBe(320)

  await act(async () => void artifacts.publish(key, "# Updated by agent\n", "agent"))
  await act(async () => {})
  expect(host.querySelector("[data-editor='plain']")).toBe(editorBefore)
  expect(editorBefore.dataset.text).toBe("# Updated by agent\n")
})

it("repositions SelectionActions on scroll and DOM mutations and dismisses when scrolled out of view", async () => {
  const scheduled: FrameRequestCallback[] = []
  const raf = vi.spyOn(window, "requestAnimationFrame").mockImplementation((cb) => {
    scheduled.push(cb)
    return scheduled.length
  })
  const caf = vi.spyOn(window, "cancelAnimationFrame").mockImplementation(() => {})
  try {
    await shown({ live: false, mode: "viewing" })
    const scroller = host.querySelector<HTMLDivElement>(".artifact-markdown")
    const editorEl = host.querySelector<HTMLElement>("[data-editor='plain']")
    if (!scroller || !editorEl?.firstChild)
      throw new Error("expected scroller and editor text")

    let rangeTop = 180
    let rangeBottom = 200
    vi.spyOn(scroller, "getBoundingClientRect").mockImplementation(
      () => new DOMRect(0, 100, 600, 300),
    )
    const range = document.createRange()
    range.selectNodeContents(editorEl.firstChild)
    vi.spyOn(range, "getBoundingClientRect").mockImplementation(
      () => new DOMRect(120, rangeTop, 80, rangeBottom - rangeTop),
    )
    const selection = window.getSelection()
    if (!selection) throw new Error("expected selection")
    selection.removeAllRanges()
    selection.addRange(range)

    await act(async () => {
      document.dispatchEvent(new Event("pointerup", { bubbles: true }))
    })
    const pill = () => host.querySelector<HTMLElement>(".artifact-selection-actions")
    expect(pill()?.style.top).toBe("80px")

    rangeTop = 130
    rangeBottom = 150
    scroller.scrollTop = 50
    await act(async () => {
      scroller.dispatchEvent(new Event("scroll"))
      scheduled.splice(0).forEach((cb) => cb(0))
    })
    expect(pill()?.dataset.below).toBe("true")
    expect(pill()?.style.top).toBe("100px")

    rangeTop = 220
    rangeBottom = 240
    await act(async () => {
      const marker = document.createElement("span")
      marker.textContent = "remote"
      editorEl.append(marker)
      await Promise.resolve()
      scheduled.splice(0).forEach((cb) => cb(0))
    })
    expect(pill()?.dataset.below).toBeUndefined()
    expect(pill()?.style.top).toBe("170px")

    rangeTop = 60
    rangeBottom = 80
    await act(async () => {
      scroller.dispatchEvent(new Event("scroll"))
      scheduled.splice(0).forEach((cb) => cb(0))
    })
    expect(pill()).toBeNull()
  } finally {
    window.getSelection()?.removeAllRanges()
    raf.mockRestore()
    caf.mockRestore()
  }
})

it("encodes Yjs RelativePosition anchors on live comments and resolves highlights across concurrent edits with plain-text fallback", async () => {
  const highlights = new Map<string, unknown>()
  const hadCss = "CSS" in globalThis
  const previousCss = globalThis.CSS
  const previousHighlight = (globalThis as { Highlight?: unknown }).Highlight
  class FakeHighlight {
    readonly ranges: Range[]
    constructor(...ranges: Range[]) {
      this.ranges = ranges
    }
  }
  Object.defineProperty(globalThis, "Highlight", {
    configurable: true,
    value: FakeHighlight,
  })
  Object.defineProperty(globalThis, "CSS", {
    configurable: true,
    value: { highlights },
  })
  try {
    const { artifacts, gateway } = await shown()
    const liveDoc = new Y.Doc()
    liveDoc.getText("markdown").insert(0, words)
    await act(async () => {
      gateway.listener?.joined({
        update: Y.encodeStateAsUpdate(liveDoc),
        writer: 1,
        canWrite: true,
        startOver: true,
      })
      gateway.listener?.status("together")
    })

    await startComment(words, "Two", "Comment")
    await send("Check heading")
    await vi.waitFor(async () => {
      const { comments } = await artifacts.comments(key)
      expect(comments).toHaveLength(1)
    })
    const { comments } = await artifacts.comments(key)
    const savedAnchor = comments[0]?.anchor
    expect(savedAnchor?.quote).toBe("Two")
    expect(savedAnchor?.startRelpos).toMatch(/^[A-Za-z0-9+/]+={0,2}$/)
    expect(savedAnchor?.endRelpos).toMatch(/^[A-Za-z0-9+/]+={0,2}$/)

    const prefix = "# Intro\n\n"
    const shifted = new Y.Doc()
    Y.applyUpdate(shifted, Y.encodeStateAsUpdate(liveDoc))
    const delta = new Promise<Uint8Array>((resolve) => {
      shifted.once("update", (update: Uint8Array) => resolve(update))
    })
    shifted.getText("markdown").insert(0, prefix)
    const update = await delta
    editors.domSpans.length = 0
    await act(async () => {
      gateway.listener?.changed(update)
      editors.write(`${prefix}${words}`)
    })
    const expectedStart = `${prefix}# One\n\n## `.length
    expect(editors.domSpans).toContainEqual({
      start: expectedStart,
      end: expectedStart + "Two".length,
    })

    editors.domSpans.length = 0
    await act(async () => {
      await artifacts.comment(key, "fallback-req", {
        version: 1,
        anchor: {
          quote: "One",
          prefix: "# ",
          suffix: "\n\n## Two\n",
          startRelpos: "!!!not-base64!!!",
          endRelpos: "!!!not-base64!!!",
        },
        text: "Fallback comment",
      })
    })
    await vi.waitFor(() => {
      const expectedFallback = `${prefix}# `.length
      expect(editors.domSpans).toContainEqual({
        start: expectedFallback,
        end: expectedFallback + "One".length,
      })
    })
  } finally {
    if (hadCss)
      Object.defineProperty(globalThis, "CSS", { configurable: true, value: previousCss })
    else Reflect.deleteProperty(globalThis, "CSS")
    if (previousHighlight !== undefined)
      Object.defineProperty(globalThis, "Highlight", {
        configurable: true,
        value: previousHighlight,
      })
    else Reflect.deleteProperty(globalThis, "Highlight")
  }
})

it("repaints pre-existing relpos-anchored comments when live mirror hydrates", async () => {
  const highlights = new Map<string, unknown>()
  const hadCss = "CSS" in globalThis
  const previousCss = globalThis.CSS
  const previousHighlight = (globalThis as { Highlight?: unknown }).Highlight
  class FakeHighlight {
    readonly ranges: Range[]
    constructor(...ranges: Range[]) {
      this.ranges = ranges
    }
  }
  Object.defineProperty(globalThis, "Highlight", {
    configurable: true,
    value: FakeHighlight,
  })
  Object.defineProperty(globalThis, "CSS", {
    configurable: true,
    value: { highlights },
  })
  try {
    const seedDoc = new Y.Doc()
    const seedText = seedDoc.getText("markdown")
    seedText.insert(0, words)
    const { encodeByteSpanAnchor } =
      await import("../../../live-docs/adapters/yjs/relative-anchors")
    const { toBase64 } = await import("@nessa/client/internal")
    const twoStart = words.indexOf("Two")
    const rel = encodeByteSpanAnchor(seedText, {
      start: twoStart,
      end: twoStart + "Two".length,
    })
    expect(rel).toBeDefined()
    if (!rel) return

    const { artifacts, gateway } = await shown()
    await act(async () => {
      await artifacts.comment(key, "pre-existing-relpos", {
        version: 1,
        anchor: {
          quote: "MismatchedQuoteThatCannotMatchPlainText",
          prefix: "none",
          suffix: "none",
          startRelpos: toBase64(rel.startRelPos),
          endRelpos: toBase64(rel.endRelPos),
        },
        text: "Anchored only by relpos",
      })
    })
    editors.domSpans.length = 0
    await act(async () => {
      gateway.listener?.joined({
        update: Y.encodeStateAsUpdate(seedDoc),
        writer: 1,
        canWrite: true,
        startOver: true,
      })
      gateway.listener?.status("together")
    })
    await vi.waitFor(() => {
      expect(editors.domSpans).toContainEqual({
        start: twoStart,
        end: twoStart + "Two".length,
      })
    })
  } finally {
    if (hadCss)
      Object.defineProperty(globalThis, "CSS", { configurable: true, value: previousCss })
    else Reflect.deleteProperty(globalThis, "CSS")
    if (previousHighlight !== undefined)
      Object.defineProperty(globalThis, "Highlight", {
        configurable: true,
        value: previousHighlight,
      })
    else Reflect.deleteProperty(globalThis, "Highlight")
  }
})
