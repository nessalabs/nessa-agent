// @vitest-environment jsdom
import * as React from "react"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { AgentsListResult } from "@nessa/client/internal"
import { ComposerModelPicker } from "./composer-model-picker"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let container: HTMLDivElement
let root: Root

beforeEach(() => {
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
})

afterEach(() => {
  act(() => root.unmount())
  container.remove()
  document.body.innerHTML = ""
})

const model = (modelId: string, displayName: string, tokens: number) => ({
  modelId,
  displayName,
  maxContextWindowTokens: tokens,
  reasoning: true,
  imageInput: true,
  effortLevels: [],
  startLevels: [],
  fastMode: false,
  approvalModes: [],
})

const catalog: AgentsListResult = {
  defaultAgent: "claude",
  nativeHooks: { claude: "off", codex: "off" },
  catalog: { revision: 1, source: "baseline", overrideState: "none" },
  snapshotId: 1,
  gatewayEpoch: "0123456789abcdef0123456789abcdef",
  launchSources: [],
  runtimes: [],
  items: [
    {
      agent: "claude",
      launchSource: "default",
      defaultModel: "claude-sonnet-5",
      models: [
        model("claude-opus-5", "Opus 5", 1_000_000),
        model("claude-sonnet-5", "Sonnet 5", 1_000_000),
      ],
    },
    {
      agent: "codex",
      launchSource: "default",
      defaultModel: "gpt-5.6-terra",
      models: [model("gpt-5.6-terra", "GPT-5.6 Terra", 1_050_000)],
    },
    {
      agent: "nova",
      launchSource: "default",
      defaultModel: "nova-1",
      models: [model("nova-1", "Nova One", 512_000)],
    },
  ],
}

function render(onChoose = vi.fn(), shown = catalog) {
  act(() => {
    root.render(
      <ComposerModelPicker
        catalog={shown}
        value={{ agent: "claude", model: "claude-sonnet-5" }}
        onChoose={onChoose}
      />,
    )
  })
  return onChoose
}

function trigger() {
  const button = container.querySelector<HTMLButtonElement>(
    '[data-slot="model-picker-trigger"]',
  )
  if (!button) throw new Error("no trigger")
  return button
}

function open() {
  act(() => {
    trigger().dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0 }))
    trigger().click()
  })
}

it("shows only the agent's mark, and names the model for a tooltip and a reader", () => {
  render()

  expect(trigger().getAttribute("aria-label")).toBe("Model: Sonnet 5")
  const hint = container.querySelector('[data-slot="model-hint"]')
  expect(hint?.textContent).toBe("Sonnet 5")
  expect(hint?.querySelector("svg path")).not.toBeNull()
  expect(hint?.getAttribute("aria-hidden")).toBe("true")
  expect(container.querySelector("[title]")).toBeNull()
  expect(trigger().querySelector("svg path")).not.toBeNull()
})

it("keeps the model's name away once the mark is pressed, until the pointer leaves", () => {
  render()
  const wrapper = container.querySelector<HTMLElement>(".nessa-model-hint")
  if (!wrapper) throw new Error("no model hint")
  expect(wrapper.hasAttribute("data-dismissed")).toBe(false)

  open()
  act(() => {
    document.body.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
    )
  })
  expect(wrapper.hasAttribute("data-dismissed")).toBe(true)

  act(() => {
    wrapper.dispatchEvent(
      new PointerEvent("pointerout", { bubbles: true, relatedTarget: document.body }),
    )
  })
  expect(wrapper.hasAttribute("data-dismissed")).toBe(false)

  open()
  expect(wrapper.hasAttribute("data-dismissed")).toBe(true)
  act(() => {
    wrapper.dispatchEvent(
      new PointerEvent("pointerover", { bubbles: true, relatedTarget: document.body }),
    )
  })
  expect(wrapper.hasAttribute("data-dismissed")).toBe(false)
})

it("offers a tab per agent the gateway runs, naming an unlisted one by its id", () => {
  render()
  open()

  const tabs = [...document.body.querySelectorAll('[role="tab"]')]
  expect(tabs.map((tab) => tab.getAttribute("aria-label") ?? tab.textContent)).toEqual([
    "Claude",
    "Codex",
    "nova",
  ])
})

