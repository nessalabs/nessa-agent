// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { AgentApiKeySaveUncertain, type AgentReadinessAnswer } from "../application/ports"
import {
  AgentSetupProvider,
  RefusedAgentSetup,
  SelectedAgentSetup,
  type AgentSetupSource,
} from "./selected-agent-setup"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })
let root: Root
let container: HTMLDivElement
beforeEach(() => {
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
})
afterEach(async () => {
  await React.act(async () => root.unmount())
  container.remove()
})
function source(
  readiness:
    | "ready"
    | "not-installed"
    | "needs-authentication"
    | "not-configured"
    | "unverified" = "not-installed",
) {
  return {
    readiness: {
      read: vi.fn(async (): Promise<AgentReadinessAnswer> => ({
        ok: true,
        agents: { claude: readiness, codex: "not-installed" },
      })),
    },
    signIn: vi.fn(async () => {}),
    loginAvailable: vi.fn(async () => true),
  }
}
async function render(
  value: AgentSetupSource | undefined,
  agent = "claude",
  recovery = true,
) {
  await React.act(async () =>
    root.render(
      <AgentSetupProvider source={value}>
        <SelectedAgentSetup agent={agent} recovery={recovery} />
      </AgentSetupProvider>,
    ),
  )
}
function button(text: string) {
  const found = [...container.querySelectorAll("button")].find(
    (item) =>
      item.textContent?.includes(text) || item.getAttribute("aria-label") === text,
  )
  if (!found) throw new Error(`Missing ${text}`)
  return found
}

it("[AGENTMISS-001|test|short-card] says a missing agent is not installed in a few words, with its mark, Retry and Close only", async () => {
  const value = source()
  await render(value)
  const card = container.querySelector(".agent-mark-card")
  expect(card?.querySelector("h3")?.textContent).toBe("Claude isn’t installed")
  expect(card?.querySelector(".agent-mark-card-mark svg")).not.toBeNull()
  expect(card?.querySelector(".agent-mark-card-text p")).toBeNull()
  expect(
    [...container.querySelectorAll("button")].map(
      (each) => each.textContent || each.getAttribute("aria-label"),
    ),
  ).toEqual(["Retry", "Close"])
  expect(container.textContent).not.toContain("Download")
  expect(container.textContent).not.toContain("Codex")
})

it("[AGENTMISS-001|test|no-swap] draws no card before the first answer, then the sign-in card on the same frame", async () => {
  const value = source("needs-authentication")
  let answer: (value: AgentReadinessAnswer) => void = () => undefined
  value.readiness.read.mockImplementation(
    () => new Promise<AgentReadinessAnswer>((resolve) => (answer = resolve)),
  )
  await render(value)
  expect(container.textContent).toBe("")
  await React.act(async () =>
    answer({ ok: true, agents: { claude: "needs-authentication" } }),
  )
  expect(container.querySelector(".agent-mark-card h3")?.textContent).toBe(
    "Claude isn’t signed in",
  )
  expect(button("Sign in")).toBeDefined()
})

it("[AGENTMISS-001|test|retry-keeps-frame] keeps the card's words while Retry reads again, with Retry held", async () => {
  const value = source()
  await render(value)
  let answer: (value: AgentReadinessAnswer) => void = () => undefined
  value.readiness.read.mockImplementation(
    () => new Promise<AgentReadinessAnswer>((resolve) => (answer = resolve)),
  )
  await React.act(async () => button("Retry").click())
  expect(container.querySelector(".agent-mark-card h3")?.textContent).toBe(
    "Claude isn’t installed",
  )
  expect(button("Retry").disabled).toBe(true)
  await React.act(async () => answer({ ok: true, agents: { claude: "ready" } }))
  expect(container.textContent).toBe("")
})

it("[AGENTMISS-001|test|spoken] keeps one live region from the start, so a reader hears the title when it arrives", async () => {
  const value = source()
  let answer: (value: AgentReadinessAnswer) => void = () => undefined
  value.readiness.read.mockImplementation(
    () => new Promise<AgentReadinessAnswer>((resolve) => (answer = resolve)),
  )
  await render(value)
  const region = container.querySelector('[role="status"]')
  expect(region?.textContent).toBe("")
  await React.act(async () => answer({ ok: true, agents: { claude: "not-installed" } }))
  expect(container.querySelector('[role="status"]')).toBe(region)
  expect(region?.textContent).toBe("Claude isn’t installed")
})

