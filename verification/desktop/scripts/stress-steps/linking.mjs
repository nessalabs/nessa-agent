import { browse } from "../lib/mdns-probe.mjs"
import { css, selectorFor } from "../lib/selectors.mjs"
import { join } from "node:path"
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { setTimeout as sleep } from "node:timers/promises"
import { spawn } from "node:child_process"
import { tmpdir } from "node:os"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  closeSettings,
  openLinkedDevices,
  peerExample,
  peerExampleBin,
  peerOutcome,
  switchLinking,
} from "../lib/stress-shared.mjs"
import replyStep from "./reply.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "linkings",
  default: 1,
  what: "times native linking is turned on and off again from Settings, each restarting the gateway, with a code opened by Pair a device while it is on",
  shuffled: 330,
}

/**
 * linking: native linking is turned on, then off, with the switch in
 * Settings › Connections › Linked devices; each time the gateway
 * saves config.json and starts itself again in the same
 * process, the window comes back to the new state, and the
 * message sent after it is answered. While it is on, the
 * gateway is found by a DNS-SD browse on its port, and Pair a
 * device opens a code with the window's own sign-in, in a
 * modal with one signal orb; Escape hides it, Show code
 * brings the same code back. A device then enters that code
 * the way the phone does, Approve in the modal (keeping its
 * fill on hover) makes it active and the device reads itself
 * paired; it is listed as the owner's phone, Pair a device
 * stays offered through the tab's polls, and Revoke drops it
 * with a "Revoked." that a later poll clears. A second code's
 * Cancel closes it, and leaving the tab and coming back still
 * shows linking on
 */
export default async function linkingStep(run, step, failures) {
  await run.exclusive(async () => {
    await openLinkedDevices(run.page)
    if (!(await switchLinking(run, true, failures))) return
    if (!(await announced(run, failures))) return
    if (!(await pairFromWindow(run, failures))) return
    // Away and back: the tab reads linking again, and it is still on.
    await closeSettings(run.page)
    await openLinkedDevices(run.page)
    if (!(await switchLinking(run, false, failures))) return
    await closeSettings(run.page)
  })
  // The restarted gateway still answers the conversation, in the window.
  if (failures.length === 0) await replyStep(run, step, failures)
}

/**
 * With linking on, the gateway is found on the local network the way a phone
 * that scanned the code finds it: a DNS-SD browse for `_nessa-link._tcp`
 * hears it on its native port, with its gateway id. Resolves whether it did.
 */
async function announced(run, failures) {
  const port = Number(run.nativeListen.split(":").pop())
  let heard = []
  for (
    let attempt = 0;
    attempt < 3 && !heard.some((each) => each.port === port);
    attempt++
  )
    heard = await browse("_nessa-link._tcp.local", 3_000)
  const gateway = heard.find((each) => each.port === port)
  if (!gateway) {
    failures.push(
      `the gateway was not announced on port ${port}; heard ${JSON.stringify(heard)}`,
    )
    return false
  }
  if (!gateway.txt.gw) failures.push("the announcement carries no gateway id")
  return Boolean(gateway.txt.gw)
}

/**
 * Pair a device on the Linked devices tab, with linking on: the window's own
 * sign-in opens a code, shown as a person pairing a phone sees it, never the
 * card that says this sign-in cannot manage credentials. The code opens in a
 * modal with the one signal orb, none of it drawn on the page; Escape hides
 * the modal and leaves the code open, and Show code brings back the same
 * code. The code enrolls the owner's phone with full access: the gateway
 * holds it as that class. Cancel in the modal then closes it and Pair a
 * device is offered again. Resolves whether all of that held.
 */
/** The class of a code that enrolls the owner's phone with full access. */
const OWNER_PHONE_CLASS = "gateway-owner-conversation-read-write"

