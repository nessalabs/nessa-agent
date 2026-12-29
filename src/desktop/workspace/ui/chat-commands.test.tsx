// @vitest-environment jsdom
import { act, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { isMac } from "../../adapters/platform"
import { chordEvent, chordLabel } from "../../model/keyboard"
import {
  loadWorkspace,
  newSession,
  openSession,
  openWidget,
  showContent,
} from "../adapters/store/commands"
import {
  selectFocusedPaneKey,
  selectFocusedSessionId,
  selectPanes,
} from "../adapters/store/selectors"
import type { PaneKey } from "../../split-panes/model/pane-layout"
import type { ChatCommandGroup, CommandShortcut } from "../model/chat-command"
import { qualifyEntityId } from "../model/gateway-id"
import { fakeSource, shownIn, summary, testIndex, testStore } from "../testing"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../../ui/menu"
import { previewLink } from "../adapters/store/link-commands"
import { ChatCommandItems, ChatCommandsProvider } from "./chat-commands"
import { PaneHeader } from "./panes/pane-header"
import { PaneMenuItems } from "./panes/pane-menu"
import { SessionMenuItems } from "./session-actions"

const groups: readonly ChatCommandGroup[] = [
  {
    appId: "notes",
    appName: "Notes",
    commands: [
      {
        id: "side-chat",
        title: "Start side chat",
        view: { appId: "notes", view: "aside" },
        opens: "beside",
        button: false,
      },
      {
        id: "summary",
        title: "Summarize",
        view: { appId: "notes", view: "home" },
        opens: "here",
        button: false,
      },
    ],
  },
]

const shownPane: PaneKey = 1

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
  await act(async () => new Promise((resolve) => setTimeout(resolve, 0)))
  host.remove()
})

function at<T>(list: readonly T[], index: number): T {
  const found = list[index]
  if (found === undefined) throw new Error(`nothing at ${index}`)
  return found
}

const remote = qualifyEntityId("cloud", "far")

async function menuOf(
  session: string | "draft",
  content: (sessionId: string) => ReactNode = (sessionId) => (
    <ChatCommandItems sessionId={sessionId} />
  ),
  offered = groups,
) {
  const index = testIndex()
  const { id: first, channelId } = at(index.sessions, 0)
  const store = testStore(
    fakeSource({
      ...index,
      sessions: [...index.sessions, summary(remote, channelId, 5)],
    }),
  )
  await store.dispatch(loadWorkspace())
  store.dispatch(openSession({ sessionId: first }))
  const sessionId =
    session === "draft" ? store.dispatch(newSession({ fresh: true })) : session
  const pick = vi.fn()
  await act(async () => {
    root.render(
      <Provider store={store}>
        <ChatCommandsProvider commands={{ groups: offered, pick }}>
          <DropdownMenu open>
            <DropdownMenuTrigger>More</DropdownMenuTrigger>
            <DropdownMenuContent>{content(sessionId as string)}</DropdownMenuContent>
          </DropdownMenu>
        </ChatCommandsProvider>
      </Provider>,
    )
  })
  const items = () => [
    ...document.querySelectorAll<HTMLElement>("[data-chat-commands] [role=menuitem]"),
  ]
  return { store, pick, items, first }
}

it("[PLUGCMD-002|unit|menu-lists-commands] lists each plugin's commands under its name", async () => {
  const { items, first } = await menuOf(at(testIndex().sessions, 0).id)
  expect(first).toBeTruthy()
  expect(items().map((item) => item.textContent)).toEqual([
    "Start side chat",
    "Summarize",
  ])
  expect(document.querySelector("[data-chat-commands=notes]")?.textContent).toMatch(
    /^Notes/,
  )
})

it.each<[string, (sessionId: string) => ReactNode, string]>([
  [
    "a chat's tab",
    (sessionId) => (
      <SessionMenuItems sessionId={sessionId} navigation={false}>
        <MenuItem>Close tab</MenuItem>
      </SessionMenuItems>
    ),
    "Close tab",
  ],
  [
    "a pane",
    (sessionId) => (
      <PaneMenuItems
        pane={shownPane}
        sessionId={sessionId}
        moves={false}
        onChooseHeaderPicture={() => {}}
        onStartSideChat={() => {}}
      />
    ),
    "Close pane",
  ],
])(
  "[PLUGCMD-002|unit|nessas-own-items-come-first] puts them after everything of Nessa's in the menu of %s",
  async (_menu, content, last) => {
    await menuOf(at(testIndex().sessions, 0).id, content)
    const names = [...document.querySelectorAll("[role=menuitem]")].map(
      (item) => item.textContent ?? "",
    )
    expect(names.at(-3)).toContain(last)
    expect(names.slice(-2)).toEqual(["Start side chat", "Summarize"])
  },
)

it("[PLUGCMD-002|unit|no-commands-before-the-chat-starts] offers none for a chat that has not started", async () => {
  expect((await menuOf("draft")).items()).toEqual([])
})

it("[PLUGCMD-002|unit|other-gateways-chat-has-none] offers none for another gateway's chat", async () => {
  expect((await menuOf(remote)).items()).toEqual([])
})

