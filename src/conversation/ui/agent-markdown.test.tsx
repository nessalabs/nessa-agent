// @vitest-environment jsdom
import { act, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeAll, beforeEach, expect, it, vi } from "vitest"
import { preloadReplyMarkdown } from "@nessa-ui/react/reply-markdown"
import { ClockProvider } from "../../clock"
import { conversation, textContent, type Conversation } from "../model"
import { AgentMarkdown } from "./agent-markdown"
import { MessageContentView } from "./message-content"
import { Transcript } from "./transcript"
import WorkSteps from "./work-steps"

const picture = "https://evil.example/p.gif?d=SECRET"
const reply = `![Plan of the house](${picture}) and [the site](https://named.example/a)`

let host: HTMLDivElement
let root: Root

beforeAll(() => preloadReplyMarkdown())

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  )
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  vi.unstubAllGlobals()
})

const draw = (node: ReactNode) => act(async () => root.render(node))
const asked = () =>
  [...host.querySelectorAll("img")].map((image) => image.getAttribute("src"))
const control = () => host.querySelector<HTMLButtonElement>("[data-remote-image]")
const press = () => act(async () => control()?.click())
const fire = (type: string) =>
  act(async () => host.querySelector("img")?.dispatchEvent(new Event(type)))

it("CHATIMG-005: names a remote image and its host, and asks for it only once pressed", async () => {
  await draw(<AgentMarkdown>{reply}</AgentMarkdown>)
  expect(asked()).toEqual([])
  expect(control()?.textContent).toContain("Plan of the house")
  expect(control()?.textContent).toContain("evil.example")
  await press()
  expect(asked()).toEqual([picture])
  expect(host.querySelector("img")?.getAttribute("referrerpolicy")).toBe("no-referrer")
  await fire("load")
  expect(control()).toBeNull()
  expect(host.querySelector("img")?.alt).toBe("Plan of the house")
})

it("CHATIMG-005: a press covers only the address it was given for", async () => {
  await draw(<AgentMarkdown streaming>{"![a](https://evil.example/a)"}</AgentMarkdown>)
  await press()
  await draw(<AgentMarkdown streaming>{"![a](https://evil.example/ab)"}</AgentMarkdown>)
  expect(asked()).toEqual([])
  expect(control()).not.toBeNull()
})

it("CHATIMG-005: an image that cannot be loaded says so and can be pressed again", async () => {
  await draw(<AgentMarkdown>{reply}</AgentMarkdown>)
  await press()
  await fire("error")
  expect(asked()).toEqual([])
  expect(control()?.textContent).toContain("Couldn’t load")
  await press()
  expect(asked()).toEqual([picture])
})

it("CHATIMG-005: pressing an image inside a link does not follow the link", async () => {
  await draw(
    <AgentMarkdown>{`[![Build](${picture})](https://named.example/a)`}</AgentMarkdown>,
  )
  const click = new MouseEvent("click", { bubbles: true, cancelable: true })
  await act(async () => control()?.dispatchEvent(click))
  expect(click.defaultPrevented).toBe(true)
  expect(asked()).toEqual([picture])
})

it("CHATIMG-005: an image on the window's own address is drawn at once", async () => {
  await draw(<AgentMarkdown>{"![Chart](/files/chart.png)"}</AgentMarkdown>)
  expect(control()).toBeNull()
  expect(asked()).toEqual(["/files/chart.png"])
})

it.each(["//evil.example/a.png", "data:image/png;base64,AA"])(
  "CHATIMG-005: %j is never asked for",
  async (address) => {
    await draw(<AgentMarkdown>{`![Chart](<${address}>)`}</AgentMarkdown>)
    expect(asked()).toEqual([])
    expect(host.textContent).toContain("Chart")
  },
)

it("CHATIMG-006: a web link carries a plain globe, and no other link does", async () => {
  await draw(
    <AgentMarkdown>{"[a](https://named.example) [b](mailto:a@b.example)"}</AgentMarkdown>,
  )
  expect(asked()).toEqual([])
  expect(
    [...host.querySelectorAll("a")].map((link) => link.querySelectorAll("svg").length),
  ).toEqual([1, 0])
})

const chat: Conversation = {
  ...conversation("tab"),
  serverConversationId: "server",
  turns: [
    {
      id: "exec-1:user",
      from: "user",
      content: textContent("Show me"),
      turnId: "exec-1",
      receipt: "delivered",
    },
    {
      id: "exec-1:assistant",
      from: "assistant",
      text: reply,
      parts: [{ offset: 0, kind: "text", text: reply, toolId: "", noticeId: "" }],
      status: "complete",
      turnId: "exec-1",
    },
  ],
}

const store = {
  dispatch: vi.fn(),
  getState: () => ({}),
  subscribe: () => () => {},
  replaceReducer: vi.fn(),
}

const transcript = (
  <Provider store={store as never}>
    <ClockProvider now={() => 0} elapsed={() => 0}>
      <Transcript
        conversation={chat}
        ground="paper"
        animateMount={false}
        streamText={false}
        emptyState={false}
        statusLabel=""
        gatewayAvailable
        onOpenPaste={() => {}}
        onOpenQuote={() => {}}
        onUsageLimitAutoContinue={async () => {}}
      />
    </ClockProvider>
  </Provider>
)

const hosts: Record<string, () => ReactNode> = {
  "the panel's transcript": () => transcript,
  "a turn's work": () => (
    <WorkSteps
      work={[{ key: "a", text: reply }] as Parameters<typeof WorkSteps>[0]["work"]}
    />
  ),
  "a sent message": () => (
    <MessageContentView
      content={textContent(reply)}
      onOpenPaste={() => {}}
      onOpenQuote={() => {}}
    />
  ),
}

it.each(Object.keys(hosts))("CHATIMG-005: %s asks no host a text names", async (name) => {
  await draw(hosts[name]?.())
  await vi.waitFor(() => expect(host.textContent).toContain("the site"))
  expect(asked()).toEqual([])
  expect(control()?.textContent).toContain("evil.example")
})
