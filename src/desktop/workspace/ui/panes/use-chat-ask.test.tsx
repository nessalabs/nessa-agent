// @vitest-environment jsdom
import { act, use, useLayoutEffect } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { loadWorkspace } from "../../adapters/store/commands"
import { fakeSource, summary, testIndex, testStore } from "../../testing"
import { useChatAsk, type ChatAskBox, type ChatAskProps } from "./use-chat-ask"

const code = vi.hoisted(() => {
  let arrive = () => {}
  const arrived = new Promise<void>((resolve) => void (arrive = resolve))
  return { arrived, arrive: () => arrive(), breaks: false }
})

vi.mock("./chat-ask", () => {
  return {
    default: function Part({ isAsking, onPart }: ChatAskProps) {
      use(code.arrived)
      if (code.breaks) throw new Error("broken")
      useLayoutEffect(() =>
        onPart({
          shown: "ask:0",
          placeholder: "Type a letter",
          onEnter: () => {},
          say: () => "taken",
        }),
      )
      useLayoutEffect(() => () => onPart(undefined), [onPart])
      return isAsking ? <p data-part="" /> : null
    },
  }
})

let root: Root
let host: HTMLDivElement
let asking: ChatAskBox

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  root = createRoot(host)
})

afterEach(() => act(async () => root.unmount()))

function Probe() {
  asking = useChatAsk("c", "", () => {})
  return asking.ask?.card
}

it("[WINASK-003|test|too-soon-keeps-words] words sent before the question's code arrived stay in the box, and a broken card takes none", async () => {
  const index = testIndex()
  const ask = {
    askId: "fedcba9876543210fedcba9876543210",
    question: "Ship it?",
    choices: [{ label: "Ship", consequence: "It goes out." }],
    recommended: 0,
    reason: "Tests pass.",
  }
  const store = testStore(
    fakeSource({
      ...index,
      sessions: index.sessions.map((session) =>
        session.id === "c" ? summary("c", "desktop", 100, "needs-you", { ask }) : session,
      ),
    }),
  )
  await act(async () => void (await store.dispatch(loadWorkspace())))
  const draw = () =>
    act(async () =>
      root.render(
        <Provider store={store}>
          <Probe />
        </Provider>,
      ),
    )
  await draw()
  expect(asking.ask?.onEnter).toBeUndefined()
  asking.onPress()
  expect(asking.say("b", true)).toBe("held")

  await act(async () => {
    code.arrive()
    await code.arrived
  })
  await vi.waitFor(() => act(async () => expect(asking.ask?.onEnter).toBeDefined()))
  expect(host.querySelector("[data-part]")).not.toBeNull()
  expect(asking.placeholder).toBe("Type a letter")
  expect(asking.say("b", true)).toBe("held")
  asking.onPress()
  expect(asking.say("b", true)).toBe("taken")

  const logged = vi.spyOn(console, "error").mockImplementation(() => {})
  code.breaks = true
  await draw()
  logged.mockRestore()
  expect(host.textContent).toContain("This part stopped working")
  expect(asking.ask?.onEnter).toBeUndefined()
  expect(asking.say("b", true)).toBe("message")
})