it("[PLUGCMD-003|unit|command-opens-view] says which chat it was picked on, then opens the page", async () => {
  const { store, pick, items, first } = await menuOf(at(testIndex().sessions, 0).id)
  expect(selectFocusedSessionId(store.getState())).toBe(first)
  pick.mockImplementation(() =>
    expect(shownIn(selectPanes(store.getState())).join()).not.toContain("notes"),
  )
  await act(async () => at(items(), 1).click())
  expect(pick).toHaveBeenCalledExactlyOnceWith(
    { appId: "notes", view: "home" },
    { id: "summary", reference: { kind: "session", sessionId: first } },
  )
  await vi.waitFor(() =>
    expect(JSON.stringify(selectPanes(store.getState()))).toContain("a:notes:home"),
  )
})

const chord = { code: "KeyY", command: true, shift: true }
const label = chordLabel(chord, isMac)

function chosen(shortcut: CommandShortcut): readonly ChatCommandGroup[] {
  const { commands, ...group } = at(groups, 0)
  return [{ ...group, commands: [{ ...at(commands, 0), button: true, shortcut }] }]
}

async function headerOf(commands: readonly ChatCommandGroup[], draft = false) {
  const store = testStore(fakeSource(testIndex()))
  await store.dispatch(loadWorkspace())
  const first = at(testIndex().sessions, 0).id
  store.dispatch(openSession({ sessionId: first }))
  if (draft) store.dispatch(newSession({ fresh: true }))
  const sessionId = selectFocusedSessionId(store.getState())
  const pane = selectFocusedPaneKey(store.getState())
  if (sessionId === null || pane === null) throw new Error("no chat in front")
  const pick = vi.fn()
  await act(async () => {
    root.render(
      <Provider store={store}>
        <ChatCommandsProvider commands={{ groups: commands, pick }}>
          <PaneHeader
            pane={pane}
            sessionId={sessionId}
            multi={false}
            titleShown
            context={{ available: false, shown: false, id: "c", onToggle: () => {} }}
          />
        </ChatCommandsProvider>
      </Provider>,
    )
  })
  const button = () => host.querySelector<HTMLElement>("[data-chat-command-button]")
  const press = () =>
    act(async () => {
      document.body.dispatchEvent(
        new KeyboardEvent("keydown", { bubbles: true, ...chordEvent(chord, isMac) }),
      )
    })
  return { store, pick, first, button, press }
}

it("[PLUGCMD-005|unit|shown-as-button] shows only the commands the person chose, with their shortcut", async () => {
  expect((await headerOf(groups)).button()).toBeNull()
  const { button } = await headerOf(chosen({ chord }))
  expect(button()?.getAttribute("aria-label")).toBe(`Start side chat (${label})`)
})

it("[PLUGCMD-005|unit|shown-as-button] shows none on a chat that has not started", async () => {
  const { button, press, pick } = await headerOf(chosen({ chord }), true)
  expect(button()).toBeNull()
  await press()
  expect(pick).not.toHaveBeenCalled()
})

it("[PLUGCMD-005|unit|button-picks-the-command] picks it on the header's chat", async () => {
  const { store, pick, first, button } = await headerOf(chosen({ chord }))
  await act(async () => button()?.click())
  expect(pick).toHaveBeenCalledExactlyOnceWith(
    { appId: "notes", view: "aside" },
    { id: "side-chat", reference: { kind: "session", sessionId: first } },
  )
  await vi.waitFor(() =>
    expect(JSON.stringify(selectPanes(store.getState()))).toContain("a:notes:aside"),
  )
})

it("[PLUGCMD-007|unit|shortcut-acts-on-the-chat-in-front] picks it on the focused pane's chat", async () => {
  const { pick, first, press } = await headerOf(chosen({ chord }))
  await press()
  expect(pick).toHaveBeenCalledExactlyOnceWith(
    { appId: "notes", view: "aside" },
    { id: "side-chat", reference: { kind: "session", sessionId: first } },
  )
})

it("[PLUGCMD-006|unit|later-holder-wins] does nothing while something else holds the key", async () => {
  const { pick, press, button } = await headerOf(chosen({ chord, heldBy: "New tab" }))
  await press()
  expect(pick).not.toHaveBeenCalled()
  expect(button()?.getAttribute("aria-label")).toBe("Start side chat")
})

it.each<[string, (made: Awaited<ReturnType<typeof headerOf>>) => void]>([
  [
    "the agents overview",
    ({ store }) => store.dispatch(showContent({ content: "agents" })),
  ],
  [
    "a widget over the panes",
    ({ store }) =>
      store.dispatch(
        openWidget({ widget: { plugin: "subagents", id: "run" }, place: "window" }),
      ),
  ],
  [
    "a link preview",
    ({ store, first }) =>
      store.dispatch(previewLink({ sessionId: first, url: "https://example.com" })),
  ],
  ["a page over the panes", () => host.setAttribute("inert", "")],
  [
    "something modal",
    () => {
      const dialog = document.createElement("div")
      dialog.setAttribute("aria-modal", "true")
      host.append(dialog)
    },
  ],
  ["another pane", ({ store }) => store.dispatch(newSession({ beside: "right" }))],
])(
  "[PLUGCMD-007|unit|nothing-in-front-does-nothing] does nothing with %s in front",
  async (_what, cover) => {
    const made = await headerOf(chosen({ chord }))
    await act(async () => cover(made))
    await made.press()
    expect(made.pick).not.toHaveBeenCalled()
  },
)

it("[PLUGCMD-006|unit|shortcut-is-said] says it in the menu", async () => {
  const { items } = await menuOf(
    at(testIndex().sessions, 0).id,
    undefined,
    chosen({ chord }),
  )
  expect(at(items(), 0).textContent).toBe(`Start side chat${label}`)
})
