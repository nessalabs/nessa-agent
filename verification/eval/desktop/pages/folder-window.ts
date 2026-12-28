import assert from "node:assert/strict"
import type { Page } from "playwright"
import type { CheckContext } from "../../src/index.ts"
import { appWorld, openPagePlugin } from "../apps.ts"

export const folderWindowWorld = appWorld

const html = `<!doctype html><html><body><button id="folder">Pick a folder</button>
<script>document.getElementById("folder").onclick = () => nessa.pick({ kind: "folder" })</script></body></html>`

const LONG = "a folder with a name that is much too long for two rows under its icon"

interface Box {
  readonly left: number
  readonly right: number
  readonly top: number
  readonly bottom: number
}

export function readFolderWindow(root: Element) {
  const box = (selector: string): Box | null => {
    const found = root.querySelector(selector)
    if (!found) return null
    const { left, right, top, bottom } = found.getBoundingClientRect()
    return right > left ? { left, right, top, bottom } : null
  }
  const { left, right, top, bottom } = root.getBoundingClientRect()
  return {
    window: { left, right, top, bottom },
    places: box(".folder-places"),
    machine: box(".folder-machine > button"),
    back: box('[aria-label="Back"]'),
    capsule: box(".folder-capsule"),
    views: box('[aria-label="View"]'),
    search: box(".folder-search"),
    newFolder: box('[aria-label="New folder"]'),
    path: box(".folder-path"),
    pathStart: box(".folder-path svg"),
    typed: box(".folder-typed"),
    cancel: box(".folder-foot > button:nth-last-of-type(2)"),
    choose: box(".folder-foot > button:last-of-type"),
    icon: box(".folder-icons [data-chosen] > svg"),
    name: box(".folder-icons [data-chosen] > .folder-name"),
    cell: box(".folder-icons [data-chosen]"),
  }
}

type Measured = ReturnType<typeof readFolderWindow>
const middle = ({ top, bottom }: Box) => (top + bottom) / 2
const near = (left: number, right: number) => Math.abs(left - right) <= 1

export function layoutFindings(at: Measured, wide: boolean): string[] {
  const findings: string[] = []
  const row = (name: string, keys: readonly (keyof Measured)[]) => {
    const boxes = keys.flatMap((key) => {
      const found = at[key]
      if (found === null) findings.push(`${key} is not drawn`)
      return found === null ? [] : [{ key, found }]
    })
    const [first] = boxes
    for (const { key, found } of boxes) {
      if (first && !near(middle(first.found), middle(found)))
        findings.push(`${name}: ${key} sits ${middle(found) - middle(first.found)}px off`)
      if (found.left < at.window.left || found.right > at.window.right)
        findings.push(`${name}: ${key} leaves the window`)
    }
    boxes.slice(1).forEach(({ key, found }, index) => {
      const before = boxes[index]
      if (before && found.left < before.found.right)
        findings.push(`${name}: ${key} covers ${before.key}`)
    })
  }
  row("top row", ["back", "views", "search", "newFolder"])
  const path = at.typed === null ? "path" : "typed"
  row("bottom row", [...(wide ? (["machine"] as const) : []), path, "cancel", "choose"])
  if (!wide && at.places !== null)
    findings.push("the places are drawn in a narrow window")
  if (wide && at.places === null) findings.push("the places are not drawn")
  if (at.pathStart && at.capsule && !near(at.pathStart.left, at.capsule.left))
    findings.push(
      `the path starts ${at.pathStart.left - at.capsule.left}px from the top row's edge`,
    )
  if (at.icon && at.name && at.cell) {
    const across = ({ left, right }: Box) => (left + right) / 2
    if (!near(across(at.icon), across(at.name)))
      findings.push("the name is not centred under its icon")
    if (at.name.bottom - at.name.top > 40) findings.push("the name takes over two rows")
    if (at.name.left < at.cell.left || at.name.right > at.cell.right)
      findings.push("the name leaves its cell")
  }
  return findings
}

const settled = async (page: Page, wide: boolean, what: string) => {
  const folders = page.locator("[data-folder-window]")
  const findings = layoutFindings(await folders.evaluate(readFolderWindow), wide)
  assert.deepEqual(findings, [], what)
}

export async function folderWindowLaidOut(
  engine: "chromium" | "webkit",
  { people }: CheckContext,
) {
  const owner = await people.owner.app()
  const opened = await people.owner.window(engine, { host: "desktop" })
  const { page } = opened
  const app = await openPagePlugin(owner, page, {
    appId: "folder-layout",
    title: "Folder layout",
    html,
    rights: [],
  })
  await app.getByRole("button", { name: "Pick a folder" }).click()
  const folders = page.locator("[data-folder-window]")
  await folders.locator("[data-folder-here]").waitFor({ state: "visible" })
  await page.setViewportSize({ width: 1280, height: 800 })
  await settled(page, true, `${engine}, columns`)

  await folders.getByRole("button", { name: "As icons" }).click()
  await folders.getByRole("button", { name: "New folder" }).click()
  await folders.getByRole("textbox", { name: "Name of the new folder" }).fill(LONG)
  await page.keyboard.press("Enter")
  await folders.locator("[data-folder-here]", { hasText: LONG }).waitFor()
  await folders.getByRole("button", { name: "Back" }).click()
  await folders.locator(`[role="option"][title="${LONG}"]`).click()
  await folders.locator(".folder-icons [data-chosen] > .folder-name").waitFor()
  await settled(page, true, `${engine}, icons with a long name`)

  await page.setViewportSize({ width: 620, height: 640 })
  await settled(page, false, `${engine}, narrow`)

  await folders.locator("[data-folder-here]").click()
  const typed = folders.getByRole("textbox", { name: "Path of the folder" })
  assert.match(await typed.inputValue(), /two rows under its icon$/)
  await typed.fill("~/not-a-folder-here")
  await page.keyboard.press("Enter")
  await folders.getByText("There's no folder at this path.").waitFor()
  await settled(page, false, `${engine}, narrow with a refused path`)
  assert.equal(
    await typed.evaluate((field: Element) => field === document.activeElement),
    true,
    "the refused path keeps the focus",
  )
  await typed.fill("~")
  await page.keyboard.press("Enter")
  await typed.waitFor({ state: "detached" })
  assert.equal(
    await folders
      .locator("[data-folder-area]")
      .evaluate((area: Element) => area === document.activeElement),
    true,
    "the list has the focus once the path was gone to",
  )
  assert.deepEqual(opened.errors(), [])
}

export async function chooseTypedFolder(
  page: Page,
  path: string,
  timeout: number,
): Promise<void> {
  const folders = page.locator("[data-folder-window]")
  await folders.locator("[data-folder-here]").click({ timeout })
  await folders.getByRole("textbox", { name: "Path of the folder" }).fill(path)
  await folders.getByRole("button", { name: "Choose", exact: true }).click({ timeout })
  await folders.waitFor({ state: "detached", timeout })
}
