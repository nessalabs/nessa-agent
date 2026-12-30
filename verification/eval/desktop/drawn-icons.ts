import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { Locator, Page } from "playwright"
import { waitFor, type CheckContext } from "../src/index.ts"
import { chooseLayout } from "../issues/window/issues-view.ts"
import {
  openFromProjects,
  PROJECT_CARD,
  PROJECT_TAB,
  PROJECTS_PLACE,
} from "../issues/window/projects.ts"
import { runTurn } from "./artifacts.ts"
import { openLibrary, waitForCards } from "./pages/library.ts"
import { publish, writeFile } from "./steps/artifacts.ts"
import { makeChannel } from "./stores.ts"
import { everyProject, newChat, openedPackage, sentPackage } from "../src/client-steps.ts"
import { activity } from "./apps.ts"

const FILES = { "rows.csv": "spreadsheet", "page.html": "page", "plan.md": "document" }
const AGENTS = ["claude", "opencode", "kiro", "codex"] as const

interface Placed {
  readonly width: number
  readonly height: number
  readonly offX: number
  readonly offY: number
}

async function placed(tile: Locator, ink: string): Promise<Placed> {
  return tile.evaluate((element, ink) => {
    const box = element.getBoundingClientRect()
    const art = element.querySelector(ink)?.getBoundingClientRect()
    if (!art || art.width === 0) throw new Error(`nothing drawn at ${ink}`)
    return {
      width: box.width,
      height: box.height,
      offX: art.left + art.width / 2 - (box.left + box.width / 2),
      offY: art.top + art.height / 2 - (box.top + box.height / 2),
    }
  }, ink)
}

async function kindsIn(page: Page, rows: string, name: string) {
  return page
    .locator(rows)
    .evaluateAll(
      (all, name) =>
        Object.fromEntries(
          all.map((row) => [
            row.getAttribute(name),
            row.querySelector("[data-file-kind]")?.getAttribute("data-file-kind"),
          ]),
        ),
      name,
    )
}

async function hueOf(folder: Locator): Promise<string> {
  return folder
    .locator(".glass-folder")
    .evaluate((drawing) => getComputedStyle(drawing).getPropertyValue("--folder-hue"))
}

async function baseIn(folder: Locator, theme: "dark" | "light"): Promise<string> {
  return folder.locator(".glass-folder-base").evaluate((base, theme) => {
    const root = document.documentElement
    const was = root.classList.contains("dark")
    root.classList.toggle("dark", theme === "dark")
    const fill = getComputedStyle(base).fill
    root.classList.toggle("dark", was)
    return fill
  }, theme)
}

export async function drawnIconsInTheWindow(
  engine: "chromium" | "webkit",
  { world, people, abort }: CheckContext,
): Promise<void> {
  const owner = await people.owner.app()
  const channelId = await makeChannel(owner, randomUUID())
  const project = (await everyProject(owner)).channels.find(
    (each) => each.projectId === channelId,
  )?.name
  assert.ok(project, "the project has a name")
  for (const agent of AGENTS) {
    const { sessionId: conversationId } = await newChat(owner, {
      sessionId: randomUUID(),
      requestId: randomUUID(),
      agent,
      projectId: channelId,
    })
    await runTurn(
      owner,
      world.agent(agent),
      conversationId,
      `drawn by ${agent}`,
      agent === "codex"
        ? Object.keys(FILES)
            .reverse()
            .flatMap((name) => [
              writeFile(
                `outputs/${name}`,
                name === "rows.csv" ? "a,b\n1,2\n" : "# Plan\n",
              ),
              publish(`outputs/${name}`),
            ])
        : [],
      `done by ${agent}`,
      abort,
    )
  }

  const window = await people.owner.window(engine, { host: "desktop" })
  const { page } = window
  await openLibrary(page)
  await waitForCards(page, Object.keys(FILES), abort, "the three files")
  await page.getByRole("radio", { name: "List" }).click()
  await page.locator("[data-library-row]").first().waitFor()
  assert.deepEqual(
    await kindsIn(page, "[data-library-row]", "data-library-row"),
    FILES,
    "each file shows the icon of its kind",
  )
  for (const name of Object.keys(FILES)) {
    const at = await placed(
      page.locator(`[data-library-row="${name}"] .library-row-icon`),
      "[data-file-kind]",
    )
    assert.ok(
      Math.abs(at.offX) <= 0.5 && Math.abs(at.offY) <= 0.5,
      `${name}'s icon is ${at.offX}, ${at.offY} px off the middle of its place`,
    )
  }

  await page.getByRole("tab", { name: "Projects" }).click()
  const inLibrary = page.locator(`[data-library-folder="${project}"]`)
  const hue = await hueOf(inLibrary)
  const dark = await baseIn(inLibrary, "dark")
  const light = await baseIn(inLibrary, "light")
  assert.notEqual(dark, light, "the folder follows the theme")

  await chooseLayout(page, "Issues")
  await page.locator(PROJECTS_PLACE).click({ timeout: 15_000 })
  const card = page.locator(PROJECT_CARD, {
    has: page.getByText(project, { exact: true }),
  })
  assert.equal(await hueOf(card), hue, "one project, one colour in both places")

  await openFromProjects(page, project)
  for (const agent of AGENTS) {
    await page.locator(".issues-add").first().click()
    await page.locator(".project-new-tab-field input").fill(`drawn by ${agent}`)
    await page
      .locator('.project-new-tab-row[data-row="chat"]', { hasText: `drawn by ${agent}` })
      .first()
      .click()
    const tile = page.locator(`${PROJECT_TAB} .app-face[data-agent="${agent}"]`).first()
    await tile.waitFor()
    const at = await waitFor(
      () => placed(tile, "[data-agent-logo]"),
      ({ width }) => width > 0,
      abort,
      `${agent}'s tile to be drawn`,
    )
    assert.equal(at.width, at.height, `${agent}'s tile is square`)
    assert.ok(
      Math.abs(at.offX) <= 0.25 && Math.abs(at.offY) <= 0.25,
      `${agent}'s logo is ${at.offX}, ${at.offY} px off the middle of its tile`,
    )
  }
  assert.deepEqual(window.errors(), [])
}

