import { css, keys, names } from "../lib/selectors.mjs"
import { join } from "node:path"
import { randomUUID } from "node:crypto"
import { waitFor } from "../lib/gateway-stack.mjs"
import { closeSettings } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "appDesktops",
  default: 1,
  what: "an installed app that asks for notifications and a tray item: installed without this computer's Install dialog it is granted neither, Settings shows a switch for each and nothing else, the host is asked to turn one on and off, and uninstalling leaves no grant",
  after: 280,
}

/**
 * appDesktop: an installed app that asks for notifications and a tray
 * item, installed without this computer's dialog: it is
 * granted neither; Settings shows a switch for each, the host
 * is asked to turn one on and then off, and uninstalling
 * leaves no grant. Then a dynamic app installed the same way:
 * its program may not run and Open hands it no credential;
 * Cancel in its own dialog leaves it off, Allow hands one, and
 * off drops it
 */
export default async function appDesktopStep(run, step, failures) {
  const appId = `stress-d${step.index}-s${run.knobs.seed}`
  const page = run.page
  // Installed by the owner from outside Settings, as a CLI or agent does:
  // the package asks for notifications and a tray item.
  const made = await run.client.apps.starter(appId, "1.0.0")
  const manifest = JSON.parse(Buffer.from(made.package.manifest, "base64").toString())
  manifest.desktop = ["notifications", "tray"]
  const pkg = {
    ...made.package,
    manifest: Buffer.from(JSON.stringify(manifest)).toString("base64"),
  }
  const review = await run.client.apps.review(pkg)
  await run.client.apps.install(pkg, review.digest, randomUUID())
  const grantsSwitch = (n) =>
    page.locator(`[data-installed-app-grants="${appId}"] [role="switch"]`).nth(n)
  const checked = async (n) =>
    (await grantsSwitch(n).getAttribute("aria-checked")) === "true"
  await run.exclusive(async () => {
    if (!(await page.$(css.settings))) await page.keyboard.press(keys.settings)
    await page.locator(css.settingsCategory, { hasText: names.workspaceSettings }).click()
    await page.locator(css.settingsTab, { hasText: names.installedApps }).click()
    await page.locator(`[data-installed-app-open="${appId}"]`).click({ timeout: 10_000 })
    await page
      .locator(`[data-installed-app-grants="${appId}"] [role="switch"]`)
      .nth(1)
      .waitFor({ timeout: 10_000 })
      .catch(() => failures.push("Settings shows no switch for what the app asks for"))
    const switches = await page
      .locator(`[data-installed-app-grants="${appId}"] [role="switch"]`)
      .count()
    if (switches !== 2)
      failures.push(`Settings shows ${switches} switches for an app that asks for two`)
    if ((await checked(0)) || (await checked(1)))
      failures.push(
        "an app installed without this computer's dialog was granted something",
      )
    if (run.evidence)
      await page.screenshot({
        path: join(run.evidence, `app-desktop-${run.engine}-settings.png`),
      })
    await grantsSwitch(0).click()
    if (!(await waitFor(() => checked(0), 10_000)))
      failures.push("turning notifications on never showed on")
    await grantsSwitch(0).click()
    if (!(await waitFor(async () => !(await checked(0)), 10_000)))
      failures.push("turning notifications off never showed off")
    const changes = await page.evaluate(
      (id) => window.__fakeHostAppGrantChanges.filter((each) => each.appId === id),
      appId,
    )
    if (
      JSON.stringify(changes.map((each) => [each.request, each.on])) !==
      JSON.stringify([
        ["notifications", true],
        ["notifications", false],
      ])
    )
      failures.push(`the host was asked ${JSON.stringify(changes)}`)

    await page.locator(`[data-installed-app-stop="${appId}"]`).click()
    await page
      .locator(`[data-installed-app-open="${appId}"]`)
      .waitFor({ timeout: 10_000 })
      .catch(() => failures.push("the app never stopped"))
    await page.locator(`[data-installed-app-uninstall="${appId}"]`).click()
    await page
      .locator(`[data-installed-app="${appId}"]`)
      .waitFor({ state: "detached", timeout: 10_000 })
      .catch(() => failures.push("the uninstalled app is still listed"))
    const left = await page.evaluate(
      (id) => window.__TAURI_INTERNALS__.invoke("installed_app_grants", { appId: id }),
      appId,
    )
    if (left.requested.length > 0 || left.granted.length > 0)
      failures.push(`uninstalling left grants ${JSON.stringify(left)}`)
    await closeSettings(page)
  })
  await appLocalCode(run, `${appId}-code`, failures)
}

