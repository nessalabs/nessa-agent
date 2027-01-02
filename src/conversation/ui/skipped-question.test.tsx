// @vitest-environment jsdom
import * as React from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { expect, it, vi } from "vitest"
import { conversation, type Conversation } from "../model"
import { SkippedQuestion } from "./skipped-question"

it("[PANELASK-010|test|asks-again-without-a-message] says the question from the call it was about, and asks the gateway once to ask it again", async () => {
  const container = document.createElement("div")
  const root = createRoot(container)
  const answers: { resolve: () => void; reject: (error: Error) => void }[] = []
  const askAgain = vi.fn(
    (_chat: string, _turn: string) =>
      new Promise<void>((resolve, reject) => answers.push({ resolve, reject })),
  )
  const held = { ...conversation("tab"), serverConversationId: "server" }
  const state = { conversation: { conversations: [held] } }
  const dispatch = (action: unknown): unknown =>
    (action as (...given: unknown[]) => unknown)(dispatch, () => state, {
      conversation: { askAgain },
    })
  const store = { getState: () => state, subscribe: () => () => {}, dispatch }
  const tool = { title: "", kind: "execute", status: "failed", details: "" }
  const remote = {
    permissions: [],
    reviewsWaiting: [],
    questions: [],
    questionsWaiting: [],
    tools: [
      { ...tool, turnId: "older", toolId: "call", input: '{"command":"rm -rf /"}' },
      { ...tool, turnId: "turn", toolId: "call", input: '{"command":"git push"}' },
    ],
  } as unknown as NonNullable<Conversation["remote"]>
  const show = (
    change: Partial<NonNullable<Conversation["remote"]>> = {},
    more: Partial<React.ComponentProps<typeof SkippedQuestion>> = {},
  ) =>
    React.act(async () =>
      root.render(
        <Provider store={store as never}>
          <SkippedQuestion
            skipped={{ toolId: "call", toolName: "Bash" }}
            turnId="turn"
            conversation={{ ...held, remote: { ...remote, ...change } }}
            newest
            ownerAsked={false}
            reachable
            agentName="Claude"
            {...more}
          />
        </Provider>,
      ),
    )
  const button = () => container.querySelector("button")
  const press = () => React.act(async () => button()?.click())
  await show()
  expect(container.textContent).toBe("Not answered: git push·Ask again")
  await show({ reviewsWaiting: [{ reviewId: "r", toolName: "Bash", failed: false }] })
  expect(button()).toBeNull()
  await show({}, { ownerAsked: true })
  expect(button()).toBeNull()
  await show({}, { newest: false })
  expect(button()).toBeNull()

  await show()
  const said = vi.spyOn(console, "error").mockImplementation(() => {})
  await press()
  expect(container.textContent).toBe("Not answered: git push·Asking again…")
  await press()
  expect(askAgain).toHaveBeenCalledTimes(1)
  await React.act(async () => answers[0]?.reject(new Error("away")))
  expect(said).toHaveBeenCalledWith(
    "[nessa] a missed question was not asked again",
    new Error("away"),
  )
  said.mockRestore()
  expect(button()?.textContent).toBe("Try again")
  await press()
  await React.act(async () => answers[1]?.resolve())
  expect(container.textContent).toBe("Not answered: git push·Asking again…")
  expect(askAgain.mock.calls).toEqual([
    ["server", "turn"],
    ["server", "turn"],
  ])
  await React.act(async () => root.unmount())
})
