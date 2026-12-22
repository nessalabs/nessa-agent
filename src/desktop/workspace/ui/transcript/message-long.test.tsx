// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { beforeEach, expect, it } from "vitest"
import { transcriptFrom } from "../../adapters/gateway/gateway-views"
import { view } from "../../adapters/gateway/fake-gateway"
import { testStore } from "../../testing"
import { Message } from "./message"

const long = `You run the experiment.\n\n## Goal\n${"Make it faster. ".repeat(60)}The end.`

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
})

async function draw(
  userText: string,
  sender: object,
  check: (host: HTMLElement) => Promise<void>,
) {
  const transcript = transcriptFrom(
    view("chat", {
      messages: [
        {
          turn: 0,
          executionId: "e1",
          userText,
          attachments: [],
          files: [],
          status: "completed",
          parts: [],
          ...sender,
        },
      ],
    }),
    1,
    () => 1,
    1000,
  )
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  try {
    await act(async () =>
      root.render(
        <Provider store={testStore()}>
          <Message sessionId="chat" message={transcript.messages[0]} isNew={false} />
        </Provider>,
      ),
    )
    await check(host)
  } finally {
    await act(async () => root.unmount())
    host.remove()
  }
}

it("[LONGMSG-001|test|folds-and-opens] folds a plugin's long message until it is opened", async () => {
  await draw(long, { plugin: "experiments" }, async (host) => {
    const bubble = () => host.querySelector(".workspace-bubble")?.textContent
    const button = host.querySelector<HTMLButtonElement>("[data-long-message] button")
    if (!button) throw new Error("no control")
    expect(bubble()).toBe("You run the experiment. …")
    expect(button.textContent).toBe("Show all")
    expect(button.getAttribute("aria-expanded")).toBe("false")
    await act(async () => button.click())
    expect(bubble()).toBe(long)
    expect(button.textContent).toBe("Show less")
    expect(button.getAttribute("aria-expanded")).toBe("true")
    await act(async () => button.click())
    expect(bubble()).toBe("You run the experiment. …")
  })
})

it("[LONGMSG-001|test|short-stays-whole] draws no control on a plugin's short message", async () => {
  await draw("Measure it.", { plugin: "experiments" }, async (host) => {
    expect(host.querySelector(".workspace-bubble")?.textContent).toBe("Measure it.")
    expect(host.querySelector("[data-long-message]")).toBeNull()
  })
})

it("[LONGMSG-003|test|own-words-whole] never folds what the person wrote", async () => {
  await draw(long, {}, async (host) => {
    expect(host.querySelector(".workspace-bubble")?.textContent).toBe(long)
    expect(host.querySelector("[data-long-message]")).toBeNull()
  })
})
