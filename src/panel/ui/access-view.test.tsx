// @vitest-environment jsdom

import { act, useRef, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import type { GrantStatus, GuideView, Permission } from "../../host"
import type { PanelAccessPort } from "../adapters/panel-access"
import { PANEL_ACCESS } from "../model/access"
import { AccessView } from "./access-view"
import { usePanelAccess } from "./use-panel-access"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let root: Root | undefined

async function render(node: ReactNode) {
  const container = document.createElement("div")
  document.body.append(container)
  const made = createRoot(container)
  root = made
  await act(async () => made.render(node))
}

function cleanup() {
  act(() => root?.unmount())
  root = undefined
  document.body.replaceChildren()
}

afterEach(cleanup)

const named = (name: string) =>
  [...document.querySelectorAll<HTMLElement>("button, [role=img]")].filter(
    (each) => (each.getAttribute("aria-label") ?? each.textContent) === name,
  )

function button(name: string): HTMLButtonElement {
  const [found] = named(name)
  if (!(found instanceof HTMLButtonElement)) throw new Error(`no button ${name}`)
  return found
}

const press = (name: string) => act(async () => button(name).click())

function mac(missing: readonly Permission[], returns = false) {
  const statuses = new Map<Permission, GrantStatus>(
    PANEL_ACCESS.map(({ permission }) => [
      permission,
      missing.includes(permission) ? "not-granted" : "granted",
    ]),
  )
  let tell: (view: GuideView | null) => void = () => {}
  const port = {
    status: vi.fn(
      async (permission: Permission) => statuses.get(permission) ?? "unreadable",
    ),
    open: vi.fn(async (permission: Permission) => ({
      status: statuses.get(permission) ?? "unreadable",
      attempt: null,
    })),
    onView: vi.fn(async (handler: (view: GuideView | null) => void) => {
      tell = handler
      return () => {}
    }),
    reopen: vi.fn(async () => {}),
    returnAfterReopening: vi.fn(),
    takeReturn: vi.fn(() => returns),
    reveal: vi.fn(async () => {}),
  } satisfies PanelAccessPort
  return { port, statuses, tell: (view: GuideView | null) => act(async () => tell(view)) }
}

const dropped = (permission: Permission): GuideView => ({
  attempt: 1,
  permission,
  stage: "dropped",
  target: "hidden",
  card: null,
  targetArea: null,
})

function Panel({
  port,
  isBusy = false,
}: {
  port: PanelAccessPort | undefined
  isBusy?: boolean
}) {
  const ref = useRef<HTMLElement>(null)
  const access = usePanelAccess(PANEL_ACCESS, port, isBusy)
  return access.shown ? (
    <AccessView ref={ref} access={access} />
  ) : (
    <button type="button" disabled={!access.canAsk} onClick={access.ask}>
      Chat
    </button>
  )
}

describe("spec PANELACCESS: the access list in the panel", () => {
  it("[PANELACCESS-001|test|allowed-and-missing] shows what is allowed and what is not", async () => {
    await render(<Panel port={mac(["screen-recording", "microphone"]).port} />)
    button("Allow Screen Recording")
    button("Allow Microphone")
    expect(named("Allowed")).toHaveLength(1)
  })

  it("[PANELACCESS-001|test|nothing-missing] leaves the chat alone off macOS and when all is allowed", async () => {
    await render(<Panel port={undefined} />)
    button("Chat")
    cleanup()
    const { port } = mac([])
    await render(<Panel port={port} />)
    expect(port.status).toHaveBeenCalledTimes(3)
    button("Chat")
  })

  it("[PANELACCESS-001|test|goes-when-allowed] goes away once the last one is allowed", async () => {
    const { port, statuses, tell } = mac(["accessibility"])
    await render(<Panel port={port} />)
    await press("Allow Accessibility")
    expect(port.open).toHaveBeenCalledWith("accessibility")
    statuses.set("accessibility", "granted")
    await tell(null)
    button("Chat")
  })

  it("[PANELACCESS-001|test|the-mac-did-not-answer] can be pressed again when the Mac did not answer", async () => {
    const { port } = mac(["microphone"])
    let stop: (error: Error) => void = () => {}
    port.open.mockReturnValueOnce(
      new Promise((_, reject) => {
        stop = reject
      }),
    )
    await render(<Panel port={port} />)
    await press("Allow Microphone")
    await press("Allow Microphone")
    expect(port.open).toHaveBeenCalledOnce()
    await act(async () => stop(new Error("stopped")))
    await press("Allow Microphone")
    expect(port.open).toHaveBeenCalledTimes(2)
  })

  it("[PANELACCESS-001|test|keyboard-stays-in-the-list] keeps the keyboard in the list when a row is allowed", async () => {
    const { port, statuses, tell } = mac(["screen-recording", "accessibility"])
    await render(<Panel port={port} />)
    act(() => button("Allow Screen Recording").focus())
    statuses.set("screen-recording", "granted")
    await tell(null)
    expect(document.activeElement).toBe(button("Allow Accessibility"))
  })

  it("[PANELACCESS-005|test|a-busy-chat-is-not-covered] leaves a busy chat alone, and does not jump in when it is done", async () => {
    const { port } = mac(["accessibility"])
    await render(<Panel port={port} isBusy />)
    button("Chat")
    await act(async () => root?.render(<Panel port={port} />))
    await press("Chat")
    button("Allow Accessibility")
    await act(async () => root?.render(<Panel port={port} isBusy />))
    expect(button("Chat").disabled).toBe(true)
    await act(async () => root?.render(<Panel port={port} />))
    button("Chat")
    await act(async () => window.dispatchEvent(new Event("focus")))
    button("Allow Accessibility")
  })

  it("[PANELACCESS-005|test|a-late-answer-does-not-jump-in] keeps the list away when macOS answers a busy chat late", async () => {
    const { port } = mac([])
    const answers: ((status: GrantStatus) => void)[] = []
    port.status.mockImplementation(
      () => new Promise<GrantStatus>((resolve) => answers.push(resolve)),
    )
    await render(<Panel port={port} isBusy />)
    await act(async () => root?.render(<Panel port={port} />))
    expect(answers).toHaveLength(3)
    await act(async () => answers.forEach((answer) => answer("not-granted")))
    button("Chat")
  })

  it("[PANELACCESS-002|test|not-now-and-back] lets the person chat first and come back", async () => {
    await render(<Panel port={mac(["accessibility"]).port} />)
    await press("Not now")
    await press("Chat")
    button("Allow Accessibility")
  })

  it("[PANELACCESS-003|test|reopen-to-finish] offers to reopen after Screen Recording was dropped", async () => {
    const { port, statuses, tell } = mac(["screen-recording"])
    await render(<Panel port={port} />)
    statuses.set("screen-recording", "after-reopening")
    await tell(dropped("screen-recording"))
    expect(port.returnAfterReopening).toHaveBeenCalled()
    await press("Reopen Nessa Panel")
    expect(port.reopen).toHaveBeenCalledOnce()
  })

  it("[PANELACCESS-003|test|comes-back-after-reopening] shows the panel again after reopening, and only then", async () => {
    const back = mac(["accessibility"], true)
    await render(<Panel port={back.port} />)
    expect(back.port.reveal).toHaveBeenCalledOnce()
    cleanup()
    const plain = mac(["accessibility"])
    await render(<Panel port={plain.port} />)
    expect(plain.port.reveal).not.toHaveBeenCalled()
  })
})
