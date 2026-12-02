import { css, keys, names, selectorFor } from "../lib/selectors.mjs"
import { gatewayHost } from "../lib/fake-host.mjs"
import { join } from "node:path"
import { waitFor } from "../lib/gateway-stack.mjs"
import { closeSettings } from "../lib/stress-shared.mjs"
import replyStep from "./reply.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "onboardings",
  default: 1,
  what: "times setup is replayed from Settings and walked forward, back with its Back button, and left with its Close button",
  shuffled: 320,
}

/**
 * onboarding: setup is replayed from Settings › Advanced › Setup: the host
 * is asked once; in the setup window that ask opens, over a
 * locked vault, no passphrase is asked for, nothing
 * dims the desktop, and a glow fills the screen and forms the
 * window (glow, fill, form, open, in that order) before any of
 * the window's words can be seen; welcome's words are all
 * there as it opens, its name plain text in the app's ink rather
 * than typed in or painted; the pane and the light beside it
 * are graphite (dark, no hue) on welcome, and the pane on the
 * picker,
 * with Get started already showing; welcome has no Back button
 * and Close sits in the top-right corner; past it the picker
 * has Back in the top-left corner, which returns to welcome;
 * it lists Claude, Codex and a Local AI that is coming, never
 * OpenCode, with each one's figure on the picture beside it;
 * pointing at a row leaves the picture alone and clicking it
 * turns the picture to that agent; Close then leaves setup,
 * handing over as left, not finished; a second setup window,
 * where Codex is not installed but can be downloaded, shows
 * Codex as a download card with no row to pick, and no list
 * of installed agents or Check downloads; its Download, pressed
 * from the keyboard, fetches with the focus kept on the card,
 * installs it, and the card becomes Codex's row, which takes
 * the focus; on the shortcut step the host's summon, shown then
 * hidden, teaches the step without sending a ring through the
 * light behind the window; setup is then finished
 * on a ready agent: the window flies into the menu bar, asking
 * the host where its icon is, and hands over finished on that
 * agent; the message sent in the window after it is answered
 */