const APPS = {
  "student-workspace": "Student workspace",
  experiments: "Experiments",
}

async function centred(place: Locator, named: string): Promise<Placed> {
  await place.waitFor()
  const at = await placed(place, "svg g")
  assert.ok(
    Math.abs(at.offX) <= 0.25 && Math.abs(at.offY) <= 0.25,
    `${named} is ${at.offX}, ${at.offY} px off the middle of its place`,
  )
  return at
}

async function inkIn(drawing: Locator, theme: "dark" | "light"): Promise<string> {
  return drawing.evaluate((svg, theme) => {
    const root = document.documentElement
    const was = root.classList.contains("dark")
    root.classList.toggle("dark", theme === "dark")
    const ink = getComputedStyle(svg).color
    root.classList.toggle("dark", was)
    return ink
  }, theme)
}

export async function appIconsInTheWindow(
  engine: "chromium" | "webkit",
  { people, abort }: CheckContext,
): Promise<void> {
  const owner = await people.owner.app()
  const offered = (await owner.plugins.listCatalog()).items
  for (const pluginId of Object.keys(APPS)) {
    const shipped = offered.find((each) => each.pluginId === pluginId)
    assert.ok(shipped, `the gateway offers ${pluginId}`)
    const { package: bundled } = await openedPackage(
      owner,
      owner.plugins.getCatalogPackage({ pluginId, digest: shipped.digest }),
    )
    await owner.plugins.install(
      { transfer: await sentPackage(owner, bundled), reviewedDigest: shipped.digest },
      { requestId: randomUUID() },
    )
    await waitFor(
      () => activity(owner, pluginId),
      (app) => app?.setup?.step === "live",
      abort,
      `${pluginId} to be set up`,
    )
    await owner.plugins.setPinned(
      { pluginId, sidebar: true },
      { requestId: randomUUID() },
    )
  }

  const window = await people.owner.window(engine, { host: "desktop" })
  const { page } = window
  await chooseLayout(page, "Issues")
  const row = (name: string) =>
    page.locator(`.issues-side .issues-side-row[aria-label="${name}"]`)
  const neighbour = row("Library").locator(".issues-side-slot > svg")
  await neighbour.waitFor()
  const drawings = new Set<string>()
  for (const [appId, name] of Object.entries(APPS)) {
    const slot = row(name).locator(".issues-side-slot")
    await centred(slot, `${name}'s icon in the sidebar`)
    const drawing = slot.locator(`svg[data-app-glyph="${appId}"]`)
    drawings.add(await drawing.innerHTML())
    for (const theme of ["dark", "light"] as const)
      assert.equal(
        await inkIn(drawing, theme),
        await inkIn(neighbour, theme),
        `${name}'s icon has Library's colour in the ${theme} theme`,
      )

    await row(name).click()
    const tile = page
      .locator(".project-tab-icon .app-face[data-face='glyph']:visible")
      .first()
    const at = await centred(tile, `${name}'s icon in its tab`)
    assert.equal(at.width, at.height, `${name}'s tile is square`)
    assert.equal(
      await tile.locator("svg").innerHTML(),
      await drawing.innerHTML(),
      `${name} has one icon in the sidebar and its tab`,
    )
  }
  assert.equal(drawings.size, 2, "the two apps are told apart")
  assert.deepEqual(window.errors(), [])
}
