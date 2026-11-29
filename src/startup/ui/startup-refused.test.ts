// @vitest-environment jsdom
import * as React from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, it, vi } from "vitest"
import { StartupRefused } from "./startup-refused"
import type { AppInstallOutcome, InstallSnapshot } from "../application/ports"

afterEach(() => {
  vi.restoreAllMocks()
})

const snapshot = (outcome: AppInstallOutcome): InstallSnapshot => ({
  revision: 2,
  state: "settled",
  outcome,
})

it("shows the calm screen, logs the reason, and restarts or quits from the icons", async () => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  vi.spyOn(console, "error").mockImplementation(() => {})
  const container = document.createElement("div")
  const root = createRoot(container)
  const tryAgain = vi.fn()
  const quit = vi.fn()
  const details = "settings could not be read: local storage must be private"
  await React.act(async () =>
    root.render(
      React.createElement(StartupRefused, {
        startup: { state: "refused", details },
        onTryAgain: tryAgain,
        onQuit: quit,
        onMoveToApplications: async () => snapshot("failed"),
        observeInstall: async () => null,
      }),
    ),
  )

  expect(container.querySelector("h1")).toBeNull()
  expect(container.querySelector("details")).toBeNull()
  expect(container.textContent).toContain("Nessa couldn’t start")
  expect(container.textContent).toContain("STARTUP_HOST")
  expect(container.querySelector("[data-nessa-startup-mark]")).toBeNull()
  expect(container.innerHTML).not.toContain("nessa-avatar")
  expect(container.textContent).not.toContain("local storage")
  expect(container.textContent).not.toContain("Try again")
  const logged = vi
    .mocked(console.error)
    .mock.calls.map((call) => call.map(String).join(" "))
    .join("\n")
  expect(logged).toContain("[nessa]")
  expect(logged).toContain("local storage must be private")

  const restart = container.querySelector<HTMLButtonElement>("[aria-label=Restart]")
  const quitButton = container.querySelector<HTMLButtonElement>("[aria-label=Quit]")
  expect(restart).toBeInstanceOf(HTMLButtonElement)
  expect(quitButton).toBeInstanceOf(HTMLButtonElement)
  await React.act(async () => restart?.click())
  expect(tryAgain).toHaveBeenCalledOnce()
  await React.act(async () => quitButton?.click())
  expect(quit).toHaveBeenCalledOnce()
  await React.act(async () => root.unmount())
})

it("shows only the install instruction, Cancel and Move to Applications", async () => {
  const container = document.createElement("div")
  const root = createRoot(container)
  const tryAgain = vi.fn()
  const quit = vi.fn()
  await React.act(async () =>
    root.render(
      React.createElement(StartupRefused, {
        startup: { state: "install-required" },
        onTryAgain: tryAgain,
        onQuit: quit,
        onMoveToApplications: async () => snapshot("failed"),
        observeInstall: async () => null,
      }),
    ),
  )
  expect(container.textContent).toContain("Move Nessa to Applications to continue.")
  const buttons = Array.from(container.querySelectorAll("button"))
  expect(buttons.map((button) => button.textContent)).toEqual([
    "Cancel",
    "Move to Applications",
  ])
  await React.act(async () => buttons[0]?.click())
  expect(tryAgain).not.toHaveBeenCalled()
  expect(quit).toHaveBeenCalledOnce()
  await React.act(async () => root.unmount())
})

