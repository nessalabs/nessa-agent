import type { Locator, Page } from "playwright"
import type { DesktopHost, Person, Window } from "../../src/api.ts"
import { waitFor } from "../../src/index.ts"
import { openSettingsTab, settingsPanel } from "../../src/window-settings.ts"

export async function hostWindow(
  person: Person,
  abort: AbortSignal,
): Promise<{ readonly window: Window; readonly host: DesktopHost }> {
  const window = await person.window("chromium", { host: "desktop" })
  if (window.host === undefined) throw new Error("the window opened without its host")
  await openAppsSettings(window.page, abort)
  return { window, host: window.host }
}

export async function openAppsSettings(page: Page, abort: AbortSignal): Promise<void> {
  await openSettingsTab(page, abort, "Workspace", "Apps")
  await page.locator("[data-create-app-id]:enabled").waitFor()
}

export async function createApp(
  page: Page,
  host: DesktopHost,
  appId: string,
  install: boolean,
  abort: AbortSignal,
): Promise<string> {
  const before = (await host.asked()).appConfirms.length
  await page.locator("[data-create-app-id]").fill(appId)
  await page.locator("[data-create-app]").click()
  const digest = await answerSetup(page, abort, appId, install)
  if (install) {
    const asked = await waitFor(
      () => host.asked(),
      (seen) => seen.appConfirms.length > before,
      abort,
      `the host to be told what was set up for ${appId}`,
    )
    const accepted = asked.appConfirms[before]
    if (accepted.appId !== appId || accepted.digest !== digest)
      throw new Error(`the host was told ${JSON.stringify(accepted)}`)
  }
  await settledApps(page, abort, `Create ${appId}`)
  return digest
}

export async function sheetCoveredBy(
  page: Page,
  appId: string,
): Promise<readonly string[]> {
  return page.locator(`[data-setup-sheet="${appId}"]`).evaluate((sheet) => {
    const style = document.createElement("style")
    style.textContent = "*, *::before, *::after { pointer-events: auto !important }"
    document.head.append(style)
    try {
      const shown = sheet.querySelectorAll(
        '[data-slot="dialog-title"], [data-setup-trust], [data-setup-ask], [data-setup-cancel], [data-setup-accept]',
      )
      const paints = (element: Element) => {
        const { backgroundColor, backgroundImage, visibility } = getComputedStyle(element)
        return (
          visibility === "visible" &&
          (backgroundImage !== "none" ||
            !/^(transparent|.*[,/]\s*0\))$/.test(backgroundColor))
        )
      }
      return Array.from(shown).flatMap((each) => {
        each.scrollIntoView({ block: "nearest" })
        const box = each.getBoundingClientRect()
        const stack = document.elementsFromPoint(
          box.left + box.width / 2,
          box.top + box.height / 2,
        )
        const at = stack.findIndex((element) => sheet.contains(element))
        if (at === -1) return [`${each.textContent}: not at its own place`]
        return stack
          .slice(0, at)
          .filter(paints)
          .map((cover) => `${each.textContent}: ${cover.className || cover.tagName}`)
      })
    } finally {
      style.remove()
    }
  })
}

export async function answerSetup(
  page: Page,
  abort: AbortSignal,
  appId: string,
  setUp: boolean,
): Promise<string> {
  const sheet = page.locator(`[data-setup-sheet="${appId}"]`)
  await waitFor(
    () => sheet.count(),
    (count) => count === 1,
    abort,
    `the setup sheet for ${appId}`,
  )
  const digest = await sheet.getAttribute("data-setup-digest")
  if (digest === null) throw new Error(`the setup sheet for ${appId} names no package`)
  const covered = await sheetCoveredBy(page, appId)
  if (covered.length > 0)
    throw new Error(`the setup sheet for ${appId} is drawn under ${covered.join(", ")}`)
  await sheet.locator(setUp ? "[data-setup-accept]" : "[data-setup-cancel]").click()
  await waitFor(
    () => sheet.count(),
    (count) => count === 0,
    abort,
    `the setup sheet for ${appId} to close`,
  )
  return digest
}

export async function settledApps(
  page: Page,
  abort: AbortSignal,
  what: string,
): Promise<void> {
  const working = page.locator(
    `${settingsPanel} :is([data-create-app], [data-installed-app-open], [data-installed-app-stop])`,
    { hasText: /…$/ },
  )
  const held = page.locator(
    `${settingsPanel} :is([data-installed-app-grants] [role="switch"], [data-installed-app-uninstall]):disabled`,
  )
  await waitFor(
    async () => (await working.count()) + (await held.count()),
    (count) => count === 0,
    abort,
    `${what} to finish`,
  )
  const said = page.locator('[data-installed-apps-said="problem"]')
  if ((await said.count()) > 0)
    throw new Error(`${what} ended in a refusal: ${await said.innerText()}`)
}

export function grantSwitches(page: Page, appId: string): Locator {
  return page.locator(`[data-installed-app-grants="${appId}"] [role="switch"]`)
}

export async function switchedOn(item: Locator): Promise<boolean> {
  return (await item.getAttribute("aria-checked")) === "true"
}
