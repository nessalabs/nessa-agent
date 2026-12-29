// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { MachineFoldersSource } from "../application/ports"
import { sampleMachineFolders } from "../testing"
import type { PickerMachine } from "../model/picker-machines"
import FolderWindow from "./folder-window"
import { searchRestMs } from "./use-folder-view"

const home = "/Users/saurav"
const mac = { machineId: "local", name: "This Mac", about: "MacBook Pro", cloud: false }
const boat = {
  machineId: "boat",
  name: "Boat",
  about: "Your cloud computer",
  cloud: true,
}
let root: Root | undefined

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  Element.prototype.scrollIntoView = () => {}
})

afterEach(() => {
  act(() => root?.unmount())
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

const code = { machineId: "local", path: `${home}/code` }

async function opened(
  source: MachineFoldersSource = sampleMachineFolders(),
  start: { machineId: string; path?: string } = { machineId: "local" },
) {
  const onChoose = vi.fn()
  const onCancel = vi.fn()
  const box = document.body.appendChild(document.createElement("div"))
  root = createRoot(box)
  const draw = (machines: readonly PickerMachine[]) =>
    act(async () =>
      root?.render(
        <FolderWindow
          source={source}
          machines={machines}
          start={start}
          now={0}
          onChoose={onChoose}
          onCancel={onCancel}
        />,
      ),
    )
  await draw([mac, boat])
  return { onChoose, onCancel, draw }
}

function the<T extends Element = HTMLElement>(selector: string, text?: string): T {
  const found = [...document.querySelectorAll<T>(selector)].find(
    (each) => text === undefined || each.textContent === text,
  )
  if (!found) throw new Error(`nothing is ${selector} ${text ?? ""}`)
  return found
}

const row = (text: string) => the('[role="option"]', text)
const button = (text: string) => the<HTMLButtonElement>("button", text)
const nameField = () => the<HTMLInputElement>('[aria-label="Name of the new folder"]')
const click = (element: HTMLElement) => act(async () => element.click())
const press = (element: Element) =>
  act(async () =>
    element.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true, button: 0 })),
  )
const key = (element: Element, name: string) =>
  act(async () =>
    element.dispatchEvent(
      new KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true }),
    ),
  )
const write = (field: HTMLInputElement, text: string) =>
  act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      field,
      text,
    )
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
const choose = () => click(button("Choose"))

