import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { css } from "../lib/selectors.mjs"
import { gatewayHost } from "../lib/fake-host.mjs"
import { randomUUID } from "node:crypto"
import { setTimeout as sleep } from "node:timers/promises"
import { waitFor } from "../lib/gateway-stack.mjs"
import { prompt, seenTurns, settled, titleOf } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "menuPanels",
  default: 1,
  what: "times the menu-bar panel is opened over the run: its tabs are page dots after the chat's name, a message sent there wears the chat accent and its rim, the model's name shows only after a 2 s hover, the + tray grows out of + and its Agent downloads page is rows of a name and one word, the chat's Details sheet has no Approvals group, a Messages row takes no sideways swipe, and a chat archived from its row's menu (Shift+F10) leaves a row card whose Undo brings it back",
  shuffled: 510,
}

export default async function menuPanelStep(run, step, failures) {
  const page = await panelWindow(run)
  try {
    const strip = page.locator(css.panelTabs)
    if (
      !(await strip.waitFor({ timeout: 30_000 }).then(
        () => true,
        () => false,
      ))
    ) {
      failures.push("the panel drew no tab strip")
      return
    }
    if ((await strip.getAttribute("data-variant")) !== "dots")
      failures.push("the panel's tabs are not page dots")
    // Messages, then the main conversation from its row: a chat opened
    // from the list takes a dot, and its name leads the strip.
    await page.locator(css.panelMessages).click()
    const rowFor = (title) =>
      page.locator(css.panelListRow).filter({ hasText: title }).first()
    if (
      !(await rowFor(run.main.title)
        .waitFor({ timeout: 15_000 })
        .then(
          () => true,
          () => false,
        ))
    ) {
      failures.push(
        `the panel's Messages does not list ${JSON.stringify(run.main.title)}`,
      )
      return
    }
    const dotsBefore = await page.locator(css.panelDot).count()
    await rowFor(run.main.title).click()
    await panelNamed(page, run.main.title, failures)
    const dots = await page.locator(css.panelDot).count()
    if (dots !== dotsBefore + 1)
      failures.push(`opening a chat left ${dots} dots, not ${dotsBefore + 1}`)
    // The selected dot is the bar: wider than every other dot, once its
    // width has settled.
    const widths = () =>
      page.locator(css.panelDot).evaluateAll((all) =>
        all.map((dot) => ({
          width: dot.getBoundingClientRect().width,
          selected: dot.closest("[data-active]") !== null,
        })),
      )
    const oneBar = (all) => {
      const bar = all.filter((each) => each.selected)
      return (
        bar.length === 1 &&
        all.every((each) => each.selected || each.width + 6 <= bar[0].width)
      )
    }
    if (!(await waitFor(async () => oneBar(await widths()), 5_000)))
      failures.push(
        `the selected dot is not the one bar: ${JSON.stringify(await widths())}`,
      )
    // A message sent from the panel wears the chat accent and its rim.
    const text = prompt(run, STRESS.reply, step, " from the panel")
    const seen = await seenTurns(run, run.main.id)
    const box = page.locator(css.panelComposer)
    await box.click()
    await page.keyboard.type(text)
    await page.keyboard.press("Enter")
    run.sent.set(run.main.id, (run.sent.get(run.main.id) ?? 0) + 1)
    await settled(run, run.main.id, seen, text, "completed", failures)
    const bubble = page.locator(css.sentBubble).filter({ hasText: text }).first()
    if (
      !(await bubble.waitFor({ timeout: 15_000 }).then(
        () => true,
        () => false,
      ))
    ) {
      failures.push("the panel does not show the message it sent")
    } else {
      // Its colours are nessa_ui's to choose: the bubble must wear the chat
      // accent and its rim, whatever values the theme gives them.
      const paint = await bubble.evaluate((node) => {
        const probe = document.createElement("span")
        probe.style.background = "var(--nessa-chat-accent)"
        probe.style.boxShadow = "var(--nessa-chat-accent-rim)"
        node.parentElement.append(probe)
        const want = getComputedStyle(probe)
        const style = getComputedStyle(node)
        const paint = {
          background: style.backgroundColor,
          accent: want.backgroundColor,
          shadow: style.boxShadow,
          rim: want.boxShadow,
        }
        probe.remove()
        return paint
      })
      if (
        paint.accent === "rgba(0, 0, 0, 0)" ||
        paint.rim === "none" ||
        paint.background !== paint.accent ||
        !paint.shadow.includes(paint.rim)
      )
        failures.push(
          `a sent bubble does not wear the chat accent and its rim: ${JSON.stringify(paint)}`,
        )
    }
    // The panel has no workspace, so its reply is looked for on the page.
    const echo = `${SAYS.echo}${text}`
    if (
      !(await page
        .getByText(echo)
        .first()
        .waitFor({ timeout: 30_000 })
        .then(
          () => true,
          () => false,
        ))
    )
      failures.push(`the panel does not show ${JSON.stringify(echo)}`)
    await panelComposerControls(page, failures)
    await panelDetailsSheet(page, failures)
    // A chat archived from Messages leaves a row card with its avatar,
    // and the card's Undo brings it back, in the list and the gateway.
    const conversationId = randomUUID()
    const first = prompt(run, STRESS.reply, step, " to archive")
    await run.client.conversation.create({ conversationId, agent: run.stack.agent })
    await run.client.conversation.submit(
      run.client.conversation.prepare(conversationId, first),
    )
    run.checked.push(conversationId)
    await settled(run, conversationId, new Set(), first, "completed", failures)
    const title = await titleOf(run, conversationId)
    await page.locator(css.panelMessages).click()
    const row = rowFor(title)
    if (
      !(await row.waitFor({ timeout: 15_000 }).then(
        () => true,
        () => false,
      ))
    ) {
      failures.push(`the panel's Messages does not list ${JSON.stringify(title)}`)
      return
    }
    // A Messages row takes no swipe: a two-finger sideways swipe either
    // way over it moves no row, uncovers nothing and opens no menu.
    const rowAt = async () => {
      const box = await row.boundingBox()
      return box && `${Math.round(box.x)},${Math.round(box.width)}`
    }
    const rowStart = await rowAt()
    for (const [label, deltaX] of [
      ["a swipe left over a Messages row", 40],
      ["a swipe right over a Messages row", -40],
    ]) {
      await row.hover()
      await row.evaluate((element, deltaX) => {
        for (let i = 0; i < 6; i += 1)
          element.dispatchEvent(
            new WheelEvent("wheel", { deltaX, bubbles: true, cancelable: true }),
          )
      }, deltaX)
      await page.waitForTimeout(400)
      const at = await rowAt()
      if (at !== rowStart)
        failures.push(`${label} moved it to [${at}], from [${rowStart}]`)
      const uncovered = await page.locator('[data-slot*="swipe"], [role="menu"]').count()
      if (uncovered) failures.push(`${label} drew ${uncovered} action tray or menu`)
    }
    // From the keyboard, as a person without a pointer would: Shift+F10
    // opens the row's menu, which holds Archive.
    await row.focus()
    await page.keyboard.press("Shift+F10")
    const archiveItem = page
      .getByRole("menu", { name: `Actions for ${title}` })
      .getByRole("menuitem", { name: "Archive" })
    if (
      !(await archiveItem.waitFor({ timeout: 5_000 }).then(
        () => true,
        () => false,
      ))
    ) {
      failures.push(
        `Shift+F10 on ${JSON.stringify(title)} does not open a menu with Archive`,
      )
      return
    }
    await archiveItem.click()
    const undoCard = page.locator(css.undoCard)
    if (
      !(await undoCard.waitFor({ timeout: 15_000 }).then(
        () => true,
        () => false,
      ))
    ) {
      failures.push("archiving from the panel left no undo card")
      return
    }
    if (!(await undoCard.innerText()).includes(title))
      failures.push(`the undo card does not name ${JSON.stringify(title)}`)
    if ((await undoCard.locator(css.randomAvatar).count()) !== 1)
      failures.push("the undo card does not lead with the conversation's avatar")
    const archived = async (want) =>
      waitFor(async () => {
        const { conversations } = await run.client.conversation.list({ archived: true })
        return (
          conversations.some((each) => each.conversationId === conversationId) === want
        )
      }, 15_000)
    if (!(await archived(true)))
      failures.push("the gateway did not archive the conversation")
    await undoCard.getByRole("button", { name: /^Undo/ }).click()
    if (!(await archived(false))) failures.push("Undo did not unarchive the conversation")
    if (
      !(await row.waitFor({ timeout: 15_000 }).then(
        () => true,
        () => false,
      ))
    )
      failures.push("Undo did not put the row back in the panel's Messages")
    if (!(await waitFor(async () => (await undoCard.count()) === 0, 5_000)))
      failures.push("the undo card stayed after Undo")
  } finally {
    await page.close()
  }
}