export default async function onboardingStep(run, step, failures) {
  await run.exclusive(async () => {
    const asked = await replayOnboarding(run.page, run.evidence)
    if (asked !== 1) {
      failures.push(`Replay asked the host ${asked} times, not once`)
      return
    }
    // The host opens the setup window for that ask; this page is that
    // window, over the same gateway, as the real host builds it. Both
    // agents are ready, so a click on either is a choice. The vault is
    // locked first, as after a restart: onboarding still asks for no
    // passphrase (`setupWindow` refuses a vault dialog).
    // Through the native vault session that owns it, as the app would. A
    // gateway restarted by an earlier step ends that session; a status
    // read reconnects it, as the app does, before the lock.
    await run.stack.vault.command({ operation: "status" })
    const lock = await run.stack.vault.command({ operation: "lock" })
    if (!lock.ok) throw new Error(`the vault would not lock: ${JSON.stringify(lock)}`)
    let page
    try {
      page = await setupWindow(run, (page) =>
        agentsProbe(page, () => ({ claude: "ready", codex: "ready" })),
      )
    } finally {
      // An unlock that fails is its own failure, never in place of what
      // the window did.
      await run.stack.vault
        .unlock()
        .catch((error) =>
          failures.push(`the vault did not unlock again: ${error.message}`),
        )
    }
    try {
      const heading = (name) => page.getByRole("heading", { name, exact: true })
      const button = (name) => page.getByRole("button", { name, exact: true })
      await heading(names.setup.welcome).waitFor({ timeout: 15_000 })
      await openedAsAGlow(page, failures)
      await welcomedAtOnce(page, failures)
      await setupIsGraphite(page, failures, "welcome", true)
      if (run.evidence)
        await page.screenshot({ path: join(run.evidence, "onboarding-welcome.png") })
      // Welcome has nothing before it: no Back, and Close in its corner.
      await button(names.setup.close).waitFor()
      let corners = await setupCorners(page)
      if (corners.back) failures.push("welcome shows a Back button")
      if (!inCorner(corners.close, "right"))
        failures.push(
          `Close is not round in the top-right corner: ${JSON.stringify(corners.close)}`,
        )
      // Forward and back twice: each time the picker has Back in the
      // top-left corner, and it returns to welcome.
      for (let round = 0; round < 2; round += 1) {
        await button(names.setup.getStarted).click()
        await heading(names.setup.chooseAgent).waitFor({ timeout: 10_000 })
        await button(names.setup.back).waitFor()
        corners = await setupCorners(page)
        if (!inCorner(corners.back, "left"))
          failures.push(
            `Back is not round in the top-left corner: ${JSON.stringify(corners.back)}`,
          )
        if (!inCorner(corners.close, "right"))
          failures.push(
            `on the picker Close left its corner: ${JSON.stringify(corners.close)}`,
          )
        await button(names.setup.back).click()
        await heading(names.setup.welcome).waitFor({ timeout: 10_000 })
        if (await button(names.setup.back).count())
          failures.push("back on welcome, the Back button is still shown")
      }
      // The picker lists the agents setup offers, each with its figure.
      await button(names.setup.getStarted).click()
      await heading(names.setup.chooseAgent).waitFor({ timeout: 10_000 })
      await pickerOffers(page, failures)
      await setupIsGraphite(page, failures, "picker", false)
      if (run.evidence)
        await page.screenshot({ path: join(run.evidence, "onboarding-picker.png") })
      // Close leaves setup from the picker: one handoff, as left.
      await button(names.setup.close).click()
      const handed = await waitFor(
        async () =>
          (await page.evaluate(() => window.__fakeHostSetupFinishes.length)) > 0,
        10_000,
      )
      const finishes = await page.evaluate(() => window.__fakeHostSetupFinishes)
      if (!handed) failures.push("Close did not hand setup back to the host")
      else if (finishes.length !== 1 || finishes[0].completed !== false)
        failures.push(`Close handed over ${JSON.stringify(finishes)}, not one left setup`)
      if (await page.locator(".nessa-setup-window").count())
        failures.push("setup is still on screen after Close")
    } finally {
      await page.close()
    }
    await finishedIntoTheMenuBar(run, failures)
  })
  // The window is still the window it was: a message sent there is answered.
  if (failures.length === 0) await replyStep(run, step, failures)
}

/**
 * Asks for setup again where a person does: Settings › Advanced › Setup, its
 * Replay button. Resolves how many times the host was asked. Leaves Settings.
 */
async function replayOnboarding(page, evidence) {
  if (!(await page.$(css.settings))) await page.keyboard.press(keys.settings)
  await page.locator(css.settingsCategory, { hasText: names.advanced }).click()
  await page.locator(css.settingsTab, { hasText: names.setupTab }).click()
  if (evidence)
    await page
      .screenshot({ path: join(evidence, "onboarding-settings.png") })
      .catch(() => {})
  const before = await page.evaluate(() => window.__fakeHostReplays)
  await page
    .locator(selectorFor.settingRow("replay-onboarding"))
    .getByRole("button", { name: names.replayOnboarding, exact: true })
    .click()
  await waitFor(
    async () => (await page.evaluate(() => window.__fakeHostReplays)) > before,
    5_000,
  )
  const asked = (await page.evaluate(() => window.__fakeHostReplays)) - before
  await closeSettings(page)
  return asked
}

/**
 * A setup window as the host opens it, over the run's gateway, recording
 * each beat of its opening as it comes: the beat, and whether the window's
 * heading could be seen by then.
 */