it("keeps one copy in flight and does not imply a launch after installation", async () => {
  const container = document.createElement("div")
  const root = createRoot(container)
  let settle!: (status: InstallSnapshot) => void
  const pending = new Promise<InstallSnapshot>((resolve) => {
    settle = resolve
  })
  const move = vi.fn(() => pending)
  const quit = vi.fn()
  await React.act(async () =>
    root.render(
      React.createElement(StartupRefused, {
        startup: { state: "install-required" },
        onTryAgain: vi.fn(),
        onQuit: quit,
        onMoveToApplications: move,
        observeInstall: async () => null,
      }),
    ),
  )
  const button = container.querySelector<HTMLButtonElement>(
    "[data-nessa-startup-install-action]",
  )
  expect(button?.textContent).toBe("Move to Applications")
  await React.act(async () => {
    button?.click()
    button?.click()
  })
  expect(move).toHaveBeenCalledOnce()
  expect(button?.disabled).toBe(true)
  expect(container.querySelector("button")?.disabled).toBe(true)
  await React.act(async () => settle(snapshot("installed")))
  expect(container.textContent).toContain("Nessa is in Applications")
  expect(container.querySelector("[data-nessa-startup-install-action]")).toBeNull()
  expect(quit).not.toHaveBeenCalled()
  await React.act(async () => root.unmount())
})

it.each([false, true])(
  "rejoins after reload without requesting another copy (already admitted: %s)",
  async (alreadyAdmitted) => {
    const container = document.createElement("div")
    const move = vi.fn(() => new Promise<InstallSnapshot>(() => {}))
    let deliverAdmission!: (state: InstallSnapshot) => void
    let deliverSettlement!: (state: InstallSnapshot) => void
    const admission = new Promise<InstallSnapshot>((resolve) => {
      deliverAdmission = resolve
    })
    const settlement = new Promise<InstallSnapshot>((resolve) => {
      deliverSettlement = resolve
    })
    const idle: InstallSnapshot = { state: "idle", revision: 0 }
    const copying: InstallSnapshot = { state: "copying", revision: 1 }
    const observeInstall = vi
      .fn()
      .mockResolvedValueOnce(idle)
      .mockImplementationOnce(() => new Promise(() => {}))
      .mockResolvedValueOnce(alreadyAdmitted ? copying : idle)
      .mockImplementation((after: number | null) =>
        after === 0 ? admission : settlement,
      )
    const render = () =>
      React.createElement(StartupRefused, {
        startup: { state: "install-required" },
        onTryAgain: vi.fn(),
        onQuit: vi.fn(),
        onMoveToApplications: move,
        observeInstall,
      })
    const first = createRoot(container)
    await React.act(async () => first.render(render()))
    await React.act(async () => container.querySelectorAll("button")[1]?.click())
    await React.act(async () => first.unmount())
    const restored = createRoot(container)
    await React.act(async () => restored.render(render()))
    expect(container.querySelector("button")?.disabled).toBe(alreadyAdmitted)
    if (!alreadyAdmitted) await React.act(async () => deliverAdmission(copying))
    expect(
      [...container.querySelectorAll("button")].every((button) => button.disabled),
    ).toBe(true)
    await React.act(async () => deliverSettlement(snapshot("installed")))
    expect(container.querySelector("button")?.textContent).toBe("Done")
    expect(move).toHaveBeenCalledOnce()
    expect(observeInstall).toHaveBeenLastCalledWith(1)
    await React.act(async () => restored.unmount())
  },
)

it.each([
  ["existing", "It wasn’t replaced.", false],
  ["uncertain", "Check Applications before trying again.", false],
  ["failed", "drag it into Applications in Finder.", true],
] as const)("shows recovery for a %s copy outcome", async (outcome, text, mayRetry) => {
  const container = document.createElement("div")
  const root = createRoot(container)
  await React.act(async () =>
    root.render(
      React.createElement(StartupRefused, {
        startup: { state: "install-required" },
        onTryAgain: vi.fn(),
        onQuit: vi.fn(),
        onMoveToApplications: async () => snapshot(outcome),
        observeInstall: async () => null,
      }),
    ),
  )
  const action = "[data-nessa-startup-install-action]"
  await React.act(async () => container.querySelector<HTMLButtonElement>(action)?.click())
  expect(container.textContent).toContain(text)
  expect(container.querySelector(action) !== null).toBe(mayRetry)
  expect(container.textContent).not.toContain("Nessa is in Applications.")
  await React.act(async () => root.unmount())
})
