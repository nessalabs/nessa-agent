import { STARTING } from "../lib/fake-host.mjs"
import { css, selectorFor } from "../lib/selectors.mjs"
import { log } from "../lib/cli.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { unlockRequestedVault } from "../lib/vault.mjs"
import replyStep from "./reply.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "launches",
  default: 1,
  what: "window reloads while the host is still starting the gateway: no startup screen, and the conversation listed as soon as it is up",
  shuffled: 500,
}

/**
 * launch: the window is reloaded while the host is still starting the
 * gateway: the host holds the window's read, a quiet
 * "Connecting" splash covers the window (no empty workspace,
 * no unlock dialog) and lifts once it lists, the startup
 * screen never covers it, and once the gateway is up the
 * window lists the conversation and the message sent after
 * it is answered
 */
export default async function launchStep(run, step, failures) {
  await run.exclusive(async () => {
    const page = run.page
    const removeKey = () =>
      page.evaluate((key) => sessionStorage.removeItem(key), STARTING.key)
    // The window opens while the host is still starting the gateway, as at
    // every launch: the host holds its read until the gateway is up.
    await page.evaluate((key) => sessionStorage.setItem(key, "1"), STARTING.key)
    let covered
    let askedWhileStarting
    let splash
    try {
      await page.reload()
      // Meanwhile the window shows its quiet splash over everything: no
      // empty workspace ("No sessions yet") and no unlock dialog, which
      // would ask a gateway that is not there yet.
      splash = await connectingSplash(page)
      // Whatever the window shows meanwhile, it is never the startup
      // screen: the gateway did not fail, it is starting.
      covered = await page
        .locator(css.startupScreen)
        .waitFor({ timeout: LAUNCH_STARTING_MS })
        .then(() => true)
        .catch(() => false)
      // And the window did ask while it was starting: the hold was met.
      askedWhileStarting = await page.evaluate(
        () => window.__fakeHostAsked.load_gateway_endpoint,
      )
    } finally {
      // Up, whatever happened: a later reload must not find it starting.
      // A page mid-navigation refuses the evaluate; the next one may not.
      await removeKey().catch(() => removeKey().catch(() => {}))
    }
    if (covered) {
      failures.push("the window showed the startup screen while the gateway was starting")
      return
    }
    if (!(askedWhileStarting > 0)) {
      failures.push("the window did not ask for the gateway while it was starting")
      return
    }
    if (splash) {
      failures.push(splash)
      return
    }
    const started = Date.now()
    const listed = await page
      .locator(selectorFor.sessionListRowFor(run.main.id))
      .waitFor({ timeout: LAUNCH_LISTED_MS })
      .then(() => true)
      .catch(() => false)
    if (!listed) {
      failures.push(
        `the window did not list the main conversation within ${LAUNCH_LISTED_MS}ms of the gateway being up`,
      )
      return
    }
    log(`launch: listed ${Date.now() - started}ms after the gateway was up`)
    const lifted = await page
      .locator(css.connectingSplash)
      .waitFor({ state: "detached", timeout: SPLASH_LEAVE_MS })
      .then(() => true)
      .catch(() => false)
    if (!lifted) {
      failures.push("the connecting splash still covers the window after it listed")
      return
    }
    if ((await page.locator(css.startupScreen).count()) > 0) {
      failures.push("the startup screen covers the window after the gateway was up")
      return
    }
    // A slow launch: startup runs past the host's hold of the window's
    // read (a busy Mac took 26.7 s against the 15 s hold). The host refuses
    // the read as still starting, which is no failure: the window must not
    // cover itself with "couldn't start", and lists the conversation once
    // the gateway is up. The hold is shortened for this launch only.
    if (!(await slowLaunch(run, failures))) return
    await unlockRequestedVault(run.client, page)
    await openStressConversation(page, run.main.id, run.main.title)
  })
  if (failures.length === 0) await replyStep(run, step, failures)
}

/**
 * The `launch` step's host stays "starting" this long after the window is
 * reloaded, well under the host's hold (`STARTING.waitMs`). A refused window
 * covers itself with the startup screen at once, which is what the step
 * checks; `LAUNCH_LISTED_MS` only bounds how long listing may take once the
 * gateway is up.
 */
const LAUNCH_STARTING_MS = 3_000

const LAUNCH_LISTED_MS = 10_000

/** A slow launch's hold: short, so outlasting it costs the run little. */
const SLOW_LAUNCH_HOLD_MS = 1_000

