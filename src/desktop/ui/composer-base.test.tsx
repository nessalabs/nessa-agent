// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { listedModels } from "../../test/listed-models"
import { Composer } from "./composer"
import type { ComposerBase } from "./composer-base-picker"

let host: HTMLDivElement
let root: Root

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

async function shown(given: Partial<ComposerBase> | null) {
  const onChange = vi.fn()
  const onAsk = vi.fn()
  await act(async () =>
    root.render(
      <Composer
        page={false}
        text=""
        onTextChange={() => {}}
        model={undefined}
        models={listedModels()}
        base={
          given === null
            ? undefined
            : {
                from: undefined,
                start: "main",
                current: "main",
                branches: ["main", "older"],
                whole: true,
                open: true,
                onChange,
                onAsk,
                ...given,
              }
        }
      />,
    ),
  )
  return {
    onChange,
    onAsk,
    chip: host.querySelector<HTMLButtonElement>(".desktop-composer-base"),
  }
}

async function press(element: HTMLElement | null | undefined, key = "Enter") {
  await act(async () => {
    element?.focus()
    element?.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }))
  })
}

const items = (role: string) =>
  [...document.querySelectorAll<HTMLElement>(`[role="${role}"]`)].map((item) => ({
    item,
    text: item.textContent ?? "",
  }))
const named = (role: string, name: string) =>
  items(role).find(({ text }) => text.startsWith(name))?.item

it("[BASECHOICE-001|component|one-chip-left-of-access] names the project's folder and its branch, and offers a worktree from that branch", async () => {
  const { chip, onChange, onAsk } = await shown({})
  expect(chip?.textContent).toBe("Project folderon main")
  expect(chip?.getAttribute("aria-label")).toBe("Works in: Project folder, on main")
  await press(chip)
  expect(onAsk).toHaveBeenCalledOnce()
  expect(named("menuitem", "From")).toBeUndefined()
  await press(named("menuitemradio", "Own worktree"))
  expect(onChange).toHaveBeenCalledWith("main")
})

it("[BASECHOICE-001|component|picks-a-branch] offers the branches of an own worktree", async () => {
  const { chip, onChange } = await shown({ from: "main", whole: false })
  expect(chip?.textContent).toBe("Own worktreefrom main")
  await press(chip)
  await press(named("menuitem", "From main"))
  expect(document.body.textContent).toContain("Not all branches are shown")
  await press(named("menuitemradio", "older"))
  expect(onChange).toHaveBeenCalledWith("older")
})

it("[BASECHOICE-003|component|closed-while-asked] can't be opened once a message is on its way", async () => {
  const { chip } = await shown({ from: "main", open: false })
  expect(chip?.disabled).toBe(true)
  expect(chip?.getAttribute("data-tooltip")).toBe("Fixed once the first message is sent")
})

it("[BASECHOICE-001|component|nothing-to-choose] shows no place when there is none to choose", async () => {
  const { chip } = await shown(null)
  expect(chip).toBeNull()
})
