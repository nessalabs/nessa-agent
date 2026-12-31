// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { expect, it } from "vitest"
import { ClockProvider } from "../../../clock"
import { DropdownMenu, DropdownMenuContent } from "../../ui/menu"
import {
  RemindersProvider,
  sampleReminders,
  windowReminders,
  type ReminderAnswer,
  type ReminderFollower,
  type RemindersPort,
} from "../../reminders"
import { createToasts, ToastsProvider } from "../../toasts"
import {
  loadWorkspace,
  openBeside,
  openSession,
} from "../../workspace/adapters/store/commands"
import { fakeSource, settle, testIndex, testStore } from "../../workspace/testing"
import { showProject } from "../adapters/store/project-tabs-commands"
import {
  placesActions,
  shownTab,
  tabsOf,
  type PlacesState,
} from "../adapters/store/places-slice"
import { paneShowingSession } from "../../workspace/application/workspace-state"
import { putChatAway } from "../adapters/store/set-aside-commands"
import { RemindItem, SetAsideHost } from "./set-aside"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

function shownSession(places: PlacesState): string | null {
  const tab = shownTab(places)?.tab
  return tab?.kind === "chat" ? tab.sessionId : null
}

async function windowWithAChat(
  port: RemindersPort = sampleReminders("home"),
  lead?: string,
) {
  const index = testIndex()
  const store = testStore(
    fakeSource({
      ...index,
      channels: index.channels.map((each) => ({
        ...each,
        coordinatorConversationId: lead ?? `lead-${each.id}`,
        coordinatorOn: true,
      })),
    }),
  )
  await store.dispatch(loadWorkspace())
  await settle()
  const chat = store.getState().workspace.sessions.b
  const toasts = createToasts({ now: () => 0, after: () => () => {} })
  let ids = 0
  const reminders = windowReminders({
    port,
    places: {
      runsOn: (rawId) => ({ gatewayId: "home", rawId }),
      knownAs: (_, rawId) => rawId,
      onMoved: () => () => {},
    },
    newId: () => String(++ids),
    after: () => () => {},
    retryMs: 1,
    raise: toasts.raise,
  })
  store.dispatch(showProject(chat.channelId))
  await store.dispatch(openSession({ sessionId: chat.id }))
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  let now = new Date(2026, 11, 30, 15).getTime()
  const draw = () =>
    act(async () => {
      root.render(
        <Provider store={store}>
          <ClockProvider key={now} now={() => now} elapsed={() => 0}>
            <ToastsProvider toasts={toasts}>
              <RemindersProvider store={reminders}>
                <SetAsideHost />
                <DropdownMenu open>
                  <DropdownMenuContent>
                    <RemindItem sessionId={chat.id} />
                  </DropdownMenuContent>
                </DropdownMenu>
              </RemindersProvider>
            </ToastsProvider>
          </ClockProvider>
        </Provider>,
      )
      await settle()
    })
  await draw()
  const item = (name: string) =>
    [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find((each) =>
      each.textContent?.startsWith(name),
    )
  return {
    chat,
    store,
    reminders,
    toasts,
    item,
    hasTab: () =>
      tabsOf(store.getState().issues.places, chat.channelId).tabs.some(
        (tab) => tab.kind === "chat" && tab.sessionId === chat.id,
      ),
    later: async (ms: number) => {
      now += ms
      await draw()
    },
    choose: (name: string) =>
      act(async () => {
        const chosen = item(name)
        if (!chosen) throw new Error(`no ${name}`)
        chosen.focus()
        chosen.dispatchEvent(
          new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
        )
        await settle()
      }),
    end: async () => {
      await act(async () => root.unmount())
      host.remove()
    },
  }
}

it("[CHATREMIND-006|test|undo-brings-both-back] closes the chat's tab as it is set aside, and Undo brings back the tab and the reminder", async () => {
  const opened = await windowWithAChat()
  const { chat, reminders, toasts } = opened
  expect(opened.hasTab()).toBe(true)
  await opened.choose("Remind me")
  await opened.choose("Tomorrow")
  const tomorrow = new Date(2026, 11, 31, 9).getTime()
  expect(reminders.view().get(chat.id)).toBe(tomorrow)
  expect(opened.hasTab()).toBe(false)
  const [notice] = toasts.state().toasts
  expect(notice?.title).toBe("Set aside until tomorrow, 9:00 AM")
  await act(async () => {
    notice?.action?.run()
    await settle()
  })
  expect(reminders.view().size).toBe(0)
  expect(opened.hasTab()).toBe(true)
  expect(toasts.state().toasts).toEqual([])
  await opened.end()
})

it("[CHATREMIND-007|test|one-card-until-opened] shows one card once a reminder is due, and opening the chat keeps the reminder", async () => {
  const opened = await windowWithAChat()
  const { chat, reminders, toasts } = opened
  const titles = () => toasts.state().toasts.map(({ title }) => title)
  await opened.choose("Remind me")
  await opened.choose("In an hour")
  expect(titles()).toEqual(["Set aside until today, 4:00 PM"])
  await opened.later(3_600_000)
  expect(titles()).toEqual(["Reminder"])
  await act(async () => {
    toasts.state().toasts[0]?.action?.run()
    await settle()
  })
  expect(titles()).toEqual([])
  expect(opened.hasTab()).toBe(true)
  expect(reminders.view().has(chat.id)).toBe(true)
  await act(async () => {
    reminders.clear(chat.id)
    await settle()
  })
  expect(titles()).toEqual([])
  await opened.end()
})

it("[CHATREMIND-007|test|opened-from-a-list-is-seen] takes the card away when its chat is opened another way", async () => {
  const opened = await windowWithAChat()
  const { chat, store, reminders, toasts } = opened
  await act(async () => {
    store.dispatch(putChatAway(chat.id))
    await reminders.set(chat.id, 1)
    await settle()
  })
  expect(toasts.state().toasts.map(({ title }) => title)).toEqual(["Reminder"])
  await act(async () => {
    await store.dispatch(openSession({ sessionId: chat.id }))
    await settle()
  })
  expect(toasts.state().toasts).toEqual([])
  expect(reminders.view().has(chat.id)).toBe(true)
  await opened.end()
})

it("[CHATREMIND-007|test|none-for-the-coordinator] shows no card for a chat that became its project's coordinator", async () => {
  const opened = await windowWithAChat(undefined, "b")
  const { chat, reminders, toasts } = opened
  await act(async () => {
    await reminders.set(chat.id, 1)
    await settle()
  })
  expect(toasts.state().toasts).toEqual([])
  await opened.end()
})

it("[CHATREMIND-006|test|closed-only-once-it-is-kept] keeps the chat's tab and says nothing was set until the reminder is taken", async () => {
  let answer: (kept: ReminderAnswer) => void = () => {}
  const opened = await windowWithAChat({
    follow: (follower) => follower.told("home", { revision: 0, items: new Map() }),
    change: () => new Promise((done) => (answer = done)),
  })
  const titles = () => opened.toasts.state().toasts.map(({ title }) => title)
  const answered = (kept: ReminderAnswer) =>
    act(async () => {
      answer(kept)
      await settle()
    })
  await opened.choose("Remind me")
  await opened.choose("Tomorrow")
  expect(titles()).toEqual([])
  await answered({ kind: "refused", code: "reminders_full" })
  expect(titles()).toEqual(["Couldn’t change the reminder"])
  expect(opened.hasTab()).toBe(true)
  await opened.choose("Remind me")
  await opened.choose("Tomorrow")
  await answered({ kind: "changed", revision: 1 })
  expect(titles()).toContain("Set aside until tomorrow, 9:00 AM")
  expect(opened.hasTab()).toBe(false)
  await opened.end()
})

it("[CHATREMIND-006|test|cleared-while-asked-stays-open] keeps the chat's tab when the reminder was cleared before the gateway answered", async () => {
  let answer: (kept: ReminderAnswer) => void = () => {}
  const opened = await windowWithAChat({
    follow: (follower) => follower.told("home", { revision: 0, items: new Map() }),
    change: () => new Promise((done) => (answer = done)),
  })
  await opened.choose("Remind me")
  await opened.choose("Tomorrow")
  await act(async () => {
    opened.reminders.clear(opened.chat.id)
    answer({ kind: "changed", revision: 1 })
    await settle()
  })
  expect(opened.hasTab()).toBe(true)
  expect(opened.toasts.state().toasts).toEqual([])
  await opened.end()
})

it("[CHATREMIND-007|test|put-off-elsewhere-takes-the-card] takes the card away when the reminder is put off in another window", async () => {
  let follower: ReminderFollower | null = null
  const opened = await windowWithAChat({
    follow: (each) => (follower = each),
    change: async () => ({ kind: "unknown" }),
  })
  const says = (revision: number, until: number | null) =>
    act(async () => {
      follower?.told("home", { revision, items: new Map([[opened.chat.id, until]]) })
      await settle()
    })
  await says(1, 1)
  expect(opened.toasts.state().toasts.map(({ title }) => title)).toEqual(["Reminder"])
  await says(2, null)
  expect(opened.toasts.state().toasts).toEqual([])
  await opened.end()
})

it("[CHATREMIND-007|test|a-refusal-leaves-the-card] keeps the card while a due chat is set aside again, and tells of a refusal in front of it", async () => {
  let answer: (kept: ReminderAnswer) => void = () => {}
  const opened = await windowWithAChat({
    follow: (follower) =>
      follower.told("home", { revision: 1, items: new Map([["b", 1]]) }),
    change: () => new Promise((done) => (answer = done)),
  })
  const titles = () => opened.toasts.state().toasts.map(({ title }) => title)
  const card = opened.toasts.state().toasts[0]
  expect(titles()).toEqual(["Reminder"])
  await opened.choose("Change reminder")
  await opened.choose("Tomorrow")
  expect(titles()).toEqual(["Reminder"])
  await act(async () => {
    answer({ kind: "refused", code: "reminders_full" })
    await settle()
  })
  expect(opened.toasts.state().toasts).toHaveLength(2)
  expect(opened.toasts.state().toasts.find(({ key }) => key === card?.key)).toBe(card)
  await opened.choose("Change reminder")
  await opened.choose("Tomorrow")
  await act(async () => {
    answer({ kind: "changed", revision: 2 })
    await settle()
  })
  expect(titles()).not.toContain("Reminder")
  expect(titles()).toContain("Set aside until tomorrow, 9:00 AM")
  await opened.end()
})

it("[CHATREMIND-006|test|a-parked-chat-closes-too] closes a parked chat that is on screen, and Undo opens it again", async () => {
  const opened = await windowWithAChat()
  const { chat, store } = opened
  const project = chat.channelId
  const tab = tabsOf(store.getState().issues.places, project).front
  await act(async () => {
    store.dispatch(placesActions.tabParked({ project, tab }))
    store.dispatch(placesActions.parkedShown({ key: `${project}/${tab}` }))
    await settle()
  })
  const parked = () => store.getState().issues.places.parking.parked
  const isDrawn = () => Object.is(shownSession(store.getState().issues.places), chat.id)
  expect(parked()).toHaveLength(1)
  expect(isDrawn()).toBe(true)
  await opened.choose("Remind me")
  await opened.choose("Tomorrow")
  expect(parked()).toEqual([])
  expect(isDrawn()).toBe(false)
  await act(async () => {
    opened.toasts.state().toasts[0]?.action?.run()
    await settle()
  })
  expect(isDrawn()).toBe(true)
  await opened.end()
})

it.each(["first", "second"])(
  "[CHATREMIND-006|test|a-chat-beside-another-closes-alone] closes only the pane of the %s chat of a split",
  async (which) => {
    const opened = await windowWithAChat()
    const { store, chat } = opened
    const [first, second] = which === "first" ? [chat.id, "a"] : ["a", chat.id]
    await act(async () => {
      await store.dispatch(openSession({ sessionId: first }))
      store.dispatch(openBeside({ sessionId: second }))
      await settle()
    })
    const showing = (id: string) => {
      const { panes } = store.getState().workspace
      return panes ? paneShowingSession(panes, id) !== undefined : false
    }
    expect([showing("a"), showing(chat.id)]).toEqual([true, true])
    await opened.choose("Remind me")
    await opened.choose("Tomorrow")
    expect([showing("a"), showing(chat.id)]).toEqual([true, false])
    await act(async () => {
      opened.toasts.state().toasts[0]?.action?.run()
      await settle()
    })
    expect(showing(chat.id)).toBe(true)
    await opened.end()
  },
)

it("[CHATREMIND-006|test|a-split-out-of-sight-stays] leaves a split in a tab that is not in front as it is", async () => {
  const opened = await windowWithAChat()
  const { store, chat } = opened
  await act(async () => {
    store.dispatch(openBeside({ sessionId: "a" }))
    store.dispatch(placesActions.leadShown({ project: chat.channelId, draftId: "d" }))
    await settle()
  })
  const kept = store.getState().workspace.tabLayouts
  await opened.choose("Remind me")
  await opened.choose("Tomorrow")
  expect(opened.hasTab()).toBe(true)
  expect(store.getState().workspace.tabLayouts).toEqual(kept)
  await opened.end()
})

it("[CHATREMIND-007|test|opened-in-a-split-is-seen] takes the card away when its chat is opened beside another", async () => {
  const opened = await windowWithAChat()
  const { chat, store, reminders, toasts } = opened
  await act(async () => {
    await store.dispatch(openSession({ sessionId: "a" }))
    await reminders.set(chat.id, 1)
    await settle()
  })
  expect(toasts.state().toasts.map(({ title }) => title)).toEqual(["Reminder"])
  await act(async () => {
    store.dispatch(openBeside({ sessionId: chat.id }))
    await new Promise((drawn) => requestAnimationFrame(drawn))
  })
  expect(toasts.state().toasts).toEqual([])
  await opened.end()
})