async function setupWindow(run, prepare) {
  const page = await run.page.context().newPage()
  // Before the page loads, so nothing it asks on its first frames gets past.
  await run.stack.vault.install(page)
  await prepare?.(page)
  await page.addInitScript(gatewayHost, {
    endpoint: run.stack.endpoint,
    credential: run.stack.credential,
    setup: true,
  })
  await page.addInitScript(() => {
    window.__setupBeats = []
    window.__setupLeft = false
    new MutationObserver(() => {
      const shell = document.querySelector(".nessa-setup-window")
      if (shell?.hasAttribute("data-leaving")) window.__setupLeft = true
      const beat = shell?.dataset.beat
      if (!beat || window.__setupBeats.at(-1)?.beat === beat) return
      // Seen as a person sees it: a pane held hidden or clear until the
      // window opens is in the page from the first frame.
      const heading = document.getElementById("nessa-setup-heading")
      const headingSeen = Boolean(
        heading?.checkVisibility({ checkVisibilityCSS: true, checkOpacity: true }),
      )
      // Where the window is drawn as the beat starts, transform included.
      const { left, top, right, bottom } = shell.getBoundingClientRect()
      const drawn = { left, top, right, bottom, width: innerWidth, height: innerHeight }
      window.__setupBeats.push({ beat, headingSeen, drawn })
    }).observe(document, { subtree: true, childList: true, attributes: true })
    // The flight is the window's one Web Animation: the box it took off
    // from and the keyframes and timing it was given, taken as it starts.
    window.__setupFlights = []
    const animate = Element.prototype.animate
    Element.prototype.animate = function (...args) {
      const animation = animate.apply(this, args)
      if (this.classList.contains("nessa-setup-window")) {
        const { left, top, width, height } = this.getBoundingClientRect()
        window.__setupFlights.push({
          from: { left, top, width, height },
          frames: animation.effect.getKeyframes(),
          duration: animation.effect.getComputedTiming().duration,
        })
      }
      return animation
    }
  })
  await page.goto(`${new URL(run.page.url()).origin}/index.html?surface=setup`)
  await page.locator(".nessa-setup-window").waitFor()
  // Onboarding does not ask for the vault on its own (#1340), locked or not:
  // nothing in it needs protected data, so no unlock dialog is drawn.
  await page.waitForTimeout(1500)
  if ((await page.locator("[data-vault-dialog]").count()) !== 0) {
    await page.close()
    throw new Error("the setup window opened a vault dialog on its own")
  }
  return page
}

/**
 * The welcome's words are all there as the window opens: the name is plain
 * text, not letters typed in one at a time, and the line under it and its
 * way on do not wait for it.
 */
async function welcomedAtOnce(page, failures) {
  const read = () =>
    page.evaluate(() => {
      const heading = document.getElementById("nessa-setup-heading")
      const seen = (element) =>
        Boolean(
          element?.checkVisibility({ checkVisibilityCSS: true, checkOpacity: true }),
        )
      const begin = [...document.querySelectorAll(".nessa-setup-pane button")].find(
        (button) => button.textContent.trim() === "Get started",
      )
      return {
        text: heading?.textContent,
        letters: heading?.querySelectorAll("[data-slot=type-in-letter]").length ?? 0,
        painted: heading?.querySelectorAll("[data-slot=gradient-text]").length ?? 0,
        waiting: document.querySelectorAll(
          ".nessa-setup-pane [data-typed], .nessa-setup-after",
        ).length,
        begin: seen(begin),
      }
    })
  // The pane takes a moment to slide in; typing the name took seconds.
  await waitFor(async () => (await read()).begin, 1_000)
  const welcome = await read()
  if (welcome.text !== names.setup.welcome)
    failures.push(`the welcome reads ${JSON.stringify(welcome.text)} as it opens`)
  if (welcome.letters || welcome.waiting)
    failures.push(`the welcome is typed in: ${JSON.stringify(welcome)}`)
  if (!welcome.begin) failures.push("Get started is not there as the welcome opens")
  if (welcome.painted)
    failures.push("the welcome paints the name in colour; setup is graphite like the app")
}

/**
 * Setup wears the app's graphite: on the welcome, its glass pane and the light
 * beside it are dark greys with no hue, as the window it hands over to is.
 * Read from the screen, since the light is drawn on a canvas. On the picker
 * the picture is the chosen agent's own (`artToo` false), and only the pane
 * is held to it.
 */
