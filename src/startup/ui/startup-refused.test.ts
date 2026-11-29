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
const idle: InstallSnapshot = { state: "idle", revision: 0 }
const copying: InstallSnapshot = { state: "copying", revision: 1 }

function observeIdle(after: number | null): Promise<InstallSnapshot> {
  return after === null ? Promise.resolve(idle) : new Promise(() => {})
}

function deferredSnapshot() {
  let resolve!: (snapshot: InstallSnapshot) => void
  const promise = new Promise<InstallSnapshot>((deliver) => {
    resolve = deliver
  })
  return { promise, resolve }
}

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
        observeInstall: observeIdle,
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
        observeInstall: observeIdle,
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
        observeInstall: observeIdle,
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
  expect(move).toHaveBeenCalledWith(0)
  expect(
    [...container.querySelectorAll("button")].map((control) => control.textContent),
  ).toEqual(["Cancel", "Check status"])
  expect(container.querySelector("button")?.disabled).toBe(false)
  await React.act(async () => settle(snapshot("installed")))
  expect(container.textContent).toContain("Nessa is in Applications")
  expect(container.querySelector("[data-nessa-startup-install-action]")).toBeNull()
  expect(quit).not.toHaveBeenCalled()
  await React.act(async () => root.unmount())
})

it("ignores a retired observer and an older Move acknowledgement", async () => {
  const container = document.createElement("div")
  const root = createRoot(container)
  const moveReply = deferredSnapshot()
  const oldRead = deferredSnapshot()
  const freshRead = deferredSnapshot()
  const move = vi.fn(() => moveReply.promise)
  const observeInstall = vi
    .fn()
    .mockResolvedValueOnce(idle)
    .mockReturnValueOnce(oldRead.promise)
    .mockReturnValueOnce(freshRead.promise)
  await React.act(async () =>
    root.render(
      React.createElement(StartupRefused, {
        startup: { state: "install-required" },
        onTryAgain: vi.fn(),
        onQuit: vi.fn(),
        onMoveToApplications: move,
        observeInstall,
      }),
    ),
  )
  await React.act(async () => container.querySelectorAll("button")[1]?.click())
  const check = container.querySelectorAll("button")[1]
  expect(check?.textContent).toBe("Check status")
  await React.act(async () => check?.click())
  await React.act(async () => oldRead.resolve(snapshot("existing")))
  expect(container.querySelectorAll("button")[1]?.textContent).toBe("Check status")
  expect(observeInstall).toHaveBeenCalledTimes(3)
  await React.act(async () => freshRead.resolve(snapshot("installed")))
  await React.act(async () => moveReply.resolve(copying))
  expect(container.querySelector("button")?.textContent).toBe("Done")
  expect(move).toHaveBeenCalledExactlyOnceWith(0)
  await React.act(async () => root.unmount())
})

