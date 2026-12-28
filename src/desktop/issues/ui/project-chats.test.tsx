// @vitest-environment jsdom
import { act } from "react"
import { createPortal } from "react-dom"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { expect, it } from "vitest"
import { ClockProvider } from "../../../clock"
import { loadWorkspace } from "../../workspace/adapters/store/commands"
import { fakeSource, settle, testIndex, testStore } from "../../workspace/testing"
import {
  chooseInNewTab,
  peekChat,
  showProject,
} from "../adapters/store/project-tabs-commands"
import { placesActions, tabsOf } from "../adapters/store/places-slice"
import { chatsPeek } from "../model/project-tabs"
import { ProjectChats } from "./project-chats"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

it("[COMPANION-006|test|keys-stay-in-the-list] keeps a peeked chat where it is while a menu over it has the keys", async () => {
  const store = testStore(fakeSource(testIndex()))
  await store.dispatch(loadWorkspace())
  await settle()
  const chats = Object.values(store.getState().workspace.sessions)
  const project = chats.find(
    ({ channelId }) => chats.filter((each) => each.channelId === channelId).length > 1,
  )?.channelId
  if (project === undefined) throw new Error("no project with two chats")
  const peeked = () => chatsPeek(tabsOf(store.getState().issues.places, project))
  const host = document.createElement("div")
  host.className = "project-tab-body"
  document.body.append(host)
  const root = createRoot(host)
  store.dispatch(showProject(project))
  store.dispatch(placesActions.newTabAdded({ project }))
  const { front } = tabsOf(store.getState().issues.places, project)
  store.dispatch(chooseInNewTab(project, front, { kind: "chats" }))
  const draw = () =>
    act(async () =>
      root.render(
        <Provider store={store}>
          <ClockProvider now={() => 0} elapsed={() => 0}>
            <ProjectChats
              project={project}
              peek={peeked()}
              panes={createPortal(<div data-over-it tabIndex={0} />, document.body)}
            />
          </ClockProvider>
        </Provider>,
      ),
    )
  await draw()
  const first = host.querySelector<HTMLElement>("[data-chat]")?.dataset.chat ?? ""
  store.dispatch(peekChat(project, first))
  await draw()
  const press = (target: Element | null, key: string) =>
    act(async () => {
      target?.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }))
    })
  for (const key of ["ArrowDown", "j", " "])
    await press(document.querySelector("[data-over-it]"), key)
  expect(peeked()).toBe(first)
  await press(document.querySelector("[data-peek]"), "ArrowDown")
  expect(peeked()).not.toBe(first)
  await act(async () => root.unmount())
  host.remove()
})