async function setupIsGraphite(page, failures, where, artToo) {
  const boxes = await page.evaluate(() =>
    [".nessa-setup-pane", ".nessa-setup-art"].map((selector) => {
      const r = document.querySelector(selector)?.getBoundingClientRect()
      // A strip down the box's middle, clear of its words and rows.
      return r && { x: r.left + 12, y: r.top + 12, w: 8, h: r.height - 24 }
    }),
  )
  const shot = (await page.screenshot()).toString("base64")
  const samples = await page.evaluate(
    async ([png, boxes, scale]) => {
      const image = new Image()
      image.src = `data:image/png;base64,${png}`
      await image.decode()
      const canvas = document.createElement("canvas")
      canvas.width = image.width
      canvas.height = image.height
      const ctx = canvas.getContext("2d")
      ctx.drawImage(image, 0, 0)
      return boxes.map((box) => {
        if (!box) return null
        let hue = 0
        let light = 0
        for (let step = 0; step <= 10; step += 1) {
          const [r, g, b] = ctx.getImageData(
            Math.round((box.x + box.w / 2) * scale),
            Math.round((box.y + (box.h * step) / 10) * scale),
            1,
            1,
          ).data
          hue = Math.max(hue, Math.max(r, g, b) - Math.min(r, g, b))
          light = Math.max(light, (r + g + b) / 3)
        }
        return { hue, light }
      })
    },
    [shot, boxes, await page.evaluate(() => window.devicePixelRatio)],
  )
  const [pane, art] = samples
  if (!pane || pane.hue > 14 || pane.light > 90)
    failures.push(`${where}: the pane is not dark graphite: ${JSON.stringify(pane)}`)
  if (artToo && (!art || art.hue > 14 || art.light > 170))
    failures.push(
      `${where}: the light beside the pane has colour: ${JSON.stringify(art)}`,
    )
}

/**
 * A summon the host reports lights the keys and lets setup be finished, and
 * sends nothing through the light behind the window: the field stays as it
 * was, settled, the whole time.
 */
async function summonedWithoutARing(page, failures, evidence) {
  const field = page.locator(".nessa-setup-field")
  await page.getByRole("button", { name: names.setup.finish[1], exact: true }).waitFor({
    timeout: 10_000,
  })
  const listening = () =>
    page.evaluate(() => window.__fakeHostListening("nessa://summoned"))
  if (!(await waitFor(async () => (await listening()) > 0, 5_000))) {
    failures.push("the summon step never listened for the host's summon")
    return
  }
  if (
    !(await waitFor(
      async () => (await field.getAttribute("data-settled")) !== null,
      5_000,
    ))
  )
    failures.push("the light behind setup never settled on the summon step")
  await field.evaluate((element) => {
    window.__setupFieldStirred = 0
    new MutationObserver(() => {
      if (!element.hasAttribute("data-settled")) window.__setupFieldStirred++
    }).observe(element, { attributes: true, attributeFilter: ["data-settled"] })
  })
  // The panel shows, then hides again: the lesson is learnt on the second.
  await page.evaluate(() => window.__fakeHostEmit("nessa://summoned", true))
  // Where a ring would be, just after the press.
  await page.waitForTimeout(300)
  if (evidence) await page.screenshot({ path: join(evidence, "onboarding-summoned.png") })
  await page.evaluate(() => window.__fakeHostEmit("nessa://summoned", false))
  const taught = await waitFor(
    async () =>
      (await page
        .getByRole("button", { name: names.setup.finish[0], exact: true })
        .count()) > 0,
    5_000,
  )
  if (!taught) failures.push("a summon the host reported did not teach the step")
  // Longer than a ring took to cross the window.
  await page.waitForTimeout(1_500)
  const stirred = await page.evaluate(() => window.__setupFieldStirred)
  if (stirred) failures.push(`a summon stirred the light behind setup ${stirred} times`)
}

/**
 * The opening was a glow on the desktop that became the window: nothing
 * dimmed what is behind setup, the beats came in order, and none of the
 * window's words showed before the window had formed.
 */
