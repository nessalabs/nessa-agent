import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import {
  LARGE_PAGE,
  LARGE_PAGE_PATH,
} from "../../../../scripts/mcp-test-server/scenarios/stress/desktop.mjs"
import { basename } from "node:path"
import { createHash, randomUUID } from "node:crypto"
import { css } from "../lib/selectors.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { prompt, send, settled } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "largeApps",
  default: 1,
  what: "an HTML page past one socket frame made into an app through @nessa/client: the page goes to the gateway in parts, the starter answers the package as a transfer read back whole, a part swapped after review installs nothing, and the reviewed package installs and reads back byte for byte",
  after: 290,
}

/**
 * largeApp: the agent publishes an HTML page whose package is past one
 * socket frame, and Install as app in the window's Outputs
 * makes it an app: the page goes to the gateway in parts, the
 * starter's package comes back as a transfer read whole, the
 * system's dialog names its digest, and the gateway keeps
 * exactly that package and page. A copy with one byte of the
 * page swapped after review is refused and nothing installed
 */
export default async function largeAppStep(run, step, failures) {
  // The person's path: the agent publishes a page past one socket frame,
  // and Install as app in Outputs reviews, confirms and installs it.
  const text = prompt(run, STRESS.largePage, step)
  const seen = await send(run, run.main.id, text, failures)
  const { turn } = await settled(run, run.main.id, seen, text, "completed", failures)
  if (!turn) return
  const name = basename(LARGE_PAGE_PATH)
  const appId = name.slice(0, name.lastIndexOf("."))
  const pageDigest = `sha256:${createHash("sha256").update(LARGE_PAGE).digest("hex")}`
  const said = (turn.parts ?? []).map((part) => part.text ?? "").join("")
  if (!said.includes(`${SAYS.published}${pageDigest}`)) {
    failures.push(`the large page turn said ${said.slice(0, 300)}, not its digest`)
    return
  }
  const page = run.page
  const until = (locator, state = "visible") =>
    locator
      .waitFor({ state, timeout: 15_000 })
      .then(() => true)
      .catch(() => false)
  let confirm = null
  await run.exclusive(async () => {
    await openStressConversation(page, run.main.id, run.main.title)
    await page.locator(css.focusedPane).locator("[data-chat-context-button]").click()
    const outputsRow = page
      .locator("[data-chat-details-card] .chat-context-output")
      .filter({ hasText: name })
      .locator(".chat-context-output-open")
    if (!(await until(outputsRow))) {
      failures.push(`the details card's Outputs does not list ${name}`)
      return
    }
    await outputsRow.click()
    const outputs = page.locator("[data-outputs-view]")
    const row = outputs.getByRole("treeitem", { name })
    if (!(await until(row))) {
      failures.push(`Outputs does not list ${name}`)
      return
    }
    await row.click()
    const asked = await page.evaluate(() => window.__fakeHostAppConfirms.length)
    await page.evaluate(() => window.__fakeHostAppAnswers.push(true))
    await page.locator('[data-slot="focus-view-menu-trigger"]').click()
    const install = page.locator('[data-output-action="installApp"]')
    if (!(await until(install))) {
      failures.push(`Outputs offers no Install as app for ${name}`)
      await page.evaluate(() => window.__fakeHostAppAnswers.pop())
      return
    }
    await install.click()
    confirm = await waitFor(
      () => page.evaluate((from) => window.__fakeHostAppConfirms[from] ?? null, asked),
      20_000,
    )
    if (confirm?.appId !== appId)
      failures.push(`Install as app asked the system's dialog ${JSON.stringify(confirm)}`)
    for (let press = 0; press < 3 && (await outputs.count()) > 0; press += 1) {
      await page.keyboard.press("Escape")
      await outputs.waitFor({ state: "detached", timeout: 1_000 }).catch(() => {})
    }
  })
  if (!confirm) return
  try {
    const read = await waitFor(
      () => run.client.apps.read(appId).catch(() => null),
      15_000,
    )
    if (!read) {
      failures.push(`Install as app on ${name} installed nothing`)
      return
    }
    if (read.review.digest !== confirm.digest)
      failures.push(
        `the gateway kept ${read.review.digest}, not the ${confirm.digest} the dialog named`,
      )
    if (JSON.stringify(read.package).length <= 64 * 1024)
      failures.push("the large page's package fits one frame; the step tests nothing")
    const entry = read.package.assets.find(
      (asset) => asset.path === read.review.entrypoint,
    )
    if (Buffer.from(entry?.bytes ?? "", "base64").toString() !== LARGE_PAGE)
      failures.push("the installed page is not the page the agent published")

    // The same package with one byte changed after review is refused.
    const swapped = structuredClone(read.package)
    const swappedEntry = swapped.assets.find(
      (asset) => asset.path === read.review.entrypoint,
    )
    const bytes = Buffer.from(swappedEntry.bytes, "base64")
    bytes[bytes.length - 20] ^= 1
    swappedEntry.bytes = bytes.toString("base64")
    await run.client.apps.uninstall(appId, randomUUID())
    const refused = await run.client.apps
      .install(swapped, read.review.digest, randomUUID())
      .then(
        () => "allowed",
        (error) => {
          for (let each = error; each; each = each.cause) if (each.code) return each.code
          return String(error?.message ?? error)
        },
      )
    if (refused !== "app_package_invalid")
      failures.push(`a page swapped after review answered ${refused}`)
    if ((await run.client.apps.installed()).some((app) => app.appId === appId))
      failures.push("a page swapped after review was installed")
  } finally {
    await run.client.apps.uninstall(appId, randomUUID()).catch(() => undefined)
  }
}
