// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ConnectDialog } from "./connect-dialog"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let root: Root
let host: HTMLElement

beforeEach(() => {
  host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

async function show(props: Partial<Parameters<typeof ConnectDialog>[0]> = {}) {
  const onConnect = vi.fn()
  await act(async () =>
    root.render(
      <ConnectDialog
        service="modal"
        title="Connect Modal"
        fields={[
          { label: "Token ID", value: "ak-1", onChange: () => {}, shown: true },
          { label: "Token secret", value: "as-1", onChange: () => {} },
        ]}
        keysPage="https://modal.com/settings/tokens"
        keysFrom="Modal"
        description="GPU machines."
        facts={[{ icon: "tag", says: "Modal bills you." }]}
        confirm="Connect Modal"
        busy={false}
        onConnect={onConnect}
        onClose={() => {}}
        {...props}
      />,
    ),
  )
  const dialog = document.querySelector<HTMLElement>('[role="dialog"]')
  const form = dialog?.querySelector("form")
  if (!dialog || !form) throw new Error("the dialog has no form")
  const submit = () =>
    act(async () => {
      form.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }))
    })
  return { dialog, submit, onConnect }
}

it("names its fields, hides only the secret and links to where a key is made", async () => {
  const { dialog, submit, onConnect } = await show()
  expect(dialog.querySelector('[data-slot="dialog-title"]')?.textContent).toBe(
    "Connect Modal",
  )
  expect(dialog.querySelector('[data-service="modal"]')).not.toBeNull()
  const inputs = [...dialog.querySelectorAll("input")]
  expect(inputs.map((each) => [each.labels?.[0]?.textContent, each.type])).toEqual([
    ["Token ID", "text"],
    ["Token secret", "password"],
  ])
  expect(dialog.querySelector("a")?.href).toBe("https://modal.com/settings/tokens")
  expect(dialog.querySelector("a")?.getAttribute("aria-label")).toBe("Get one from Modal")
  const about = (dialog.getAttribute("aria-describedby") ?? "").split(" ")
  expect(about.map((id) => document.getElementById(id)?.textContent)).toEqual([
    "GPU machines.",
    "Modal bills you.",
  ])
  expect(document.activeElement).toBe(inputs[0])
  await submit()
  expect(onConnect).toHaveBeenCalledOnce()
})

it("connects nothing while a field is empty or a connection is under way", async () => {
  const empty = await show({ fields: [{ label: "Key", value: " ", onChange: () => {} }] })
  await empty.submit()
  expect(empty.onConnect).not.toHaveBeenCalled()
  const busy = await show({ busy: true })
  await busy.submit()
  expect(busy.onConnect).not.toHaveBeenCalled()
  const resting = await show({ resting: true })
  await resting.submit()
  expect(resting.onConnect).not.toHaveBeenCalled()
  await show({ busy: true })
  expect(busy.dialog.querySelector('[type="submit"]')?.textContent).toBe("Connecting…")
})
