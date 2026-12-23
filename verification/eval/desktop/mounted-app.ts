import assert from "node:assert/strict"
import { readFile } from "node:fs/promises"
import { resolve } from "node:path"
import { randomUUID } from "node:crypto"
import type { PersonClient } from "../src/api.ts"
import { waitFor, type CheckContext } from "../src/index.ts"
import { closeSettings } from "../src/window-settings.ts"
import { libraryRows } from "./library.ts"
import { openAppPage, settledApps, switchedOn } from "./pages/apps.ts"
import { sentPackage } from "../src/client-steps.ts"

type Engine = "chromium" | "webkit"

const EXAMPLE_DIR = resolve(
  import.meta.dirname,
  "../../../packages/nessa-client/examples/student-workspace",
)

export async function loadStudentWorkspacePackage() {
  const manifestBytes = await readFile(resolve(EXAMPLE_DIR, "manifest.json"))
  const indexBytes = await readFile(resolve(EXAMPLE_DIR, "index.html"))
  return {
    manifest: manifestBytes.toString("base64"),
    assets: [{ path: "index.html", bytes: indexBytes.toString("base64") }],
  }
}

export async function saveStudySheetInWindow(
  { people, abort }: CheckContext,
  installer?: PersonClient,
) {
  const owner = await people.owner.app()
  const installs = installer ?? owner
  const pkg = await loadStudentWorkspacePackage()
  const review = await installs.calls.plugins.review({
    transfer: await sentPackage(installs, pkg),
  })
  assert.deepEqual([...review.requestedCapabilities].sort(), [
    "artifacts.change",
    "chats.change",
    "issues.change",
  ])
  await installs.calls.plugins.install(
    { transfer: await sentPackage(installs, pkg), reviewedDigest: review.digest },
    { requestId: `eval-${randomUUID()}` },
  )
  await installs.calls.plugins.setPinned(
    { appId: "student-workspace", sidebar: true },
    { requestId: `eval-${randomUUID()}` },
  )
  const own = (await installs.calls.plugins.list()).apps.find(
    (app) => app.appId === "student-workspace",
  )?.setup?.projectId
  assert.ok(own, "setup made the app's own project")

  const opened = await people.owner.window("chromium", { host: "desktop" })
  const { page } = opened
  await page
    .locator(".sidebar-mounted-app")
    .filter({ hasText: "Student workspace" })
    .click()
  const app = page
    .frameLocator('iframe[data-mounted-app-frame="student-workspace"]')
    .frameLocator("iframe")
  await app
    .getByRole("button", { name: /Systems & Algorithms/ })
    .first()
    .click()
  await app.getByRole("heading", { name: "Systems & Algorithms" }).waitFor()
  await app.getByRole("button", { name: "Save as study sheet" }).click()
  await app.getByRole("status").filter({ hasText: "Saved." }).waitFor()

  const listed = await waitFor(
    () => libraryRows(owner, { channelId: own }),
    (found) => found.rows.length === 1,
    abort,
    "PLUGIN-003 save-study-sheet-without-asking: one artifact in the app's own project, nothing asked",
  )
  const [sheet] = listed.rows
  assert.ok(sheet)
  assert.match(sheet.name, /study sheet\.md$/)
  assert.ok(sheet.conversationId)
  return { owner, opened, sheet: { ...sheet, conversationId: sheet.conversationId } }
}