it("[AGENTMISS-002|test|sign-in-button] makes Sign in the one strong action on the same frame, with Retry and Close quiet", async () => {
  await render(source("needs-authentication"))
  const card = container.querySelector(".agent-mark-card")
  expect(card?.querySelector("h3")?.textContent).toBe("Claude isn’t signed in")
  const actions = [...(card?.querySelectorAll(".agent-mark-card-actions button") ?? [])]
  expect(
    actions.map((each) => each.textContent || each.getAttribute("aria-label")),
  ).toEqual(["Sign in", "Retry", "Close"])
  expect(card?.querySelector(".agent-mark-card-close")?.getAttribute("aria-label")).toBe(
    "Close",
  )
  expect(actions.filter((each) => each.classList.contains("is-primary"))).toEqual([
    actions[0],
  ])
  expect(actions.slice(1, -1).every((each) => each.classList.contains("is-quiet"))).toBe(
    true,
  )
})

it("[AGENTMISS-001|test|any-agent] gives any described agent the same short card, in its own mark", async () => {
  const value = source()
  await render(value, "codex")
  const card = container.querySelector(".agent-mark-card")
  expect(card?.querySelector("h3")?.textContent).toBe("Codex isn’t installed")
  expect(card?.querySelector(".agent-mark-card-mark svg")).not.toBeNull()
})

it("[AGENTMISS-003|test|unverified-card] says a found agent couldn’t be verified, not that it is missing", async () => {
  await render(source("unverified"))
  const card = container.querySelector(".agent-mark-card")
  expect(card?.querySelector("h3")?.textContent).toBe("Couldn’t verify Claude")
  expect(container.textContent).not.toContain("isn’t installed")
  expect(button("Retry")).toBeDefined()
  expect(button("Close")).toBeDefined()
  expect(container.querySelectorAll(".agent-mark-card button")).toHaveLength(2)
})

it("reads readiness again on retry once the agent is installed", async () => {
  const value = source()
  await render(value)
  value.readiness.read.mockResolvedValue({
    ok: true,
    agents: { claude: "needs-authentication" },
  })
  await React.act(async () => button("Retry").click())
  expect(button("Sign in")).toBeDefined()
  expect(value.signIn).not.toHaveBeenCalled()
})

it("does not infer a missing runtime when readiness is ready or not configured", async () => {
  await render(source("ready"))
  expect(container.textContent).toBe("")
  expect(container.textContent).not.toContain("isn’t installed")
  await render(source("not-configured"))
  expect(container.textContent).toContain("Claude can’t run here")
  expect(container.textContent).not.toContain("isn’t installed")
})

it("keeps authentication separate from login launch acknowledgement", async () => {
  const value = source("needs-authentication")
  await render(value)
  await React.act(async () => button("Sign in").click())
  expect(value.signIn).toHaveBeenCalledExactlyOnceWith("claude")
  expect(container.textContent).toContain("Claude isn’t signed in")
})

it("does not turn unknown readiness into a missing runtime or show native setup without composition", async () => {
  const value = source()
  value.readiness.read.mockResolvedValue({ ok: false, reason: "unreachable" })
  await render(value)
  expect(container.textContent).toContain("Couldn’t check")
  expect(container.textContent).not.toContain("isn’t installed")
  await render(undefined)
  expect(container.textContent).toBe("")
})

it("retires the first-use hint once the agent is ready", async () => {
  const value = source()
  await render(value, "claude", false)
  expect(container.textContent).toContain("isn’t installed")
  value.readiness.read.mockResolvedValue({ ok: true, agents: { claude: "ready" } })
  await React.act(async () => button("Retry").click())
  expect(container.textContent).toBe("")
})