/** The menu-bar panel as the host opens it, over the run's gateway. */
async function panelWindow(run) {
  const page = await run.page.context().newPage()
  await page.setViewportSize({ width: 420, height: 760 })
  await page.addInitScript(gatewayHost, {
    endpoint: run.stack.endpoint,
    credential: run.stack.credential,
    panel: true,
  })
  await page.goto(`${new URL(run.page.url()).origin}/index.html`)
  return page
}

/** How long the model's name waits under a resting pointer (styles.css). */
const MODEL_NAME_WAIT_MS = 2_000

/** What an Agent downloads row may say beside the agent's name. */
const DOWNLOAD_WORDS = new Set(["Installed", "Downloading", "Download", "Retry"])

/**
 * The panel composer's two quiet controls. The model's name shows only after
 * the pointer rests on its mark for two seconds, and goes when it leaves. The
 * + tray grows out of + (its transform origin is the button's centre), its
 * Agent downloads page is rows of a name and one word with nothing printed
 * around them, and on close it shrinks back, unnamed, and is gone.
 */
async function panelComposerControls(page, failures) {
  const mark = page.locator(css.panelModelMark).first()
  const name = page.locator(css.panelModelName).first()
  if ((await mark.count()) === 0 || (await name.count()) === 0) {
    failures.push("the panel composer draws no model mark with its name")
  } else {
    const opacity = () => name.evaluate((node) => Number(getComputedStyle(node).opacity))
    await page.mouse.move(1, 1)
    await mark.hover()
    const hovered = Date.now()
    await sleep(MODEL_NAME_WAIT_MS / 3)
    if ((await opacity()) > 0.01)
      failures.push(
        `the model's name shows ${Date.now() - hovered} ms into a hover, before its ${MODEL_NAME_WAIT_MS} ms wait`,
      )
    if (
      !(await waitFor(async () => (await opacity()) >= 0.99, MODEL_NAME_WAIT_MS + 3_000))
    )
      failures.push("the model's name never showed under a resting pointer")
    // It goes at once: no wait on the way out, only the short fade.
    await page.mouse.move(1, 1)
    if (!(await waitFor(async () => (await opacity()) < 1, 300)))
      failures.push("the model's name waited after the pointer left its mark")
    if (!(await waitFor(async () => (await opacity()) <= 0.01, 1_000)))
      failures.push("the model's name stayed after the pointer left its mark")
  }

  const plus = page.locator(css.panelPlus).first()
  await plus.click()
  const tray = page.locator(css.panelTray)
  if (
    !(await tray.waitFor({ timeout: 5_000 }).then(
      () => true,
      () => false,
    ))
  ) {
    failures.push("+ opened no tray")
    // Whatever opened instead must not cover the panel for the steps after.
    await page.keyboard.press("Escape")
    return
  }
  // Once its entrance has played, where it grew from: the origin as the
  // browser resolved it, in the page, against +'s centre.
  await sleep(400)
  const grown = await page.evaluate(
    ([traySelector, plusSelector]) => {
      const tray = document.querySelector(traySelector)
      const plus = document.querySelector(plusSelector)
      if (!tray || !plus) return null
      const style = getComputedStyle(tray)
      const [x, y] = style.transformOrigin.split(" ").map(parseFloat)
      const box = tray.getBoundingClientRect()
      const button = plus.getBoundingClientRect()
      return {
        animation: style.animationName,
        dx: Math.round(box.left + x - (button.left + button.width / 2)),
        dy: Math.round(box.top + y - (button.top + button.height / 2)),
      }
    },
    [css.panelTray, css.panelPlus],
  )
  if (!grown) failures.push("the tray or + went while the tray was open")
  else {
    if (!grown.animation.includes("nessa-composer-tray-rise"))
      failures.push(`the tray opens without growing: animation ${grown.animation}`)
    if (Math.abs(grown.dx) > 2 || Math.abs(grown.dy) > 2)
      failures.push(
        `the tray grows from ${grown.dx},${grown.dy} px off +'s centre, not from +`,
      )
  }

  const downloads = tray.getByRole("button", { name: /^Agent downloads/ })
  if ((await downloads.count()) === 0) {
    failures.push("the tray offers no Agent downloads")
  } else {
    await downloads.click()
    // Settled: rows, or the one line that says they could not be read.
    const section = tray.getByRole("region", { name: "Agent downloads" })
    const settledPage = await waitFor(async () => {
      const text = await section.innerText().catch(() => "")
      return text !== "" && !text.includes("Checking")
    }, 15_000)
    if (!settledPage) failures.push("Agent downloads still says Checking after 15 s")
    const shown = await tray.innerText()
    for (const extra of [
      "Download only",
      "account is still required",
      "verifying",
      "Archive size",
      "Check downloads",
    ])
      if (shown.includes(extra))
        failures.push(`Agent downloads still prints ${JSON.stringify(extra)}`)
    const rows = await tray.locator(css.agentDownloadRow).evaluateAll((all) =>
      all.map((row) => ({
        name: row.firstElementChild?.textContent ?? "",
        word: (row.lastElementChild?.textContent ?? "").trim(),
      })),
    )
    if (rows.length === 0 && !shown.includes("Check again"))
      failures.push(`Agent downloads lists no agent: ${JSON.stringify(shown)}`)
    for (const row of rows)
      if (!DOWNLOAD_WORDS.has(row.word))
        failures.push(
          `Agent downloads says ${JSON.stringify(row.word)} beside ${row.name}, not one word`,
        )
    // Escape steps back to the first page, then closes.
    await page.keyboard.press("Escape")
  }
  await page.evaluate(() => {
    window.__trayLeft = false
    const observer = new MutationObserver(() => {
      if (document.querySelector(".nessa-composer-tray[data-leaving]")) {
        window.__trayLeft = true
        observer.disconnect()
      }
    })
    observer.observe(document.body, { subtree: true, childList: true, attributes: true })
  })
  await page.keyboard.press("Escape")
  const gone = await waitFor(
    () => page.evaluate(() => !document.querySelector(".nessa-composer-tray")),
    2_000,
  )
  if (!gone) failures.push("the tray is still drawn a second after it closed")
  if (!(await page.evaluate(() => window.__trayLeft)))
    failures.push("the tray vanished on close instead of shrinking back into +")
  if (
    !(await plus.evaluate(
      (node) =>
        document.activeElement === node && node.getAttribute("aria-expanded") === "false",
    ))
  )
    failures.push("closing the tray with Escape did not hand focus back to +")
}

