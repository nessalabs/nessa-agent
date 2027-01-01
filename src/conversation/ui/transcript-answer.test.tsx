// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { textContent, type UserTurn } from "../model"
import { ClockProvider } from "../../clock"
import { Transcript } from "./transcript"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

class TestResizeObserver {
  observe() {}
  disconnect() {}
}

const store = {
  dispatch: vi.fn(),
  getState: () => ({}),
  subscribe: () => () => {},
  replaceReducer: vi.fn(),
}

let container: HTMLDivElement
let root: Root

beforeEach(() => {
  vi.stubGlobal("ResizeObserver", TestResizeObserver)
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
})

afterEach(() => {
  React.act(() => root.unmount())
  container.remove()
  vi.unstubAllGlobals()
})

const answer: UserTurn = {
  id: "answer",
  from: "user",
  turnId: "answer",
  receipt: "delivered",
  content: textContent("Wait"),
  answered: {
    askId: "0".repeat(32),
    question: "Ship it today?",
    options: ["Ship", "Wait"],
    picked: 1,
  },
}

const onSendAgain = vi.fn()

function draw(turn: UserTurn) {
  React.act(() =>
    root.render(
      <Provider store={store as never}>
        <ClockProvider now={() => 0} elapsed={() => 0}>
          <Transcript
            conversation={{
              id: "chat",
              title: "Ship",
              phase: "idle",
              draft: [],
              turns: [turn],
            }}
            ground="paper"
            animateMount={false}
            streamText={false}
            emptyState={false}
            statusLabel="Ready"
            gatewayAvailable
            onOpenPaste={() => {}}
            onOpenQuote={() => {}}
            onSendAgain={onSendAgain}
          />
        </ClockProvider>
      </Provider>,
    ),
  )
}
const card = () => container.querySelector("[data-message-answer]")
const bubble = () => container.querySelector('[data-slot="chat-message"]')

it("[PANELASK-019|test|card-in-place-of-the-message] the answer to a decision is one folded card and no message", () => {
  draw(answer)
  expect(bubble()).toBeNull()
  expect(card()?.textContent).toContain("Ship it today?")
  expect(
    [...(card()?.querySelectorAll("li") ?? [])].map((row) => row.textContent),
  ).toEqual(["BWait, picked"])
  expect(card()?.textContent).not.toContain("Delivered")
})

it("[PANELASK-019|test|unsent-card-says-so] a card on its way or not sent says so below it, and can be sent again", () => {
  draw({ ...answer, receipt: "sending" })
  expect(card()?.textContent).toContain("Sending")
  draw({ ...answer, receipt: "sending", notSent: { words: "The gateway was away." } })
  expect(card()?.textContent).toContain("Not sent")
  React.act(() =>
    card()?.querySelector<HTMLElement>("button:not([aria-expanded])")?.click(),
  )
  expect(onSendAgain).toHaveBeenCalledOnce()
})

it("[PANELASK-019|test|a-file-stays-a-message] a message that carries more than words, or that another agent sent, stays a message", () => {
  draw({
    ...answer,
    content: [
      ...answer.content,
      {
        type: "attachment",
        id: "file",
        name: "plan.pdf",
        mimeType: "application/pdf",
        bytes: 1,
      } as never,
    ],
  })
  expect(card()).toBeNull()
  expect(bubble()).not.toBeNull()
})