describe("the folder window", () => {
  it("[APPPICK-004|unit|starts-at-home] starts at home and chooses the folder that was pressed", async () => {
    const { onChoose } = await opened()
    await press(row("code"))
    await press(row("home-lab"))
    await choose()
    expect(onChoose).toHaveBeenCalledWith({ machine: mac, path: `${home}/code/home-lab` })
  })

  it("[APPPICK-004|unit|never-a-file] shows files but never chooses one", async () => {
    const { onChoose } = await opened(undefined, {
      machineId: "local",
      path: `${home}/Downloads`,
    })
    const file = row("invoice-1204.pdf")
    expect(file.getAttribute("aria-disabled")).toBe("true")
    await press(file)
    await choose()
    expect(onChoose).toHaveBeenCalledWith({ machine: mac, path: `${home}/Downloads` })
  })

  it("[APPPICK-005|unit|named-in-place] puts a new folder in the list with its name being typed, and makes it on Enter", async () => {
    const source = sampleMachineFolders()
    const create = vi.spyOn(source, "create")
    const { onChoose } = await opened(source, {
      machineId: "local",
      path: `${home}/code`,
    })
    row("home-lab")
    await click(the<HTMLButtonElement>('[aria-label="New folder"]'))
    const field = nameField()
    expect(field.value).toBe("New folder")
    expect(create).not.toHaveBeenCalled()
    await write(field, "Speed")
    await key(field, "Enter")
    row("Speed")
    await choose()
    expect(create).toHaveBeenCalledTimes(1)
    expect(onChoose).toHaveBeenCalledWith({ machine: mac, path: `${home}/code/Speed` })
  })

  it("[APPPICK-005|unit|escape-makes-nothing] makes nothing when the name is left with Escape, and stays open", async () => {
    const source = sampleMachineFolders()
    const create = vi.spyOn(source, "create")
    const { onCancel } = await opened(source, {
      machineId: "local",
      path: `${home}/code`,
    })
    row("home-lab")
    await click(the<HTMLButtonElement>('[aria-label="New folder"]'))
    await key(nameField(), "Escape")
    expect(document.querySelector('[aria-label="Name of the new folder"]')).toBeNull()
    expect(create).not.toHaveBeenCalled()
    expect(onCancel).not.toHaveBeenCalled()
  })

  it("[APPPICK-005|unit|refused-name-stays] says why a name was refused and keeps it to be changed", async () => {
    await opened(undefined, { machineId: "local", path: `${home}/code` })
    row("home-lab")
    await click(the<HTMLButtonElement>('[aria-label="New folder"]'))
    const field = nameField()
    await write(field, "home-lab")
    await key(field, "Enter")
    expect(document.body.textContent).toContain("Something here already has this name.")
    expect(field.value).toBe("home-lab")
    expect(document.activeElement).toBe(field)
    await write(field, "home-lab-2")
    expect(document.body.textContent).not.toContain("already has this name")
  })

  it("[APPPICK-006|unit|closed-folder] can't choose a folder this computer doesn't open", async () => {
    await opened(undefined, { machineId: "local", path: `${home}/Documents/Taxes` })
    expect(document.body.textContent).toContain(
      "This computer doesn't let Nessa open this folder.",
    )
    expect(button("Choose").disabled).toBe(true)
  })

  it("[APPPICK-006|unit|asks-again] asks a computer that didn't answer again", async () => {
    const source = sampleMachineFolders()
    const places = vi
      .spyOn(source, "places")
      .mockResolvedValueOnce({ ok: false, why: "unanswered" })
    await opened(source)
    await click(button("Try again"))
    row("code")
    expect(places).toHaveBeenCalledTimes(2)
  })

  it("[APPPICK-005|unit|named-in-place] makes the named folder first when another is pressed, then goes there", async () => {
    const source = sampleMachineFolders()
    const create = vi.spyOn(source, "create")
    const { onChoose } = await opened(source, code)
    row("home-lab")
    await click(the<HTMLButtonElement>('[aria-label="New folder"]'))
    await write(nameField(), "Speed")
    await press(row("home-lab"))
    expect(create.mock.calls).toEqual([["local", `${home}/code`, "Speed"]])
    row("Speed")
    await choose()
    expect(onChoose).toHaveBeenCalledWith({
      machine: mac,
      path: `${home}/code/home-lab`,
    })
  })

  it("[APPPICK-005|unit|refused-name-stays] stays at a refused name when another folder is pressed", async () => {
    await opened(undefined, code)
    row("home-lab")
    await click(the<HTMLButtonElement>('[aria-label="New folder"]'))
    await write(nameField(), "home-lab")
    await press(row("home-lab"))
    expect(nameField().value).toBe("home-lab")
    expect(document.body.textContent).toContain("Something here already has this name.")
  })

  it("[APPPICK-005|unit|named-in-place] names one folder at a time while the computer is slow", async () => {
    const source = sampleMachineFolders()
    const make = source.create
    let answer = () => {}
    const create = vi.spyOn(source, "create").mockImplementation(async (...asked) => {
      await new Promise<void>((done) => (answer = done))
      return make(...asked)
    })
    await opened(source, code)
    row("home-lab")
    await click(the<HTMLButtonElement>('[aria-label="New folder"]'))
    await write(nameField(), "Speed")
    await key(nameField(), "Enter")
    await press(row("home-lab"))
    await key(nameField(), "Escape")
    expect(the<HTMLButtonElement>('[aria-label="New folder"]').disabled).toBe(true)
    await act(async () => answer())
    expect(create).toHaveBeenCalledTimes(1)
    row("Speed")
    await click(the<HTMLButtonElement>('[aria-label="New folder"]'))
    expect(nameField().value).toBe("New folder")
  })

  it("[APPPICK-005|unit|escape-makes-nothing] makes nothing when it is cancelled while a name is typed", async () => {
    const source = sampleMachineFolders()
    const create = vi.spyOn(source, "create")
    const { onCancel } = await opened(source, code)
    row("home-lab")
    await click(the<HTMLButtonElement>('[aria-label="New folder"]'))
    await click(button("Cancel"))
    expect(onCancel).toHaveBeenCalledTimes(1)
    expect(create).not.toHaveBeenCalled()
  })

  it("[APPPICK-006|unit|closed-folder] can't choose a closed folder that was only pressed", async () => {
    await opened(undefined, { machineId: "local", path: `${home}/Documents` })
    await click(the('[aria-label="As a list"]'))
    await press(the('[role="option"][title="Taxes"]'))
    expect(the('[role="alert"]').textContent).toBe(
      "This computer doesn't let Nessa open this folder.",
    )
    expect(button("Choose").disabled).toBe(true)
  })

  it("[APPPICK-006|unit|computer-left] chooses nothing on a computer that is no longer connected", async () => {
    const { draw } = await opened(undefined, {
      machineId: "boat",
      path: "/home/boat",
    })
    await draw([mac])
    expect(document.body.textContent).toContain("This computer isn't connected anymore.")
    expect(document.body.textContent).not.toContain("This Mac")
    expect(button("Choose").disabled).toBe(true)
    await draw([])
    expect(button("Choose").disabled).toBe(true)
  })

  it("finds folders below home and chooses the one found", async () => {
    const { onChoose } = await opened()
    row("code")
    await write(the<HTMLInputElement>('input[type="search"]'), "home-l")
    await act(() => new Promise((rest) => setTimeout(rest, searchRestMs + 50)))
    await press(row(`home-lab${home}/code`))
    await choose()
    expect(onChoose).toHaveBeenCalledWith({ machine: mac, path: `${home}/code/home-lab` })
  })

  it("[APPPICK-006|unit|asks-again] searches again when a search wasn't answered", async () => {
    const source = sampleMachineFolders()
    const search = vi
      .spyOn(source, "search")
      .mockResolvedValueOnce({ ok: false, why: "unanswered" })
    await opened(source)
    await write(the<HTMLInputElement>('input[type="search"]'), "home-l")
    await act(() => new Promise((rest) => setTimeout(rest, searchRestMs + 50)))
    await click(button("Try again"))
    await act(() => new Promise((rest) => setTimeout(rest, searchRestMs + 50)))
    expect(search).toHaveBeenCalledTimes(2)
    expect(row(`home-lab${home}/code`)).toBeTruthy()
  })

  it("[APPPICK-004|unit|only-what-is-found] chooses nothing during a search that doesn't show the chosen folder", async () => {
    await opened()
    await press(row("code"))
    expect(button("Choose").disabled).toBe(false)
    await write(the<HTMLInputElement>('input[type="search"]'), "home-l")
    await act(() => new Promise((rest) => setTimeout(rest, searchRestMs + 50)))
    expect(button("Choose").disabled).toBe(true)
  })

  it("[APPPICK-004|unit|by-keyboard] walks the columns with the arrow keys", async () => {
    const { onChoose } = await opened()
    const area = the("[data-folder-area]")
    row("code")
    await key(area, "ArrowRight")
    row("brand-site")
    await key(area, "ArrowRight")
    await key(area, "ArrowDown")
    await key(area, "Enter")
    expect(onChoose).toHaveBeenCalledWith({
      machine: mac,
      path: `${home}/code/desktop-app`,
    })
  })

  const pathField = () => the<HTMLInputElement>('[aria-label="Path of the folder"]')
  const pressPath = () => click(the("[data-folder-here]"))

  it("[APPPICK-008|unit|goes-to-a-path] goes to a path typed over the breadcrumb, and chooses it", async () => {
    const { onChoose } = await opened()
    row("code")
    await pressPath()
    expect(pathField().value).toBe(home)
    await write(pathField(), "~/code/home-lab/")
    await key(pathField(), "Enter")
    row("README.md")
    expect(document.activeElement).toBe(the("[data-folder-area]"))
    await choose()
    expect(onChoose).toHaveBeenCalledWith({ machine: mac, path: `${home}/code/home-lab` })
  })

  it("[APPPICK-008|unit|goes-to-a-path] chooses the typed path when Choose is pressed at once", async () => {
    const { onChoose } = await opened()
    await press(row("Desktop"))
    await pressPath()
    await write(pathField(), `${home}/code`)
    await choose()
    expect(onChoose.mock.calls).toEqual([[{ machine: mac, path: `${home}/code` }]])
  })

  it("[APPPICK-008|unit|goes-to-a-path] keeps the typed path while Tab moves to Cancel and Choose, and drops it elsewhere", async () => {
    const { onChoose } = await opened()
    await press(row("Desktop"))
    vi.spyOn(document, "hasFocus").mockReturnValue(true)
    const [cancel] = the(".folder-foot").querySelectorAll("button")
    await pressPath()
    await write(pathField(), `${home}/code`)
    await act(async () => cancel?.focus())
    expect(pathField().value).toBe(`${home}/code`)
    await choose()
    expect(onChoose.mock.calls).toEqual([[{ machine: mac, path: `${home}/code` }]])
    await pressPath()
    await act(async () => {
      pathField().focus()
      the("[data-folder-area]").focus()
    })
    expect(document.querySelector(".folder-typed")).toBeNull()
  })

  it("[APPPICK-008|unit|starts-with-a-key] begins a path when / or ~ is pressed in the list", async () => {
    await opened()
    row("code")
    await key(the("[data-folder-area]"), "~")
    expect(pathField().value).toBe("~")
  })

  it("[APPPICK-008|unit|refused-path-stays] says why a path was refused, keeps it and chooses nothing", async () => {
    const { onChoose } = await opened()
    row("code")
    await pressPath()
    for (const [path, why] of [
      [`${home}/nowhere`, "There's no folder at this path."],
      [`${home}/Downloads/invoice-1204.pdf`, "This isn't a folder."],
      [`${home}/Documents/Taxes`, "This computer doesn't let Nessa open this folder."],
    ] as const) {
      await write(pathField(), path)
      expect(the('[role="alert"]').textContent).toBe("")
      await choose()
      expect(the('[role="alert"]').textContent).toBe(why)
      expect(the('[role="alert"]').className).toBe("sr-only")
      expect(pathField().title).toBe(why)
      expect(pathField().getAttribute("aria-invalid")).toBe("true")
      expect(pathField().value).toBe(path)
    }
    expect(onChoose).not.toHaveBeenCalled()
  })

  it("[APPPICK-008|unit|left-alone] stays where it was when the path is left with Escape", async () => {
    const { onCancel } = await opened()
    row("code")
    await pressPath()
    await write(pathField(), "/Users")
    await key(pathField(), "Escape")
    expect(the("[data-folder-here]").textContent).toBe("saurav")
    expect(onCancel).not.toHaveBeenCalled()
  })

  it("[APPPICK-008|unit|left-alone] goes nowhere when the path is left while the computer is slow", async () => {
    const source = sampleMachineFolders()
    const { onChoose } = await opened(source)
    row("code")
    const list = source.list
    let answer = () => {}
    vi.spyOn(source, "list").mockImplementation(async (...asked) => {
      await new Promise<void>((done) => (answer = done))
      return list(...asked)
    })
    await pressPath()
    await write(pathField(), `${home}/code`)
    await choose()
    await key(pathField(), "Escape")
    await act(async () => answer())
    expect(the("[data-folder-here]").textContent).toBe("saurav")
    expect(onChoose).not.toHaveBeenCalled()
  })

  it("[APPPICK-006|unit|computer-left] chooses no typed path on a computer that left while it was asked", async () => {
    const source = sampleMachineFolders()
    const { onChoose, draw } = await opened(source)
    row("code")
    const list = source.list
    let answer = () => {}
    vi.spyOn(source, "list").mockImplementation(async (...asked) => {
      await new Promise<void>((done) => (answer = done))
      return list(...asked)
    })
    await pressPath()
    await write(pathField(), `${home}/code`)
    await choose()
    await draw([boat])
    await act(async () => answer())
    expect(onChoose).not.toHaveBeenCalled()
  })

  it("keeps the place the columns began at lit while a person goes deeper", async () => {
    await opened()
    row("code")
    await click(the('nav button[title$="/Documents"]'))
    await press(row("Taxes"))
    const lit = () => the("nav [aria-current]").textContent
    expect(lit()).toBe("Documents")
    await click(button("Desktop"))
    expect(lit()).toBe("Desktop")
  })

  it("[APPPICK-004|unit|by-keyboard] moves within the folder shown when a list replaces the columns", async () => {
    const { onChoose } = await opened()
    const area = the("[data-folder-area]")
    row("code")
    await key(area, "ArrowRight")
    row("brand-site")
    await click(the('[aria-label="As a list"]'))
    await key(area, "ArrowDown")
    await key(area, "Enter")
    expect(onChoose).toHaveBeenCalledWith({
      machine: mac,
      path: `${home}/code/brand-site`,
    })
  })
})