/** How long the connecting splash may take to fade once the window lists. */
const SPLASH_LEAVE_MS = 2_000

/**
 * The `launch` step's first look after a reload while the gateway starts:
 * the splash is up and on top at the window's centre, nothing of the empty
 * workspace shows through, and no unlock dialog asked yet. A sentence when
 * one of those fails; null when all hold.
 */
async function connectingSplash(page) {
  const shown = await page
    .locator(css.connectingSplash)
    .waitFor({ timeout: LAUNCH_STARTING_MS })
    .then(() => true)
    .catch(() => false)
  if (!shown)
    return "the window showed no connecting splash while the gateway was starting"
  const look = await page.evaluate(
    ([splashSelector, vaultSelector]) => {
      const splash = document.querySelector(splashSelector)
      const centre = document.elementFromPoint(innerWidth / 2, innerHeight / 2)
      const corner = document.elementFromPoint(innerWidth - 4, innerHeight - 4)
      return {
        on: Boolean(
          splash &&
          centre &&
          splash.contains(centre) &&
          corner &&
          splash.contains(corner),
        ),
        word: splash?.textContent?.trim() ?? "",
        vault: document.querySelectorAll(vaultSelector).length,
        empty: [...document.querySelectorAll("body *")].some(
          (node) =>
            node.childElementCount === 0 &&
            node.textContent?.trim() === "No sessions yet" &&
            !splash?.contains(node) &&
            (() => {
              const box = node.getBoundingClientRect()
              const top = document.elementFromPoint(
                box.x + box.width / 2,
                box.y + box.height / 2,
              )
              return Boolean(top && node.contains(top))
            })(),
        ),
      }
    },
    [css.connectingSplash, css.vaultDialog],
  )
  if (!look.on)
    return "the connecting splash did not cover the window while the gateway was starting"
  if (!look.word.includes("Connecting"))
    return `the connecting splash said ${JSON.stringify(look.word)}, not "Connecting"`
  if (look.empty)
    return "the empty workspace showed through while the gateway was starting"
  if (look.vault > 0) return "the unlock dialog opened before the gateway was up"
  return null
}

/**
 * The `launch` step's slow launch: the host's startup outlasts its hold of
 * the window's read, so the window is refused as still starting. True when
 * the window stayed uncovered and listed the main conversation once up.
 */
async function slowLaunch(run, failures) {
  const page = run.page
  const removeKey = () =>
    page.evaluate((key) => sessionStorage.removeItem(key), STARTING.key)
  await page.evaluate(
    ([key, hold]) => sessionStorage.setItem(key, String(hold)),
    [STARTING.key, SLOW_LAUNCH_HOLD_MS],
  )
  let covered
  let refused
  let splashed
  try {
    await page.reload()
    // Wait until the host has refused at least once as still starting.
    const passed = await page
      .waitForFunction(() => window.__fakeHostStillStarting > 0, null, {
        timeout: SLOW_LAUNCH_HOLD_MS + LAUNCH_STARTING_MS,
      })
      .then(() => true)
      .catch(() => false)
    refused = passed
    // And a little after: the refusal has reached the window by now.
    covered = await page
      .locator(css.startupScreen)
      .waitFor({ timeout: LAUNCH_STARTING_MS })
      .then(() => true)
      .catch(() => false)
    // Refused as still starting is no failure: the splash stays up.
    splashed = (await page.locator(css.connectingSplash).count()) > 0
  } finally {
    await removeKey().catch(() => removeKey().catch(() => {}))
  }
  if (!refused) {
    failures.push("the slow launch's startup never outlasted the host's hold")
    return false
  }
  if (covered) {
    failures.push(
      "the window showed the startup screen for a startup still running past the host's hold",
    )
    return false
  }
  if (!splashed) {
    failures.push(
      "the connecting splash lifted while the host still said the gateway was starting",
    )
    return false
  }
  const listed = await page
    .locator(selectorFor.sessionListRowFor(run.main.id))
    .waitFor({ timeout: LAUNCH_LISTED_MS })
    .then(() => true)
    .catch(() => false)
  if (!listed) {
    failures.push(
      `after a slow launch the window did not list the main conversation within ${LAUNCH_LISTED_MS}ms of the gateway being up`,
    )
    return false
  }
  if ((await page.locator(css.startupScreen).count()) > 0) {
    failures.push("the startup screen covers the window after a slow launch was up")
    return false
  }
  return true
}