/**
 * A dynamic app installed from outside this computer's dialog may not run
 * its program here: Settings shows "Runs its own program" off, Open hands no
 * credential, turning it on asks first and then hands one, and turning it
 * off drops the credential and ends the app's credentials at the gateway.
 */
async function appLocalCode(run, appId, failures) {
  const page = run.page
  const made = await run.client.apps.starter(appId, "1.0.0", "node")
  const review = await run.client.apps.review(made.package)
  await run.client.apps.install(made.package, review.digest, randomUUID())
  const program = page.locator(`[data-installed-app-grants="${appId}"] [role="switch"]`)
  const on = async () => (await program.getAttribute("aria-checked")) === "true"
  const handed = () =>
    page.evaluate(
      (id) => window.__fakeHostAppCredentials.filter((each) => each.appId === id).length,
      appId,
    )
  await run.exclusive(async () => {
    if (!(await page.$(css.settings))) await page.keyboard.press(keys.settings)
    await page.locator(css.settingsCategory, { hasText: names.workspaceSettings }).click()
    await page.locator(css.settingsTab, { hasText: names.installedApps }).click()
    await page.locator(`[data-installed-app-open="${appId}"]`).click({ timeout: 10_000 })
    await program
      .waitFor({ timeout: 10_000 })
      .catch(() =>
        failures.push("Settings shows no switch for running the app's program"),
      )
    if (await on())
      failures.push("a program installed without this computer's dialog may run")
    if ((await handed()) > 0)
      failures.push("Open handed a credential to a program this computer never allowed")
    if ((await program.count()) !== 1) {
      await closeSettings(page)
      return
    }

    // Cancel in its dialog leaves it off.
    await page.evaluate(() => window.__fakeHostAppAnswers.push(false))
    await program.click()
    await new Promise((settled) => setTimeout(settled, 300))
    if (await on()) failures.push("running the app's program turned on after Cancel")

    await page.evaluate(() => window.__fakeHostAppAnswers.push(true))
    await program.click()
    if (!(await waitFor(on, 10_000)))
      failures.push("running the app's program never showed on after Allow")
    if (!(await waitFor(async () => (await handed()) === 1, 10_000)))
      failures.push("allowing the app's program handed it no credential")
    if (run.evidence)
      await page.screenshot({
        path: join(run.evidence, `app-local-code-${run.engine}-allowed.png`),
      })

    await program.click()
    if (!(await waitFor(async () => !(await on()), 10_000)))
      failures.push("running the app's program never showed off")
    const kept = await page.evaluate(
      (id) =>
        window.__TAURI_INTERNALS__.invoke("installed_app_has_credential", { appId: id }),
      appId,
    )
    if (kept) failures.push("turning the app's program off left its credential")
    const asked = await page.evaluate(
      (id) =>
        window.__fakeHostAppGrantChanges
          .filter((each) => each.appId === id)
          .map((each) => [each.request, each.on]),
      appId,
    )
    if (
      JSON.stringify(asked) !==
      JSON.stringify([
        ["localCode", true],
        ["localCode", false],
      ])
    )
      failures.push(`the host was asked ${JSON.stringify(asked)}`)

    await page
      .locator(`[data-installed-app-stop="${appId}"]`)
      .click({ timeout: 2_000 })
      .catch(() => undefined)
    await page.locator(`[data-installed-app-uninstall="${appId}"]`).click()
    await page
      .locator(`[data-installed-app="${appId}"]`)
      .waitFor({ state: "detached", timeout: 10_000 })
      .catch(() => failures.push("the uninstalled dynamic app is still listed"))
    await closeSettings(page)
  })
}