async function pairFromWindow(run, failures) {
  const { page } = run
  const before = failures.length
  const dialog = page.locator(css.pairingDialog)
  const codeIn = async () =>
    (await dialog.locator('[data-slot="pairing-code-value"]').innerText()).replace(
      /\s+/g,
      "",
    )
  await page.locator(selectorFor.linkedAction("pair")).click()
  const shown = await waitFor(
    async () =>
      (await page.locator(css.linkedRefused).count()) > 0
        ? "refused"
        : (await dialog.locator(css.pairingCode).count()) > 0
          ? "code"
          : null,
    10_000,
  )
  if (shown !== "code") {
    failures.push(
      shown === "refused"
        ? "Pair a device was refused: the window's sign-in cannot manage credentials"
        : "Pair a device opened no modal with a code",
    )
    return false
  }
  // The orb gathers in, then stays live: animated, not drawn still.
  const orb = dialog.locator(css.signalOrb)
  const live = await waitFor(
    async () => (await orb.getAttribute("data-state").catch(() => null)) === "live",
    5_000,
  )
  if (!live)
    failures.push(
      `the pairing orb was ${await orb.getAttribute("data-state").catch(() => "missing")}, not live`,
    )
  if (run.evidence)
    await page
      .screenshot({ path: join(run.evidence, `pairing-${run.engine}-modal.png`) })
      .catch(() => {})
  const code = await codeIn()
  if (!code) failures.push("the pairing code shown was empty")
  // A phone paired from the window acts as the owner, with no share per chat.
  const classes = await run.client.pairing.pending().then(
    ({ items }) => items.map((item) => item.class),
    (error) => [String(error)],
  )
  if (classes.length !== 1 || classes[0] !== OWNER_PHONE_CLASS)
    failures.push(
      `the open code enrolls ${JSON.stringify(classes)}, not the owner's phone`,
    )
  // Settings is a fixed layer over the window: a modal portalled past it is
  // in the page but drawn underneath it, unseen.
  if (!(await dialog.evaluate((node) => Boolean(node.closest("[data-settings-layers]")))))
    failures.push("the pairing modal is not inside Settings, so it is drawn under it")
  const orbs = await dialog.locator(css.signalOrb).count()
  if (orbs !== 1) failures.push(`the pairing modal drew ${orbs} signal orbs, not 1`)
  if ((await page.locator(css.qrOrb).count()) > 0) failures.push("a QR orb was drawn")
  if ((await page.locator(`${css.linked} ${css.pairingCode}`).count()) > 0)
    failures.push("the pairing code was drawn on the tab, not only in the modal")
  await page.keyboard.press("Escape")
  await dialog
    .waitFor({ state: "detached", timeout: 10_000 })
    .catch(() => failures.push("Escape did not close the pairing modal"))
  await page.locator(selectorFor.linkedAction("show")).click()
  await dialog
    .waitFor({ timeout: 10_000 })
    .catch(() => failures.push("Show code did not open the pairing modal again"))
  const again = await codeIn().catch(() => "")
  if (again !== code)
    failures.push(`Show code showed ${JSON.stringify(again)}, not the open code`)
  if (failures.length !== before) return false
  // A device enters the code the way the phone does, is approved in this
  // modal, ends paired, and is revoked again from the list.
  if (!(await phonePairs(run, code, failures))) return false
  // A second code is cancelled from its modal.
  await page.locator(selectorFor.linkedAction("pair")).click()
  await dialog
    .locator(css.pairingCode)
    .waitFor({ timeout: 10_000 })
    .catch(() => failures.push("Pair a device opened no second code"))
  await dialog.locator(selectorFor.linkedAction("cancel")).click()
  await dialog
    .waitFor({ state: "detached", timeout: 10_000 })
    .catch(() => failures.push("the cancelled code's modal stayed open"))
  await page
    .locator(selectorFor.linkedAction("pair"))
    .waitFor({ timeout: 10_000 })
    .catch(() => failures.push("Pair a device was not offered again after cancelling"))
  return failures.length === before
}

/**
 * Pair a real device with the open `code`, the way the phone does: the
 * native client (`read_only_sync pair`, the device class an owner's phone
 * code accepts) redeems it on the native port, its key shows in the modal,
 * and Approve there makes it active. The client must read its own active
 * status, which is where a phone holding an older wire contract failed while
 * the window already listed it. Approve keeps its primary fill on hover. The
 * device is then listed as the owner's phone, Pair a device stays offered
 * through the tab's quiet polls, and Revoke drops it with a "Revoked." that a
 * later poll clears. Resolves whether all of that held. The modal is closed
 * and nothing is left open.
 */