/**
 * The chat's Details sheet, opened from its tab's menu: what the chat runs on
 * and where, and no Approvals group (the composer owns the approval mode).
 */
async function panelDetailsSheet(page, failures) {
  // The selected tab's dot: its menu holds View details.
  const target = page.locator(css.panelActiveTab).first()
  await target.click({ button: "right" })
  const item = page.getByRole("menuitem", { name: "View details" })
  if (
    !(await item.waitFor({ timeout: 5_000 }).then(
      () => true,
      () => false,
    ))
  ) {
    failures.push("the chat's tab menu offers no View details")
    await page.keyboard.press("Escape")
    return
  }
  await item.click()
  const sheet = page.getByRole("dialog", { name: "Conversation details" })
  if (
    !(await sheet.waitFor({ timeout: 5_000 }).then(
      () => true,
      () => false,
    ))
  ) {
    failures.push("View details opened no Details sheet")
    return
  }
  const groups = await sheet.locator("section > h3").allInnerTexts()
  if (!groups.includes("Model"))
    failures.push(`the Details sheet has no Model group: ${JSON.stringify(groups)}`)
  if (groups.includes("Approvals"))
    failures.push("the Details sheet still has an Approvals group")
  const text = await sheet.innerText()
  for (const gone of ["Tool calls", "Deny a request", "Answer later", "Native hooks"])
    if (text.includes(gone))
      failures.push(`the Details sheet still says ${JSON.stringify(gone)}`)
  await sheet.getByRole("button", { name: "Done" }).click()
  if (
    !(await sheet.waitFor({ state: "detached", timeout: 5_000 }).then(
      () => true,
      () => false,
    ))
  )
    failures.push("Done left the Details sheet open")
}

/** Waits until the panel's strip leads with `title`, the selected tab's name. */
async function panelNamed(page, title, failures) {
  const named = await waitFor(
    async () =>
      (
        await page
          .locator(css.panelCurrent)
          .innerText()
          .catch(() => "")
      ).includes(title),
    15_000,
  )
  if (!named)
    failures.push(`the panel's strip does not lead with ${JSON.stringify(title)}`)
}
