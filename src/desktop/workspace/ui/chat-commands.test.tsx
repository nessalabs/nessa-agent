// @vitest-environment jsdom
import { act, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { loadWorkspace, newSession, openSession } from "../adapters/store/commands"
import { selectFocusedSessionId, selectPanes } from "../adapters/store/selectors"
import type { PaneKey } from "../../split-panes/model/pane-layout"
import type { ChatCommandGroup } from "../model/chat-command"
import { qualifyEntityId } from "../model/gateway-id"
import { fakeSource, shownIn, summary, testIndex, testStore } from "../testing"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../../ui/menu"
import { ChatCommandItems, ChatCommandsProvider } from "./chat-commands"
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
      },
      {
        id: "summary",
        title: "Summarize",
        view: { appId: "notes", view: "home" },
        opens: "here",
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
        <ChatCommandsProvider commands={{ groups, pick }}>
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
      />
    ),
    "Close Pane",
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
    { id: "summary", reference: { kind: "chat", conversationId: first } },
  )
  await vi.waitFor(() =>
    expect(JSON.stringify(selectPanes(store.getState()))).toContain("a:notes:home"),
  )
})