export async function mountedAppSidebar(
  engine: Engine,
  { people, abort }: CheckContext,
): Promise<void> {
  const owner = await people.owner.app()
  const pkg = await loadStudentWorkspacePackage()
  const review = await owner.calls.plugins.review({
    transfer: await sentPackage(owner, pkg),
  })
  await owner.calls.plugins.install(
    { transfer: await sentPackage(owner, pkg), reviewedDigest: review.digest },
    { requestId: `eval-${randomUUID()}` },
  )

  const opened = await people.owner.window(engine, { host: "desktop" })
  const { page } = opened

  await openAppPage(page, abort, "student-workspace")
  const pinned = page.locator(
    '[data-installed-app-mount="student-workspace"] [role="switch"]',
  )
  await pinned.waitFor()
  assert.equal(await switchedOn(pinned), false)
  await pinned.click()
  await settledApps(page, abort, "Show student-workspace in the sidebar")
  await waitFor(
    () => switchedOn(pinned),
    (on) => on,
    abort,
    `${engine}: Show in the sidebar to turn on`,
  )
  await closeSettings(page, abort)

  const sidebarRow = page
    .locator(".sidebar-mounted-app")
    .filter({ hasText: "Student workspace" })
  await sidebarRow.waitFor()
  await sidebarRow.click()

  await page.locator('[data-cover="place-view"][data-place="app"]').waitFor()
  await page.locator('[data-mounted-app="student-workspace"]').waitFor()

  const outerFrame = page.frameLocator(
    'iframe[data-mounted-app-frame="student-workspace"]',
  )
  const innerFrame = outerFrame.frameLocator("iframe")
  const course = innerFrame.getByRole("button", { name: /Systems & Algorithms/ })
  const backToToday = innerFrame.getByRole("button", { name: "Today", exact: true })
  await innerFrame.getByRole("heading", { name: "Coming up" }).waitFor()
  await course.first().waitFor()

  const addBar = innerFrame.getByRole("textbox", { name: "Add to today" })
  await addBar.fill("CS 220 eval capture task")
  await addBar.press("Enter")
  await innerFrame.getByText("CS 220 eval capture task").first().waitFor()
  assert.equal(await addBar.inputValue(), "", `${engine}: add bar clears after Enter`)

  const views = innerFrame.getByRole("navigation", { name: "Views" })
  await views.getByRole("button", { name: "Week" }).click()
  await innerFrame.locator('[data-slot="event-calendar"]').waitFor()
  const pageScroll = () =>
    innerFrame.locator(".sw-main").evaluate((main) => main.scrollTop)
  await innerFrame.locator('[data-slot="event-calendar-day-column"]').first().hover()
  await page.mouse.wheel(0, 600)
  await waitFor(pageScroll, (top) => top > 0, abort, `${engine}: Week scrolls the page`)
  await page.mouse.wheel(0, -1200)
  await waitFor(pageScroll, (top) => top === 0, abort, `${engine}: Week scrolls back up`)
  await views.getByRole("button", { name: "Today" }).click()
  await innerFrame.getByRole("heading", { name: "Coming up" }).waitFor()

  const sandboxCheck = await innerFrame.locator("body").evaluate(() => {
    const hostTokens = document.getElementById("nessa-host-tokens")?.textContent ?? ""
    let parentBlocked = false
    try {
      void window.parent.document.title
    } catch {
      parentBlocked = true
    }
    return {
      hasBgToken: /--background:[^;]+;/.test(hostTokens),
      hasFgToken: /--foreground:[^;]+;/.test(hostTokens),
      parentBlocked,
    }
  })
  assert.equal(
    sandboxCheck.hasBgToken,
    true,
    `${engine}: host --background token delivered`,
  )
  assert.equal(
    sandboxCheck.hasFgToken,
    true,
    `${engine}: host --foreground token delivered`,
  )
  assert.equal(
    sandboxCheck.parentBlocked,
    true,
    `${engine}: nested iframe isolated from parent`,
  )

  await course.first().click()
  await innerFrame.getByRole("heading", { name: "Systems & Algorithms" }).waitFor()
  await backToToday.waitFor()

  await page.locator(".library-entry").click()
  await page.locator('[data-cover="place-view"][data-place="library"]').waitFor()
  await sidebarRow.click()
  await page.locator('[data-cover="place-view"][data-place="app"]').waitFor()
  await innerFrame.getByRole("heading", { name: "Systems & Algorithms" }).waitFor()

  await backToToday.click()
  await innerFrame.getByRole("heading", { name: "Coming up" }).waitFor()

  await sidebarRow.hover()
  await page.getByRole("button", { name: "More for Student workspace" }).click()
  await page.getByRole("menuitem", { name: "Unpin from sidebar" }).click()
  await waitFor(
    () => sidebarRow.count(),
    (count) => count === 0,
    abort,
    `${engine}: unpinned app row to leave the sidebar`,
  )
  await waitFor(
    () => page.locator('[data-mounted-app="student-workspace"]').count(),
    (count) => count === 0,
    abort,
    `${engine}: unpinned mounted app frame to unmount`,
  )

  assert.deepEqual(opened.errors(), [])
}
