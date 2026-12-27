// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"

import type { SetupHandoff } from "../../host"
import type { AgentReadinessSource } from "../application/ports"

const host = vi.hoisted(() => ({
  revealSetupWindow: vi.fn(async () => {}),
  finishSetupWindow: vi.fn(async (): Promise<SetupHandoff> => ({
    outcome: "no-native-host",
  })),
}))
vi.mock("../../host", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../host")>()),
  ...host,
}))
vi.mock("./sound", async (importOriginal) => ({
  ...(await importOriginal<typeof import("./sound")>()),
  playCue: vi.fn(),
  stopCue: vi.fn(),
}))

import { SetupGate } from "./setup-gate"
import { BrowserSetupGate } from "../../composition/browser-gate"

const bothReady: AgentReadinessSource = {
  read: async () => ({ ok: true, agents: { claude: "ready", codex: "ready" } }),
}

let container: HTMLDivElement
let root: Root

async function flush() {
  await React.act(async () => {
    await Promise.resolve()
  })
}

function control(name: string): HTMLButtonElement {
  const found = Array.from(container.querySelectorAll("button")).find(
    (candidate) =>
      candidate.textContent === name || candidate.getAttribute("aria-label") === name,
  )
  expect(found, `no ${name} control`).toBeDefined()
  return found!
}

async function press(name: string) {
  const target = control(name)
  await React.act(async () => {
    target.click()
  })
  await flush()
}

beforeEach(() => {
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    onchange: null,
    addEventListener: () => {},
    removeEventListener: () => {},
    addListener: () => {},
    removeListener: () => {},
    dispatchEvent: () => false,
  })) as unknown as typeof window.matchMedia
  Element.prototype.animate ??= (() => ({
    finished: Promise.resolve(),
    cancel: () => {},
    finish: () => {},
    addEventListener: () => {},
    removeEventListener: () => {},
  })) as unknown as typeof Element.prototype.animate
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
})

afterEach(async () => {
  await React.act(async () => root.unmount())
  container.remove()
  vi.clearAllMocks()
})

describe("setup on a surface that becomes the panel in place", () => {
  it("hands the agent it finished on to whoever takes over", async () => {
    const handedOver = vi.fn()
    await React.act(async () => {
      root.render(
        React.createElement(
          SetupGate,
          { agents: bothReady, onHandOver: handedOver },
          React.createElement("p", null, "the panel"),
        ),
      )
    })
    await flush()

    await press("Get started")
    await press("Codex")
    await press("Continue")
    expect(
      handedOver,
      "a choice made on the way out is not a decision",
    ).not.toHaveBeenCalled()

    await press("Skip this step")

    expect(handedOver).toHaveBeenCalledWith("codex")
    expect(container.textContent).toContain("the panel")
  })

  it("is wired that way by the composition that has no host, not only in principle", async () => {
    const rememberChosenAgent = vi.fn()
    await React.act(async () => {
      root.render(
        React.createElement(BrowserSetupGate, {
          dependencies: { agents: bothReady, rememberChosenAgent },
          children: React.createElement("p", null, "the panel"),
        }),
      )
    })
    await flush()

    await press("Get started")
    await press("Codex")
    await press("Continue")
    await press("Skip this step")

    expect(rememberChosenAgent).toHaveBeenCalledWith("codex")
    expect(container.textContent).toContain("the panel")
  })

  it("hands over nothing when setup was left rather than finished", async () => {
    const handedOver = vi.fn()
    await React.act(async () => {
      root.render(
        React.createElement(
          SetupGate,
          { agents: bothReady, onHandOver: handedOver },
          React.createElement("p", null, "the panel"),
        ),
      )
    })
    await flush()

    await press("Get started")
    await press("Codex")
    await React.act(async () => {
      document.dispatchEvent(
        new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
      )
    })
    await flush()

    expect(handedOver).not.toHaveBeenCalled()
  })
})
