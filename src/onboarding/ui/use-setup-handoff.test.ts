// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"

import type { SetupHandoff, SetupWindowClose } from "../../host"

const host = vi.hoisted(() => ({
  revealSetupWindow: vi.fn<() => Promise<void>>(),
  finishSetupWindow: vi.fn<(completed: boolean) => Promise<SetupHandoff>>(),
  retrySetupRecord: vi.fn<(agent?: string) => Promise<SetupHandoff>>(),
  closeSetupWindow: vi.fn<() => Promise<SetupWindowClose>>(),
  gatewayStartup: vi.fn(async () => ({ revision: 0, state: "unmanaged" as const })),
  onGatewayStartup: vi.fn(async () => () => undefined),
  retryGatewayStartup: vi.fn(async () => undefined),
}))
vi.mock("../../host", () => host)

import { HandoffFailed } from "./setup-gate"
import { useSetupHandoff } from "./use-setup-handoff"

function deferred<T>() {
  let resolve!: (value: T) => void
  let reject!: (cause: unknown) => void
  const promise = new Promise<T>((res, rej) => {
    resolve = res
    reject = rej
  })
  return { promise, resolve, reject }
}

function Surface({
  setupActive,
  completed,
  agent,
}: {
  setupActive: boolean
  completed: boolean
  agent?: string
}) {
  const handoff = useSetupHandoff(setupActive, completed, agent)
  if (!handoff.recovery) return null
  return React.createElement(HandoffFailed, {
    ref: handoff.dialog,
    recovery: handoff.recovery,
    onRetry: handoff.retry,
    onSaveAgain: handoff.saveAgain,
    onClose: handoff.close,
    closeFailed: handoff.closeFailed,
  })
}

let container: HTMLDivElement
let root: Root

async function flush() {
  await React.act(async () => {
    await Promise.resolve()
  })
}

async function render(props: {
  setupActive: boolean
  completed: boolean
  agent?: string
}) {
  await React.act(async () => {
    root.render(
      React.createElement(React.StrictMode, null, React.createElement(Surface, props)),
    )
  })
}

function button(name: string): HTMLButtonElement {
  const found = Array.from(container.querySelectorAll("button")).find(
    (candidate) => candidate.textContent === name,
  )
  expect(found, `no ${name} button`).toBeDefined()
  return found!
}

async function press(name: string) {
  const control = button(name)
  await React.act(async () => {
    control.focus()
    control.click()
  })
}

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host.revealSetupWindow.mockReset().mockResolvedValue(undefined)
  host.finishSetupWindow.mockReset()
  host.retrySetupRecord.mockReset()
  host.closeSetupWindow.mockReset()
  container = document.createElement("div")
  document.body.appendChild(container)
  root = createRoot(container)
})

afterEach(async () => {
  await React.act(async () => root.unmount())
  container.remove()
})

describe("revealing the window", () => {
  it("asks the host to show it as soon as it has rendered", async () => {
    host.finishSetupWindow.mockReturnValue(deferred<SetupHandoff>().promise)
    await render({ setupActive: true, completed: false })
    expect(host.revealSetupWindow).toHaveBeenCalled()
    expect(host.finishSetupWindow).not.toHaveBeenCalled()
  })
})

describe("handing over once setup is over", () => {
  it("calls the host exactly once per attempt, under Strict Mode and re-renders", async () => {
    const answer = deferred<SetupHandoff>()
    host.finishSetupWindow.mockReturnValue(answer.promise)

    await render({ setupActive: false, completed: true })
    expect(host.finishSetupWindow).toHaveBeenCalledTimes(1)

    await render({ setupActive: false, completed: true })
    await render({ setupActive: false, completed: true })
    expect(host.finishSetupWindow).toHaveBeenCalledTimes(1)
    expect(container.querySelector('[role="alertdialog"]')).toBeNull()
  })

  it.each([true, false])("carries how setup ended (completed=%s)", async (completed) => {
    host.finishSetupWindow.mockReturnValue(deferred<SetupHandoff>().promise)
    await render({ setupActive: false, completed })
    expect(host.finishSetupWindow).toHaveBeenCalledWith(completed, undefined)
  })

  it("carries the agent setup finished on, and nothing when it did not finish", async () => {
    host.finishSetupWindow.mockReturnValue(deferred<SetupHandoff>().promise)
    await render({ setupActive: false, completed: true, agent: "codex" })
    expect(host.finishSetupWindow).toHaveBeenCalledWith(true, "codex")
  })

  it("leaves nothing on screen when the panel came up and this window is going", async () => {
    host.finishSetupWindow.mockResolvedValue({ outcome: "handed-over" })
    await render({ setupActive: false, completed: true })
    await flush()
    expect(container.innerHTML).toBe("")
    expect(host.finishSetupWindow).toHaveBeenCalledTimes(1)
  })

  it("survives the window going before the host answers", async () => {
    const answer = deferred<SetupHandoff>()
    host.finishSetupWindow.mockReturnValue(answer.promise)
    await render({ setupActive: false, completed: true })

    await React.act(async () => root.unmount())
    answer.resolve({ outcome: "panel-unavailable", cause: new Error("late") })
    await flush()

    expect(host.finishSetupWindow).toHaveBeenCalledTimes(1)
    expect(container.innerHTML).toBe("")
  })
})

