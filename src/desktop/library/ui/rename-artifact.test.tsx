// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { RenameArtifact } from "./rename-artifact"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let root: Root
beforeEach(() => {
  root = createRoot(document.body.appendChild(document.createElement("div")))
})
afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
})

async function shown(props: { name: string; title?: string }) {
  const renamed = vi.fn()
  await act(async () =>
    root.render(
      <RenameArtifact
        {...props}
        onRename={renamed}
        onClose={() => {}}
        onReturnFocus={() => {}}
      />,
    ),
  )
  const field = document.querySelector<HTMLInputElement>('input[aria-label="Name"]')
  const send = document.querySelector<HTMLButtonElement>('button[type="submit"]')
  if (!field || !send) throw new Error("no dialog")
  const type = (words: string) =>
    act(async () => {
      const set = Object.getOwnPropertyDescriptor(
        HTMLInputElement.prototype,
        "value",
      )?.set
      set?.call(field, words)
      field.dispatchEvent(new Event("input", { bubbles: true }))
    })
  const submit = () => act(async () => field.form?.requestSubmit())
  const fault = () => document.querySelector(".library-name-fault")?.textContent
  return { field, send, type, submit, fault, renamed }
}

it("[LIBRARY-029|test|renaming-starts-from-the-title] starts from the heading, and an unchanged one renames nothing", async () => {
  const dialog = await shown({ name: "doc.md", title: "Q3 / Q4 plan" })
  expect(dialog.field.value).toBe("Q3 / Q4 plan")
  expect(dialog.send.disabled).toBe(true)
  expect(dialog.fault()).toBeUndefined()
  await dialog.submit()
  expect(dialog.renamed).not.toHaveBeenCalled()
  await dialog.type("Q3 / Q5 plan")
  expect(dialog.fault()).toBe("A name can’t have a slash in it.")
  await dialog.type("Lisbon")
  await dialog.submit()
  expect(dialog.renamed).toHaveBeenCalledWith("Lisbon.md")
})

it("[LIBRARY-029|test|its-own-name-over-a-first-line] can give the file's own name over its first line, and only then", async () => {
  const titled = await shown({ name: "doc.md", title: "The plan" })
  await titled.type("doc")
  await titled.submit()
  expect(titled.renamed).toHaveBeenCalledWith("doc.md")
  await act(async () => root.render(null))
  const plain = await shown({ name: "doc.md" })
  await plain.type("doc ")
  expect(plain.send.disabled).toBe(true)
})
