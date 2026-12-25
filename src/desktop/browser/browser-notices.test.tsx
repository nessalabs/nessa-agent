// @vitest-environment jsdom
import { act, type ReactNode } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../clock"
import { answerAfterMs, BrowserNotices, NoticeShown } from "./browser-notices"
import { PermissionMemory, PermissionPrompt } from "./browser-permission"
import { noTint } from "./model/page-tint"

const env = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
env.IS_REACT_ACT_ENVIRONMENT = true

let elapsed = 0
const now = () => elapsed
let host: HTMLElement
let root: ReturnType<typeof createRoot>

beforeEach(() => {
  elapsed = 0
  host = document.createElement("main")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(() => {
  act(() => root.unmount())
  host.remove()
})

async function show(lines: ReactNode, active = true) {
  await act(async () =>
    root.render(
      <ClockProvider now={now} elapsed={now}>
        <BrowserNotices tint={noTint} active={active}>
          {lines}
        </BrowserNotices>
      </ClockProvider>,
    ),
  )
}

const press = (name: string) =>
  act(async () => {
    const button = [...host.querySelectorAll("button")].find(
      (each) => (each.getAttribute("aria-label") ?? each.textContent) === name,
    )
    if (!button) throw new Error(`no ${name} button`)
    button.click()
  })

it("BROWSERNOTICE-003 a question takes no answer in its first moment", async () => {
  const allow = vi.fn()
  const close = vi.fn()
  const notice = (
    <NoticeShown
      notice={{ kind: "said", message: "Refused" }}
      onOpenInBrowser={() => {}}
      onClose={close}
    />
  )
  const question = (request: string) => (
    <PermissionPrompt
      key={request}
      origin="https://a.test"
      prompt="microphone"
      onAllow={allow}
      onDeny={() => {}}
    />
  )
  await show(notice)
  await press("Dismiss")
  expect(close).toHaveBeenCalledOnce()

  elapsed = 5_000
  await show([question("one"), notice])
  await press("Allow")
  expect(allow).not.toHaveBeenCalled()
  elapsed += answerAfterMs
  await press("Allow")
  expect(allow).toHaveBeenCalledOnce()

  await show([question("two"), notice])
  await press("Allow")
  expect(allow).toHaveBeenCalledOnce()

  await show(question("behind another tab"), false)
  elapsed += 60_000
  await show(question("behind another tab"))
  await press("Allow")
  expect(allow).toHaveBeenCalledOnce()
  elapsed += answerAfterMs
  await press("Allow")
  expect(allow).toHaveBeenCalledTimes(2)
})

it("BROWSERNOTICE-004 closed answers stay closed until they change or the page is opened anew", async () => {
  const memory = (visit: string, answer: "allow" | "deny") => (
    <PermissionMemory
      key={visit}
      rows={[{ prompt: "microphone", answer }]}
      onReset={() => {}}
    />
  )
  await show(memory("first", "deny"))
  await press("Dismiss")
  expect(host.textContent).toBe("")
  await show(memory("first", "deny"))
  expect(host.textContent).toBe("")
  await show(memory("first", "allow"))
  expect(host.textContent).toContain("Microphone allowed")
  await press("Dismiss")
  await show(<PermissionMemory key="first" rows={[]} onReset={() => {}} />)
  await show(memory("first", "allow"))
  expect(host.textContent).toContain("Microphone allowed")
  await press("Dismiss")
  await show(memory("after a reload", "allow"))
  expect(host.textContent).toContain("Reset")
})