async function openedAsAGlow(page, failures) {
  const beats = await page.evaluate(() => window.__setupBeats)
  const order = beats.map((entry) => entry.beat).join(",")
  if (order !== "glow,fill,form,open")
    failures.push(`setup opened as ${order}, not glow,fill,form,open`)
  const early = beats.filter((entry) => entry.beat !== "open" && entry.headingSeen)
  if (early.length)
    failures.push(`the window's heading showed during the ${early[0].beat} beat`)
  // Glow and fill draw the window past every edge of the screen.
  for (const { beat, drawn } of beats.filter(
    (entry) => entry.beat !== "open" && entry.beat !== "form",
  ))
    if (
      drawn.left > 0 ||
      drawn.top > 0 ||
      drawn.right < drawn.width ||
      drawn.bottom < drawn.height
    )
      failures.push(
        `during ${beat} the light does not fill the screen: ${JSON.stringify(drawn)}`,
      )
  // Once open, the window has formed: its own size, in the middle.
  const formed = () =>
    page.locator(".nessa-setup-window").evaluate((shell) => {
      const box = shell.getBoundingClientRect()
      return {
        scale: box.width / shell.offsetWidth,
        dx: box.left + box.width / 2 - innerWidth / 2,
        dy: box.top + box.height / 2 - innerHeight / 2,
      }
    })
  const whole = (shape) =>
    Math.abs(shape.scale - 1) < 0.005 && Math.abs(shape.dx) < 1 && Math.abs(shape.dy) < 1
  if (!(await waitFor(async () => whole(await formed()), 10_000)))
    failures.push(
      `the open window did not form in the middle: ${JSON.stringify(await formed())}`,
    )
  const backdrop = await page.evaluate(() => ({
    dim: document.querySelectorAll(".nessa-setup-dim").length,
    sheet: getComputedStyle(document.querySelector(".nessa-setup-sheet")).backgroundColor,
  }))
  if (backdrop.dim || backdrop.sheet !== "rgba(0, 0, 0, 0)")
    failures.push(`setup dims the desktop: ${JSON.stringify(backdrop)}`)
}

/**
 * The picker lists Claude, Codex and a Local AI that cannot be chosen yet,
 * and never OpenCode. The picture wears one agent's background with that
 * agent's figure on it, the chosen agent's (Claude Code's mascot for Claude),
 * and pointing at a row turns it over to that agent.
 */
async function pickerOffers(page, failures) {
  const rows = await page
    .getByRole("group", { name: "Agent" })
    .locator(AGENT_ROWS)
    .evaluateAll((buttons) =>
      buttons.map((button) => ({
        name: button.getAttribute("aria-label") ?? button.textContent,
        disabled: button.getAttribute("aria-disabled") === "true",
      })),
    )
  const named = rows.map((row) => row.name)
  for (const agent of names.setup.agents)
    if (!named.some((name) => name === agent || name.startsWith(`${agent},`)))
      failures.push(`the picker does not list ${agent}: ${JSON.stringify(named)}`)
  const local = rows.find((row) => row.name === names.setup.localAi)
  if (!local?.disabled)
    failures.push(`Local AI is not listed as coming: ${JSON.stringify(rows)}`)
  if (named.some((name) => /opencode/i.test(name)))
    failures.push(`the picker still offers OpenCode: ${JSON.stringify(named)}`)
  // What the picture shows: the opaque background, then every figure on it.
  const cards = () =>
    page
      .locator(".nessa-setup-art")
      .evaluate((art) =>
        [
          art.querySelector("[data-slot='agent-backdrop'][data-shown]")?.dataset.agent,
          ...[...art.querySelectorAll("[data-slot='agent-figure']")].map(
            (figure) => figure.dataset.agent,
          ),
        ].join(","),
      )
  const resting = await cards()
  if (resting !== "clawd,clawd")
    failures.push(`the picture shows ${JSON.stringify(resting)}`)
  // Pointing along the rows leaves the picture as it is: only a click
  // changes it. Watched for a while, since a change would be a crossfade.
  const codex = page.getByRole("button", { name: "Codex", exact: true })
  await codex.hover()
  const moved = await waitFor(
    () => cards().then((shown) => shown !== "clawd,clawd"),
    1_000,
  )
  if (moved)
    failures.push(
      `pointing at Codex turned the picture to ${JSON.stringify(await cards())}`,
    )
  await codex.click()
  const chosen = await waitFor(
    () => cards().then((shown) => shown === "codex,codex"),
    5_000,
  )
  if (!chosen)
    failures.push(
      `clicking Codex did not turn the picture to it: ${JSON.stringify(await cards())}`,
    )
  await page.getByRole("button", { name: "Claude", exact: true }).hover()
  if (await waitFor(() => cards().then((shown) => shown !== "codex,codex"), 1_000))
    failures.push(
      `pointing at Claude after choosing Codex turned the picture to ${JSON.stringify(await cards())}`,
    )
  await page.mouse.move(1, 1)
}