async function phonePairs(run, code, failures) {
  const { page } = run
  const before = failures.length
  const dialog = page.locator(css.pairingDialog)
  const root = mkdtempSync(join(tmpdir(), "nessa-stress-phone-"))
  const stateRoot = join(root, "state")
  const cache = join(root, "cache")
  mkdirSync(stateRoot, { mode: 0o700 })
  mkdirSync(cache, { mode: 0o700 })
  const profile = join(root, "profile.json")
  writeFileSync(
    profile,
    JSON.stringify({
      stateRoot,
      stateDirectory: "device",
      cache,
      gatewayAddress: run.nativeAddress,
    }),
    { mode: 0o600 },
  )
  const child = spawn(peerExampleBin(), ["pair", profile], {
    stdio: ["pipe", "pipe", "pipe"],
  })
  let stdout = ""
  let stderr = ""
  child.stdout.setEncoding("utf8")
  child.stderr.setEncoding("utf8")
  child.stdout.on("data", (chunk) => (stdout += chunk))
  child.stderr.on("data", (chunk) => (stderr += chunk))
  const exited = new Promise((resolve) => child.once("exit", resolve))
  child.stdin.end(`${code}\n`)
  try {
    const approve = dialog.locator(selectorFor.linkedAction("approve"))
    const claimed = await approve
      .waitFor({ timeout: 30_000 })
      .then(() => true)
      .catch(() => false)
    if (!claimed) {
      failures.push(
        `the device's key never showed in the pairing modal: ${stderr.trim() || stdout.trim()}`,
      )
      return false
    }
    if (await approve.isDisabled()) failures.push("Approve was drawn disabled")
    // Hovered, Approve keeps a primary fill under its dark label: it must
    // not take the plain button's faint hover, which Deny shows.
    // Both are read once their fill has stopped moving: mid-transition, any
    // two buttons can differ.
    const deny = dialog.locator(selectorFor.linkedAction("deny"))
    await deny.hover()
    const plain = await restingFill(deny)
    await approve.hover()
    const fill = await restingFill(approve)
    if (fill === plain)
      failures.push(`hovered Approve has the plain button's fill ${plain}`)
    if (run.evidence)
      await page
        .screenshot({ path: join(run.evidence, `pairing-${run.engine}-approve.png`) })
        .catch(() => {})
    await approve.click()
    const status = await Promise.race([exited, sleep(30_000).then(() => "timeout")])
    let enrollment = peerOutcome(stdout)?.enrollment
    if (status === "timeout")
      failures.push(`the device's pairing did not finish: ${stderr.trim()}`)
    else {
      // `pair` can return once its claim is confirmed, before the approval
      // has activated it: ask the device again until it reads itself active.
      let read = { stderr: "" }
      for (let tries = 0; enrollment?.phase !== "active" && tries < 40; tries += 1) {
        if (tries > 0) await sleep(250)
        read = peerExample(["status", profile])
        enrollment = read.outcome?.enrollment ?? enrollment
      }
      if (enrollment?.phase !== "active")
        failures.push(
          `the device did not read itself paired (exit ${status}, ${enrollment?.phase ?? "no status"}): ${read.stderr || stderr.trim()}`,
        )
    }
    if (failures.length !== before) return false
    await page.keyboard.press("Escape")
    await dialog.waitFor({ state: "detached", timeout: 10_000 }).catch(() => {})
    const row = page.locator(
      `${css.linked} [data-credential="${enrollment.credentialId}"]`,
    )
    const listed = await row
      .waitFor({ timeout: 15_000 })
      .then(() => true)
      .catch(() => false)
    if (!listed) {
      failures.push("the paired device was not listed under Your devices")
      return false
    }
    if (!(await row.innerText()).includes(OWNER_PHONE_LABEL))
      failures.push(
        `the paired device is not listed as ${JSON.stringify(OWNER_PHONE_LABEL)}`,
      )
    if (!(await pairOfferedThroughPolls(run, failures))) return false
    await row.locator(selectorFor.linkedAction("revoke")).click()
    await row.locator(selectorFor.linkedAction("confirm-revoke")).click()
    await row
      .waitFor({ state: "detached", timeout: 15_000 })
      .catch(() => failures.push("the revoked device stayed listed"))
    const notice = page.locator(`${css.linked} [data-linked-notice]`)
    const said = await waitFor(
      async () =>
        ((await notice.innerText().catch(() => "")) || "").startsWith("Revoked."),
      5_000,
    )
    if (!said) failures.push("Revoke said nothing")
    // The next quiet poll has read the list without it: the line goes.
    const spent = await waitFor(async () => (await notice.count()) === 0, 15_000)
    if (!spent)
      failures.push(`"Revoked." stayed under the page after the list was read again`)
    return failures.length === before
  } finally {
    if (child.exitCode === null && child.signalCode === null) child.kill("SIGKILL")
    await exited
    rmSync(root, { recursive: true, force: true })
  }
}

/** A button's background once two reads 200 ms apart agree. */
async function restingFill(button) {
  const read = () => button.evaluate((node) => getComputedStyle(node).backgroundColor)
  let last = await read()
  for (let tries = 0; tries < 20; tries++) {
    await sleep(200)
    const now = await read()
    if (now === last) return now
    last = now
  }
  return last
}

/** How the window lists a phone paired with a code from the window. */
const OWNER_PHONE_LABEL = "Your phone · full access"

/**
 * Pair a device stays offered while the tab sits: its quiet poll, every few
 * seconds, is not a request the person waits on, so it does not grey the
 * button out. Sampled across more than one poll.
 */
async function pairOfferedThroughPolls(run, failures) {
  const pair = run.page.locator(selectorFor.linkedAction("pair"))
  const offered = await pair
    .waitFor({ timeout: 15_000 })
    .then(() => true)
    .catch(() => false)
  if (!offered) {
    failures.push("Pair a device was not offered once the device was paired")
    return false
  }
  const end = Date.now() + 9_000
  while (Date.now() < end) {
    if (await pair.isDisabled()) {
      failures.push("Pair a device greyed out while the tab only polled")
      return false
    }
    await sleep(100)
  }
  return true
}
