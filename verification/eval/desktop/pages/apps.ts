import type { Locator, Page } from "playwright"
import { randomUUID } from "node:crypto"
import type { DesktopHost, Person, PersonClient, Window } from "../../src/api.ts"
import { waitFor } from "../../src/index.ts"
import { openSettings, settingsPanel } from "../../src/window-settings.ts"
import { changedStarter } from "../apps.ts"

export async function hostWindow(
  person: Person,
  abort: AbortSignal,
  options: { readonly userAgent?: string } = {},
): Promise<{ readonly window: Window; readonly host: DesktopHost }> {
  const window = await person.window("chromium", { host: "desktop", ...options })
  if (window.host === undefined) throw new Error("the window opened without its host")
  await openAppsSettings(window.page, abort)
  return { window, host: window.host }
}

export async function openAppsSettings(page: Page, abort: AbortSignal): Promise<void> {
  await openSettings(page, abort, "Plugins")
  await page.locator(`${settingsPanel} [data-plugins]`).waitFor()
}

export const appCard = (appId: string) => `${settingsPanel} [data-plugin="app:${appId}"]`

export async function openAppPage(
  page: Page,
  abort: AbortSignal,
  appId: string,
): Promise<void> {
  await openAppsSettings(page, abort)
  await page.locator(`${appCard(appId)} [data-slot="plugin-tile"]`).click()
  await page.locator(`[data-installed-app="${appId}"]`).waitFor()
}

export async function offerApp(
  owner: PersonClient,
  appId: string,
  runtime?: "node",
): Promise<string> {
  const { package: pkg, review } = await changedStarter(
    owner,
    appId,
    "1.0.0",
    (manifest) => ({ ...manifest, source: "apps.example.com" }),
    runtime,
  )
  await owner.apps.approveVersion(
    appId,
    review.digest,
    { approved: true, package: pkg },
    randomUUID(),
  )
  return review.digest
}

export async function pressAdd(page: Page, appId: string, digest: string): Promise<void> {
  const id = `catalogue:${appId}:${digest}`
  await page.locator(`[data-plugin="${id}"] [data-slot="plugin-tile"]`).click()
  await page.locator(`[data-plugin-page="${id}"] [data-plugin-add]`).click()
}

export async function addApp(
  page: Page,
  host: DesktopHost,
  appId: string,
  offered: string,
  install: boolean,
  abort: AbortSignal,
): Promise<string> {
  const before = (await host.asked()).appConfirms.length
  await pressAdd(page, appId, offered)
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
    await page.locator(`[data-installed-app="${appId}"]`).waitFor()
  }
  await settledApps(page, abort, `Add ${appId}`)
  await openAppsSettings(page, abort)
  return digest
}

export async function uninstallApp(
  page: Page,
  abort: AbortSignal,
  appId: string,
): Promise<void> {
  await page.locator(`[data-installed-app-uninstall="${appId}"]`).click()
  await page.locator(`[data-uninstall-app="${appId}"] [data-uninstall-confirm]`).click()
  await page.locator(`${settingsPanel} [data-plugins]`).waitFor()
  await page.locator(appCard(appId)).waitFor({ state: "detached" })
  await settledApps(page, abort, `Uninstall ${appId}`)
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
    `${settingsPanel} :is([data-installed-app-changing], [data-plugin-add][aria-busy])`,
  )
  await waitFor(
    () => working.count(),
    (count) => count === 0,
    abort,
    `${what} to finish`,
  )
  const said = page.locator(`${settingsPanel} [data-plugins-refused]`)
  if ((await said.count()) > 0)
    throw new Error(`${what} ended in a refusal: ${await said.first().innerText()}`)
}

export function grantSwitches(page: Page, appId: string): Locator {
  return askSwitch(page, appId, "localCode", "notifications", "tray")
}

export function askSwitch(page: Page, appId: string, ...asks: string[]): Locator {
  const rows = asks.map((ask) => `[data-installed-app-ask="${ask}"]`).join(", ")
  return page
    .locator(`[data-installed-app-grants="${appId}"] :is(${rows})`)
    .getByRole("switch")
}

export async function switchedOn(item: Locator): Promise<boolean> {
  return (await item.getAttribute("aria-checked")) === "true"
}