/**
 * The gateway's machine probe, answered here: this stack's page is not an
 * origin it answers. `readiness` is read on every ask, so a step can change
 * what the machine has between asks.
 */
function agentsProbe(page, readiness) {
  return page.route("**/onboarding/agents", (route) =>
    route.fulfill({
      // The gateway's own origin, not the page's: the ask is cross-origin.
      headers: { "access-control-allow-origin": "*" },
      json: {
        agents: Object.entries(readiness()).map(([id, state]) => ({
          id,
          readiness: state,
        })),
      },
    }),
  )
}

/** The size the fake installer gives Codex's download. */
const CODEX_ARCHIVE_BYTES = 45_000_000

/**
 * A gateway whose installer offers Codex and installs it on request, without
 * fetching anything: the page's socket goes to the real gateway, and only
 * the installer's two asks are answered here. `installed` says when the
 * install has been asked for, so the machine probe can follow it.
 */
async function codexInstaller(page) {
  const state = { installed: false, installs: 0 }
  await page.routeWebSocket(
    () => true,
    (socket) => {
      const server = socket.connectToServer()
      const answer = (id, payload) => {
        try {
          socket.send(JSON.stringify({ type: "res", id, ok: true, payload }))
        } catch {
          // The window closed first: nothing is waiting for the answer.
        }
      }
      socket.onMessage((message) => {
        let frame
        try {
          frame = typeof message === "string" ? JSON.parse(message) : undefined
        } catch {
          // Not a request this fake answers: it goes to the gateway as sent.
        }
        if (frame?.type !== "req") frame = undefined
        if (frame?.method === "agents.installOptions")
          return answer(frame.id, {
            agents: [
              {
                agent: "codex",
                version: "0.0.0-stress",
                archiveBytes: CODEX_ARCHIVE_BYTES,
                installed: state.installed,
              },
            ],
          })
        if (frame?.method === "agents.install" && frame.params?.agent === "codex") {
          state.installs += 1
          // Long enough that the card is seen fetching.
          return void setTimeout(() => {
            state.installed = true
            answer(frame.id, {
              agent: "codex",
              version: "0.0.0-stress",
              downloaded: true,
              cleanupPending: false,
            })
          }, 600)
        }
        server.send(message)
      })
      server.onMessage((message) => socket.send(message))
    },
  )
  return state
}

/**
 * An agent that is not installed but can be downloaded is a card with one
 * Download button where its row would be, and nothing else on the picker
 * talks about downloads. Its Download installs it, and the card becomes the
 * agent's row.
 */