it("does not hold a missing-runtime answer behind an unanswered login capability probe", async () => {
  const value = source()
  value.loginAvailable.mockImplementation(() => new Promise(() => {}))
  await render(value)
  expect(button("Retry").disabled).toBe(false)
  expect(container.textContent).not.toContain("Checking Claude")
})

async function saveKey(value: string) {
  const input = container.querySelector("input") as HTMLInputElement
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
  await React.act(async () => {
    setter?.call(input, value)
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await React.act(async () => {
    container
      .querySelector("form")
      ?.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }))
  })
  return input
}

it.each([true, false])(
  "retains failed key audit evidence after readiness retires the form (recovery %s)",
  async (recovery) => {
    const value = source()
    value.readiness.read.mockResolvedValue({
      ok: true,
      agents: { opencode: "needs-authentication" },
    })
    const save = vi.fn(async () => ({ status: "saved-audit-failed" as const }))
    await render({ ...value, apiKeys: { save } }, "opencode", recovery)
    expect(container.querySelector("input")?.type).toBe("password")
    expect(container.textContent).toContain("messages may be metered")
    value.readiness.read.mockResolvedValue({ ok: true, agents: { opencode: "ready" } })
    await saveKey("fixture-private-key")
    expect(save).toHaveBeenCalledExactlyOnceWith("opencode", "fixture-private-key")
    expect(container.querySelector("input")).toBeNull()
    expect(container.textContent).toContain(
      "The key was saved, but Nessa could not record its security audit record",
    )
    expect(container.textContent).not.toContain("fixture-private-key")
  },
)

it("keeps an uncertain OpenCode key and its independent failed audit fact", async () => {
  const value = source()
  value.readiness.read.mockResolvedValue({
    ok: true,
    agents: { opencode: "needs-authentication" },
  })
  const save = vi.fn(async () => {
    throw new AgentApiKeySaveUncertain("failed")
  })
  await render({ ...value, apiKeys: { save } }, "opencode")
  const input = await saveKey("fixture-private-key")
  expect(input.value).toBe("fixture-private-key")
  expect(container.textContent).toContain("could not confirm whether this key was saved")
  expect(container.textContent).toContain(
    "could not confirm the key save or record its security audit outcome",
  )
  expect(container.textContent).not.toContain("fixture-private-key")
})

it("gives simultaneous recovery forms distinct accessible labels and hints", async () => {
  const value = source()
  value.readiness.read.mockResolvedValue({
    ok: true,
    agents: { opencode: "needs-authentication" },
  })
  const setup = {
    ...value,
    apiKeys: { save: vi.fn(async () => ({ status: "saved" as const })) },
  }
  await React.act(async () =>
    root.render(
      <AgentSetupProvider source={setup}>
        <SelectedAgentSetup agent="opencode" recovery />
        <SelectedAgentSetup agent="opencode" recovery />
      </AgentSetupProvider>,
    ),
  )
  const inputs = [...container.querySelectorAll("input")]
  expect(inputs).toHaveLength(2)
  expect(new Set(inputs.map((input) => input.id)).size).toBe(2)
  for (const input of inputs) {
    expect(
      [...container.querySelectorAll("label")].some(
        (label) => label.htmlFor === input.id,
      ),
    ).toBe(true)
    expect(
      container.querySelector(`[id="${input.getAttribute("aria-describedby")}"]`),
    ).not.toBeNull()
  }
})

it("offers Claude key entry where this host cannot open Claude's sign-in", async () => {
  const value = source("needs-authentication")
  value.loginAvailable.mockResolvedValue(false)
  const save = vi.fn(async () => ({ status: "saved" as const }))
  await render({ ...value, apiKeys: { save } })
  expect(container.querySelector("input")?.type).toBe("password")
  expect(container.textContent).not.toContain("Sign in")
  await saveKey("fixture-private-key")
  expect(save).toHaveBeenCalledExactlyOnceWith("claude", "fixture-private-key")
})

it("offers Claude sign-in, not key entry, where the host can open it", async () => {
  const value = source("needs-authentication")
  await render({ ...value, apiKeys: { save: vi.fn() } })
  expect(container.textContent).toContain("Sign in")
  expect(container.querySelector("input")).toBeNull()
})

