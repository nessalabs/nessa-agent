// @vitest-environment jsdom
import { act, createElement } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { expect, it } from "vitest"
import { createDependencies } from "../../composition/dependencies"
import { sessionReady } from "../../session/testing"
import { makeStore } from "../../store"
import { scenarioEffects } from "../adapters/scenario/effects"
import { waitsOnPerson, type WaitingAsk } from "../adapters/store/asks"
import type { ConversationListFollower } from "../application/ports"
import type { OwnerAskView } from "../model/owner-ask"
import { useOwnerAsks } from "./use-owner-asks"

const ask: OwnerAskView = {
  askId: "a".repeat(32),
  question: "Ship it today?",
  choices: [
    { label: "Ship", consequence: "It goes out today." },
    { label: "Wait", consequence: "It waits." },
  ],
  recommended: 0,
  reason: "Every check passed.",
  screeningDeadlineMs: 90,
}

it("[DHLP-002|test|panel-tab-waits-for-shown] opens no tab and asks for no badge while the helper reads a question, then does both once it is shown", async () => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  const followers: ConversationListFollower[] = []
  const store = makeStore(
    createDependencies({
      conversation: {
        ...scenarioEffects("echo"),
        followList: (_archived, follower) => {
          followers.push(follower)
          return () => {}
        },
      },
    }),
  )
  store.dispatch(sessionReady({ hello: {} as never, health: {} as never }))
  let asks: ReadonlyMap<string, WaitingAsk> = new Map()
  function Panel() {
    asks = useOwnerAsks()
    return null
  }
  const root = createRoot(document.createElement("div"))
  await act(async () =>
    root.render(createElement(Provider, { store, children: createElement(Panel) })),
  )
  const say = (said: OwnerAskView) =>
    act(async () =>
      followers[0]?.list({
        conversations: [
          {
            conversationId: "server",
            title: "Release",
            preview: null,
            updatedAtMs: 1,
            running: false,
            archived: false,
            ask: said,
          },
        ],
        complete: true,
      }),
    )
  const tabs = () =>
    store
      .getState()
      .conversation.conversations.filter((tab) => tab.serverConversationId === "server")
  await say(ask)
  expect(asks.get("server")?.ask.question).toBe("Ship it today?")
  expect(waitsOnPerson(asks.get("server"))).toBe(false)
  expect(waitsOnPerson(asks.get("elsewhere"))).toBe(false)
  expect(tabs()).toHaveLength(0)
  await say({ ...ask, shownAtMs: 50 })
  expect(waitsOnPerson(asks.get("server"))).toBe(true)
  expect(tabs()).toHaveLength(1)
  await act(async () => root.unmount())
})