async function downloadCard(page, installer, evidence, failures) {
  const group = page.getByRole("group", { name: "Agent" })
  const card = group.getByRole("group", { name: names.setup.codexCard })
  const download = card.getByRole("button", {
    name: names.setup.codexDownload,
    exact: true,
  })
  const shown = await waitFor(async () => (await download.count()) === 1, 15_000)
  if (evidence)
    await page.screenshot({ path: join(evidence, "onboarding-download-card.png") })
  if (!shown) {
    failures.push("Codex, not installed but offered, is not shown as a download card")
    return
  }
  if (await group.locator("button[aria-pressed]", { hasText: "Codex" }).count())
    failures.push("Codex has both a download card and a row to pick")
  for (const text of [/Check downloads/, /Download only the agents/, /^Installed$/])
    if (await page.getByText(text).count()) failures.push(`the picker still says ${text}`)
  // Pressed from the keyboard, so where the focus goes is part of the check.
  await download.focus()
  await page.keyboard.press("Enter")
  // The installer holds its answer, so the card is seen fetching, with the
  // focus still on its button.
  const fetching = await waitFor(
    () =>
      card.evaluate(
        (each) =>
          each.dataset.downloadState === "fetching" &&
          each.contains(document.activeElement),
      ),
    2_000,
  )
  if (!fetching) failures.push("Codex's card did not fetch with the focus kept on it")
  const row = group.locator("button[aria-pressed]:not([aria-disabled='true'])", {
    hasText: "Codex",
  })
  if (!(await waitFor(async () => (await row.count()) === 1, 15_000)))
    failures.push("the installed Codex did not become a row to pick")
  else {
    if (await card.count()) failures.push("Codex's download card stayed after install")
    // The focus the download held is handed to the row it became.
    if (
      !(await waitFor(
        () => row.evaluate((each) => each === document.activeElement),
        2_000,
      ))
    )
      failures.push("the focus was not handed to Codex's row after install")
  }
  if (installer.installs !== 1)
    failures.push(`Download asked the installer ${installer.installs} times, not once`)
}

/** The picker's agent rows, and not the buttons of a key form beside one. */
const AGENT_ROWS = `button[aria-pressed], button[aria-label='${names.setup.localAi}']`

/**
 * Setup finished on a ready agent leaves by flying into the menu bar: the
 * window lets go of its pane, the host is asked where its icon is, and the
 * handoff that follows is a finish on that agent, made once the window has
 * landed and gone.
 *
 * Which agents are ready is the gateway's machine probe, which this stack's
 * page is not an origin it answers; the probe is answered here instead with
 * Claude ready, so the step is about the finish rather than about the machine.
 * Codex starts not installed, with a download on offer, so the same window
 * shows its download card on the way.
 */
