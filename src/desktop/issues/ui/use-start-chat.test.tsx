// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { expect, it } from "vitest"
import { fakeSource, testIndex, testStore } from "../../workspace/testing"
import { createToasts, ToastsProvider } from "../../toasts"
import type { ChatStart } from "../adapters/store/project-tabs-commands"
import { useStartChat } from "./use-start-chat"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

it("[SPACE-008|test|asked-twice] takes the notice away when the other ask starts the chat", async () => {
  const toasts = createToasts({ now: () => 0, after: () => () => {} })
  const answers: ((outcome: ChatStart) => void)[] = []
  let ask = () => {}
  function Asks() {
    const startChat = useStartChat()
    ask = () => startChat(() => new Promise((resolve) => answers.push(resolve)))
    return null
  }
  const root = createRoot(document.createElement("div"))
  await act(async () =>
    root.render(
      <Provider store={testStore(fakeSource(testIndex()))}>
        <ToastsProvider toasts={toasts}>
          <Asks />
        </ToastsProvider>
      </Provider>,
    ),
  )
  ask()
  ask()
  await act(async () => answers[0]?.("unlisted"))
  expect(toasts.state().toasts).toHaveLength(1)
  await act(async () => answers[1]?.("started"))
  expect(toasts.state().toasts).toHaveLength(0)
  await act(async () => root.unmount())
})