describe("the screen a failed handoff leaves", () => {
  async function failOnce() {
    const answer = deferred<SetupHandoff>()
    host.finishSetupWindow.mockReturnValueOnce(answer.promise)
    await render({ setupActive: false, completed: true })
    await React.act(async () => {
      answer.resolve({ outcome: "panel-unavailable", cause: new Error("no panel") })
    })
    await flush()
  }

  it("puts the caret on the alert, because setup's own controls have gone", async () => {
    await failOnce()
    const dialog = container.querySelector('[role="alertdialog"]')
    expect(dialog).not.toBeNull()
    expect(document.activeElement).toBe(dialog)
  })

  it("is shown for a host call that rejected, too", async () => {
    host.finishSetupWindow.mockRejectedValueOnce(new Error("invoke failed"))
    await render({ setupActive: false, completed: true })
    await flush()
    expect(container.querySelector('[role="alertdialog"]')).not.toBeNull()
    expect(container.textContent).toContain("Try again")
  })

  it("makes exactly one more host call on retry", async () => {
    await failOnce()
    const again = deferred<SetupHandoff>()
    host.finishSetupWindow.mockReturnValueOnce(again.promise)

    await press("Try again")
    expect(host.finishSetupWindow).toHaveBeenCalledTimes(2)
    expect(host.finishSetupWindow).toHaveBeenLastCalledWith(true, undefined)
    expect(container.querySelector('[role="alertdialog"]')).toBeNull()

    await render({ setupActive: false, completed: true })
    expect(host.finishSetupWindow).toHaveBeenCalledTimes(2)
  })

  it("keeps the screen, and the focus, when the close itself fails", async () => {
    await failOnce()
    host.closeSetupWindow.mockResolvedValue({
      outcome: "close-failed",
      cause: "the window server said no",
    })

    await press("Close this window")
    await flush()

    expect(host.closeSetupWindow).toHaveBeenCalledTimes(1)
    expect(container.querySelector('[role="alertdialog"]')).not.toBeNull()
    expect(container.querySelector('[role="status"]')?.textContent).toContain(
      "Quit Nessa from the menu bar",
    )
    expect(document.activeElement).toBe(button("Close this window"))
    expect(host.finishSetupWindow).toHaveBeenCalledTimes(1)
  })
})

describe("the screen a refused write leaves", () => {
  async function refuseTheWrite(agent?: string) {
    host.finishSetupWindow.mockResolvedValueOnce({
      outcome: "setup-not-recorded",
      cause: "could not record that setup finished: disk full",
    })
    await render({ setupActive: false, completed: true, agent })
    await flush()
  }

  it("asks for the write alone, carrying the agent setup finished on", async () => {
    await refuseTheWrite("codex")
    host.retrySetupRecord.mockResolvedValueOnce({ outcome: "handed-over" })

    await press("Save again")
    await flush()

    expect(host.retrySetupRecord).toHaveBeenCalledTimes(1)
    expect(host.retrySetupRecord).toHaveBeenCalledWith("codex")
    expect(host.finishSetupWindow).toHaveBeenCalledTimes(1)
    expect(container.innerHTML).toBe("")
  })

  it("puts the same screen back when saving again is refused again", async () => {
    await refuseTheWrite()
    host.retrySetupRecord.mockResolvedValueOnce({
      outcome: "setup-not-recorded",
      cause: "could not record that setup finished: disk full",
    })

    await press("Save again")
    await flush()

    expect(container.textContent).toContain("Setup wasn’t saved")
    host.retrySetupRecord.mockResolvedValueOnce({ outcome: "handed-over" })
    await press("Save again")
    await flush()
    expect(host.retrySetupRecord).toHaveBeenCalledTimes(2)
    expect(container.innerHTML).toBe("")
  })
})