it("labels the published maximum instead of implying it is Nessa's budget", () => {
  render()
  open()

  expect(document.body.textContent).toContain("Opus 51M model max")
  expect(document.body.textContent).not.toContain("1.1M")
})

it("hands back the agent and model that were picked", () => {
  const onChoose = render()
  open()

  const option = [...document.body.querySelectorAll<HTMLElement>('[role="option"]')].find(
    (item) => item.textContent?.startsWith("Opus 5"),
  )
  if (!option) throw new Error("no Opus option")
  act(() => option.click())

  expect(onChoose).toHaveBeenCalledExactlyOnceWith({
    agent: "claude",
    model: "claude-opus-5",
  })
})

function pick(label: string) {
  const option = [...document.body.querySelectorAll<HTMLElement>('[role="option"]')].find(
    (item) => item.textContent?.startsWith(label),
  )
  if (!option) throw new Error(`no ${label} option`)
  act(() => option.click())
}

it("does nothing when the model already in use is picked again", () => {
  const onChoose = render()
  open()
  pick("Sonnet 5")

  expect(onChoose).not.toHaveBeenCalled()
})

it("names a model the catalog does not list, with its agent's mark, instead of a blank", () => {
  act(() => {
    root.render(
      <ComposerModelPicker
        catalog={catalog}
        value={{ agent: "claude", model: "claude-retired-4" }}
        valueName="Retired 4"
        onChoose={() => {}}
      />,
    )
  })

  expect(trigger().getAttribute("aria-label")).toBe("Model: Retired 4")
  expect(trigger().querySelector("svg path")).not.toBeNull()
  open()
  expect(document.body.textContent).toContain("Retired 4Not in this gateway's list")
})

it("names a model by its id when neither the catalog nor the gateway names it", () => {
  act(() => {
    root.render(
      <ComposerModelPicker
        catalog={catalog}
        value={{ agent: "someone", model: "their-model" }}
        onChoose={() => {}}
      />,
    )
  })

  expect(trigger().getAttribute("aria-label")).toBe("Model: their-model")
})

it("relies on the trigger's order: mark, then label, then chevron", () => {
  render()
  const children = [...trigger().children]
  expect(children[0]?.tagName).toBe("SPAN")
  expect(children[0]?.querySelector("svg")).not.toBeNull()
  expect(children[1]?.tagName).toBe("SPAN")
  expect(children[1]?.textContent).toBe("Sonnet 5")
  expect(children.at(-1)?.tagName.toLowerCase()).toBe("svg")
  expect(trigger().className).toContain("[&>span:nth-of-type(2)]:sr-only")
})

it("marks an agent this run starts from its mock, on the mark and in its name", () => {
  const mocked: AgentsListResult = {
    ...catalog,
    items: catalog.items.map((entry) =>
      entry.agent === "claude" ? { ...entry, launchSource: "mock" } : entry,
    ),
  }
  act(() => {
    root.render(
      <ComposerModelPicker
        catalog={mocked}
        value={{ agent: "claude", model: "claude-sonnet-5" }}
        onChoose={vi.fn()}
      />,
    )
  })
  expect(container.querySelector(".nessa-model-hint")?.hasAttribute("data-mock")).toBe(
    true,
  )
  expect(trigger().getAttribute("aria-label")).toBe("Model: Sonnet 5, mock agent")
  expect(container.querySelector('[data-slot="model-hint"]')?.textContent).toBe(
    "Sonnet 5 · Mock",
  )
})

it("wears no mock mark for an agent started from its own program", () => {
  render()
  expect(container.querySelector(".nessa-model-hint")?.hasAttribute("data-mock")).toBe(
    false,
  )
})

it("leaves out what the agent no longer lists, and keeps the one in use (CATALOG-038)", () => {
  const [claude, ...others] = catalog.items
  render(vi.fn(), {
    ...catalog,
    items: [
      {
        ...claude,
        models: [
          model("claude-fable-5-2", "Fable 5.2", 1_000_000),
          ...claude.models.map((each) => ({ ...each, unlisted: true as const })),
        ],
      },
      ...others,
    ],
  })
  open()

  expect(trigger().getAttribute("aria-label")).toBe("Model: Sonnet 5")
  expect(document.body.textContent).toContain("Fable 5.2")
  expect(document.body.textContent).not.toContain("Opus 5")
})