it("[KIROSI-004|test|own-login] offers Kiro's own sign-in first and its key form beneath", async () => {
  const value = source()
  value.readiness.read.mockResolvedValue({
    ok: true,
    agents: { kiro: "needs-authentication" },
  })
  const save = vi.fn(async () => ({ status: "saved" as const }))
  await render({ ...value, apiKeys: { save } }, "kiro", false)
  const signIn = button("Sign in")
  expect(container.querySelector("input")).toBeNull()
  await React.act(async () => button("Use an API key instead").click())
  expect(container.querySelector("input")?.type).toBe("password")
  expect(container.textContent).toContain("Kiro teams and pro accounts")
  const key = container.querySelector("input")
  if (!key) throw new Error("Missing key form")
  expect(
    signIn.compareDocumentPosition(key) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy()
  await React.act(async () => signIn.click())
  expect(value.signIn).toHaveBeenCalledExactlyOnceWith("kiro")
  await saveKey("fixture-private-key")
  expect(save).toHaveBeenCalledExactlyOnceWith("kiro", "fixture-private-key")
})

it("[KIROSI-004|test|no-terminal] gives Kiro the key form directly where the host cannot open its sign-in", async () => {
  const value = source()
  value.readiness.read.mockResolvedValue({
    ok: true,
    agents: { kiro: "needs-authentication" },
  })
  value.loginAvailable.mockResolvedValue(false)
  await render({ ...value, apiKeys: { save: vi.fn() } }, "kiro", false)
  expect(container.querySelector("input")?.type).toBe("password")
  expect(container.textContent).not.toContain("Use an API key instead")
})

it("[KIROSI-004|test|key-only] keeps an agent that signs in only with a key on the key form", async () => {
  const value = source()
  value.readiness.read.mockResolvedValue({
    ok: true,
    agents: { opencode: "needs-authentication" },
  })
  await render({ ...value, apiKeys: { save: vi.fn() } }, "opencode", false)
  expect(container.querySelector("input")?.type).toBe("password")
  expect(container.textContent).not.toContain("Sign in")
})

it("[KIROSI-006|test|close] closes the card from the Close icon button to the right of Retry", async () => {
  const value = source("needs-authentication")
  await render(value)
  const actions = [...container.querySelectorAll(".agent-mark-card-actions button")].map(
    (item) => item.textContent || item.getAttribute("aria-label"),
  )
  expect(actions.slice(-2)).toEqual(["Retry", "Close"])
  await React.act(async () => button("Close").click())
  expect(container.querySelector('[aria-label="Claude setup"]')).toBeNull()
  await render(value)
  expect(container.querySelector('[aria-label="Claude setup"]')).toBeNull()
})

it("[KIROSI-006|test|other-agent] shows another agent's card after one is closed", async () => {
  const value = source("needs-authentication")
  value.readiness.read.mockResolvedValue({
    ok: true,
    agents: { claude: "needs-authentication", codex: "needs-authentication" },
  })
  await render(value)
  await React.act(async () => button("Close").click())
  await render(value, "codex")
  expect(container.querySelector('[aria-label="Codex setup"]')).not.toBeNull()
})

it("[KIROSI-005|test|refused-next] a refused message's card follows the chat's next agent", async () => {
  const value = source("needs-authentication")
  value.readiness.read.mockResolvedValue({
    ok: true,
    agents: { claude: "needs-authentication", codex: "ready" },
  })
  const show = (next: string | undefined) =>
    React.act(async () =>
      root.render(
        <AgentSetupProvider source={value}>
          <RefusedAgentSetup refused="claude" next={next} />
        </AgentSetupProvider>,
      ),
    )
  await show(undefined)
  expect(container.querySelector('[aria-label="Claude setup"]')).not.toBeNull()
  await show("codex")
  expect(container.querySelector('[aria-label="Claude setup"]')).toBeNull()
  expect(container.querySelector('[aria-label="Codex setup"]')).toBeNull()
  await show("claude")
  expect(container.querySelector('[aria-label="Claude setup"]')).not.toBeNull()
})