async function finishedIntoTheMenuBar(run, failures) {
  let installer
  const page = await setupWindow(run, async (page) => {
    installer = await codexInstaller(page)
    await agentsProbe(page, () => ({
      claude: "ready",
      codex: installer.installed ? "ready" : "not-installed",
    }))
  })
  try {
    const button = (name) => page.getByRole("button", { name, exact: true })
    await page
      .getByRole("heading", { name: names.setup.welcome, exact: true })
      .waitFor({ timeout: 15_000 })
    await button(names.setup.getStarted).click()
    await downloadCard(page, installer, run.evidence, failures)
    const ready = page
      .getByRole("group", { name: "Agent" })
      .locator("button[aria-pressed]:not([aria-disabled='true'])")
    if (!(await waitFor(async () => (await ready.count()) > 0, 15_000))) {
      const rows = await page
        .getByRole("group", { name: "Agent" })
        .locator(AGENT_ROWS)
        .evaluateAll((all) => all.map((row) => row.getAttribute("aria-label")))
      failures.push(`no agent became ready to choose in setup: ${JSON.stringify(rows)}`)
      return
    }
    const chosen = (await ready.first().getAttribute("aria-label"))?.toLowerCase()
    await ready.first().click()
    await button(names.setup.continue).click()
    await summonedWithoutARing(page, failures, run.evidence)
    const finish = page.getByRole("button", {
      name: new RegExp(`^(${names.setup.finish.join("|")})$`),
    })
    await finish.waitFor({ timeout: 10_000 })
    await finish.click()
    const handed = await waitFor(
      async () => (await page.evaluate(() => window.__fakeHostSetupFinishes.length)) > 0,
      10_000,
    )
    const { finishes, trayAsks, left, flights, tray } = await page.evaluate(() => ({
      finishes: window.__fakeHostSetupFinishes,
      trayAsks: window.__fakeHostTrayAsks,
      left: window.__setupLeft,
      flights: window.__setupFlights,
      // Where the fake host says its icon is.
      tray: { x: innerWidth - 80, y: 12 },
    }))
    if (!left) failures.push("finishing setup did not fly the window")
    // Where the flight lands, measured from what it was given rather than
    // from its frames: a loaded headless page draws few frames, and the
    // flight's deadline can land setup before the last one. A box where the
    // window took off, wearing the last keyframe, is drawn where the window
    // ends up; its centre is on the icon, and it is a light the icon's size.
    // How long it takes on screen in a production build is measured on a Mac.
    if (flights.length !== 1)
      failures.push(`the window flew ${flights.length} times, not once`)
    else {
      const [flight] = flights
      const landing = await page.evaluate(({ from, frames }) => {
        const last = frames.at(-1)
        const probe = document.createElement("div")
        Object.assign(probe.style, {
          position: "fixed",
          left: `${from.left}px`,
          top: `${from.top}px`,
          width: `${from.width}px`,
          height: `${from.height}px`,
          transform: last.transform,
        })
        document.body.append(probe)
        const box = probe.getBoundingClientRect()
        probe.remove()
        return {
          x: box.left + box.width / 2,
          y: box.top + box.height / 2,
          width: box.width,
          height: box.height,
          opacity: Number(last.opacity),
          round: frames.slice(1).every((frame) => frame.borderRadius === "50%"),
          offset: last.offset,
        }
      }, flight)
      if (
        Math.abs(landing.x - tray.x) > 1 ||
        Math.abs(landing.y - tray.y) > 1 ||
        Math.abs(landing.width - 17.6) > 0.5 ||
        Math.abs(landing.height - 17.6) > 0.5 ||
        landing.opacity !== 0 ||
        !landing.round ||
        flight.duration !== 900
      )
        failures.push(
          `the flight lands ${JSON.stringify({ ...landing, duration: flight.duration })}, not a round 17.6 px light on ${JSON.stringify(tray)} over 900 ms`,
        )
    }
    if (!handed) failures.push("finishing setup did not hand over to the host")
    else if (
      finishes.length !== 1 ||
      finishes[0].completed !== true ||
      finishes[0].agent !== chosen
    )
      failures.push(
        `finishing handed over ${JSON.stringify(finishes)}, not one finish on ${chosen}`,
      )
    else if (finishes[0].windowShown)
      failures.push("setup handed over while its window was still on screen")
    if (trayAsks !== 1)
      failures.push(
        `the flight asked where the menu bar icon is ${trayAsks} times, not once`,
      )
  } finally {
    await page.close()
  }
}

/**
 * Where setup's corner buttons are, against its window: which buttons are
 * drawn, and for each its centre as fractions of the window's width and
 * height, and whether it is round.
 */
function setupCorners(page) {
  return page.evaluate((labels) => {
    const frame = document.querySelector(".nessa-setup-window")?.getBoundingClientRect()
    const at = (label) => {
      const button = document.querySelector(`button[aria-label="${label}"]`)
      if (!frame || !button) return null
      const box = button.getBoundingClientRect()
      return {
        x: (box.left + box.width / 2 - frame.left) / frame.width,
        y: (box.top + box.height / 2 - frame.top) / frame.height,
        round:
          Math.abs(box.width - box.height) < 0.5 &&
          parseFloat(getComputedStyle(button).borderRadius) >= box.width / 2 - 0.5,
      }
    }
    return { back: at(labels.back), close: at(labels.close) }
  }, names.setup)
}

/** Whether a corner button sits in the window's top-left or top-right corner. */
function inCorner(place, side) {
  if (!place || !place.round || place.y > 0.15) return false
  return side === "left" ? place.x < 0.15 : place.x > 0.85
}