it("keeps a confirmed failure visible and only offers retry after reconnection", async () => {
  const container = document.createElement("div")
  const root = createRoot(container)
  const reply = deferredSnapshot()
  const blockedRead = deferredSnapshot()
  const failed = snapshot("failed")
  const move = vi
    .fn()
    .mockReturnValueOnce(reply.promise)
    .mockImplementation(() => new Promise(() => {}))
  const observeInstall = vi
    .fn()
    .mockResolvedValueOnce(idle)
    .mockImplementationOnce(() => new Promise(() => {}))
    .mockReturnValueOnce(blockedRead.promise)
    .mockResolvedValueOnce(failed)
    .mockImplementation(() => new Promise(() => {}))
  await React.act(async () =>
    root.render(
      React.createElement(StartupRefused, {
        startup: { state: "install-required" },
        onTryAgain: vi.fn(),
        onQuit: vi.fn(),
        onMoveToApplications: move,
        observeInstall,
      }),
    ),
  )
  const action = () => container.querySelectorAll("button")[1]
  await React.act(async () => action()?.click())
  await React.act(async () => action()?.click())
  await React.act(async () => reply.resolve(failed))
  expect(container.querySelector('[role="status"]')?.textContent).toBe(
    "Nessa couldn’t be copied. Cancel and drag it into Applications in Finder.",
  )
  expect(container.querySelector("button")?.disabled).toBe(false)
  expect(action()?.textContent).toBe("Check status")
  expect(action()?.disabled).toBe(false)
  expect(move).toHaveBeenCalledExactlyOnceWith(0)
  await React.act(async () => action()?.click())
  expect(action()?.textContent).toBe("Move to Applications")
  expect(container.querySelector('[role="status"]')?.textContent).toBe(
    "Nessa couldn’t be copied. You can try Move to Applications again.",
  )
  await React.act(async () => action()?.click())
  expect(move.mock.calls).toEqual([[0], [2]])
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
    const [cancel, check] = container.querySelectorAll("button")
    expect(cancel?.disabled).toBe(true)
    expect(check?.textContent).toBe("Check status")
    expect(check?.disabled).toBe(false)
    await React.act(async () => deliverSettlement(snapshot("installed")))
    expect(container.querySelector("button")?.textContent).toBe("Done")
    expect(move).toHaveBeenCalledOnce()
    expect(observeInstall).toHaveBeenLastCalledWith(1)
    await React.act(async () => restored.unmount())
  },
)

it.each([true, false])(
  "checks status without repeating Move after observation loss (reply first: %s)",
  async (replyFirst) => {
    const container = document.createElement("div")
    const root = createRoot(container)
    let reply!: (state: InstallSnapshot) => void
    let loseObservation!: (error: Error) => void
    const move = vi.fn(
      () =>
        new Promise<InstallSnapshot>((resolve) => {
          reply = resolve
        }),
    )
    const observe = vi
      .fn()
      .mockResolvedValueOnce(idle)
      .mockImplementationOnce(
        () =>
          new Promise((_resolve, reject) => {
            loseObservation = reject
          }),
      )
      .mockResolvedValueOnce(snapshot("installed"))
    await React.act(async () =>
      root.render(
        React.createElement(StartupRefused, {
          startup: { state: "install-required" },
          onTryAgain: vi.fn(),
          onQuit: vi.fn(),
          onMoveToApplications: move,
          observeInstall: observe,
        }),
      ),
    )
    await React.act(async () => container.querySelectorAll("button")[1]?.click())
    if (replyFirst) await React.act(async () => reply(copying))
    await React.act(async () => loseObservation(new Error("IPC lost")))
    if (!replyFirst) await React.act(async () => reply(copying))
    const check = container.querySelectorAll("button")[1]
    expect(check?.textContent).toBe("Check status")
    await React.act(async () => check?.click())
    expect(container.querySelector("button")?.textContent).toBe("Done")
    expect(move).toHaveBeenCalledExactlyOnceWith(0)
    expect(observe).toHaveBeenLastCalledWith(null)
    await React.act(async () => root.unmount())
  },
)

it("offers Finder guidance without a Move button when native copy authority is absent", async () => {
  const container = document.createElement("div")
  const root = createRoot(container)
  const move = vi.fn()
  await React.act(async () =>
    root.render(
      React.createElement(StartupRefused, {
        startup: { state: "install-required" },
        onTryAgain: vi.fn(),
        onQuit: vi.fn(),
        onMoveToApplications: move,
        observeInstall: async () => null,
      }),
    ),
  )
  expect(container.textContent).toContain("Drag Nessa into Applications in Finder")
  expect(
    [...container.querySelectorAll("button")].map((button) => button.textContent),
  ).toEqual(["Cancel"])
  expect(move).not.toHaveBeenCalled()
  await React.act(async () => root.unmount())
})

it.each([
  ["existing", "It wasn’t replaced.", false],
  ["uncertain", "Check Applications before trying again.", false],
  ["failed", "Nessa couldn’t be copied. You can try Move to Applications again.", true],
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
        observeInstall: observeIdle,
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
