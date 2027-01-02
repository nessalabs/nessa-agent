// @vitest-environment jsdom
import { act, createElement, type ComponentProps } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { expect, it, vi } from "vitest"
import { ClockProvider } from "../../clock"
import { createDependencies } from "../../composition/dependencies"
import { textContent } from "../../conversation"
import { scenarioEffects, sendDraft } from "../../conversation/testing"
import type { QuoteSelection } from "../../conversation/ui/quote-selection"
import type { MessageContentView } from "../../conversation/ui/message-content"
import type { useViewsInSight } from "../../conversation/ui/use-views-in-sight"
import { RootBoundary } from "../../startup/ui/root-boundary"
import { makeStore } from "../../store"
import { createAttachmentResources } from "../adapters/attachment-resources"
import type { PanelAccessAsk } from "./access-ask"
import { App } from "./app"

const broken = vi.hoisted(() => ({
  cards: false,
  question: false,
  chat: false,
}))

vi.mock("../../conversation/ui/message-content", async (original) => {
  const real = await original<{ MessageContentView: typeof MessageContentView }>()
  return {
    ...real,
    MessageContentView: (props: ComponentProps<typeof MessageContentView>) => {
      if (JSON.stringify(props.content).includes("BOOM"))
        throw new Error("This message cannot be drawn.")
      return createElement(real.MessageContentView, props)
    },
  }
})
vi.mock("../../conversation/ui/use-views-in-sight", async (original) => {
  const real = await original<{ useViewsInSight: typeof useViewsInSight }>()
  return {
    useViewsInSight: (...given: Parameters<typeof useViewsInSight>) => {
      if (broken.cards) throw new Error("This card cannot be drawn.")
      return real.useViewsInSight(...given)
    },
  }
})
vi.mock("../../conversation/ui/quote-selection", async (original) => {
  const real = await original<{ QuoteSelection: typeof QuoteSelection }>()
  return {
    ...real,
    QuoteSelection: (props: ComponentProps<typeof QuoteSelection>) => {
      if (broken.chat) throw new Error("This chat cannot be drawn.")
      return createElement(real.QuoteSelection, props)
    },
  }
})
vi.mock("./access-ask", async (original) => {
  const real = await original<{ PanelAccessAsk: typeof PanelAccessAsk }>()
  return {
    PanelAccessAsk: (props: ComponentProps<typeof PanelAccessAsk>) => {
      if (broken.question) throw new Error("This question cannot be drawn.")
      return createElement(real.PanelAccessAsk, props)
    },
  }
})

class Observer {
  observe() {}
  unobserve() {}
  disconnect() {}
}

it.each(["message", "card", "question", "chat"])(
  "[SAFETYNET-003|test|one-bad-%s] the panel stays around one it cannot draw",
  async (what) => {
    broken.cards = what === "card"
    broken.question = what === "question"
    broken.chat = what === "chat"
    vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
    vi.stubGlobal("ResizeObserver", Observer)
    vi.stubGlobal("IntersectionObserver", Observer)
    vi.stubGlobal("matchMedia", (media: string) => ({
      matches: false,
      media,
      addEventListener() {},
      removeEventListener() {},
    }))
    vi.spyOn(console, "error").mockImplementation(() => {})
    Element.prototype.animate ??= () =>
      ({
        finished: Promise.resolve(),
        cancel() {},
        addEventListener() {},
        removeEventListener() {},
      }) as unknown as Animation
    Element.prototype.scrollTo ??= () => {}
    Element.prototype.scrollIntoView ??= () => {}
    const store = makeStore(createDependencies({ conversation: scenarioEffects("echo") }))
    const host = document.createElement("div")
    document.body.append(host)
    const root = createRoot(host, { onCaughtError: () => {} })
    await act(async () =>
      root.render(
        createElement(
          RootBoundary,
          null,
          createElement(Provider, {
            store,
            children: createElement(ClockProvider, {
              now: () => 1000,
              elapsed: () => 1000,
              children: createElement(App, {
                attachmentResources: createAttachmentResources(),
                canChoosePaths: false,
                digest: async () => "d",
                openPillStorage: () => window.localStorage,
                followConversationChoices: () => () => {},
              }),
            }),
          }),
        ),
      ),
    )
    const say = (text: string) =>
      act(async () => {
        await store.dispatch(sendDraft({ content: textContent(text) }))
      })
    await say("a healthy neighbour")
    await say("hello BOOM")
    const notes = [...host.querySelectorAll("[data-not-shown]")]
    expect(new Set(notes.map((each) => each.getAttribute("data-not-shown")))).toEqual(
      new Set(what === "chat" ? ["chat"] : ["message", what]),
    )
    if (what !== "chat") expect(host.textContent).toContain("a healthy neighbour")
    expect(host.querySelector(".nessa-composer")).not.toBeNull()
    const messages = host.querySelector<HTMLElement>('button[aria-label="Messages"]')
    await act(async () => messages?.click())
    expect(document.getElementById("chat-tab-panel-nessa:messages")).not.toBeNull()
    expect(host.querySelector('[data-not-shown="chat"]')).toBeNull()
    await act(async () => root.unmount())
    host.remove()
  },
)
