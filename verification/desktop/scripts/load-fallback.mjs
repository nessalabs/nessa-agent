#!/usr/bin/env node
/**
 * The load fallback in `index.html`: what the panel and setup show before the
 * frontend mounts.
 *
 * On macOS and Linux the panel's webview is larger than its window and pinned
 * to the window's bottom right (`src/panel/adapters/panel-frame.ts`), so the
 * viewport is the stage and only its bottom-right corner is on screen. A
 * native scenario runs the real frontend against a fake host whose startup
 * never answers, so the panel never mounts, and which reports the window's
 * size (or never does, or refuses); `main.tsx` writes that size through
 * `windowSize()` and `publishWindowSize()`. A browser scenario holds every
 * script back instead. A held-back script shows the calm screen and logs
 * the page it could not load.
 * Each other scenario checks that "Loading" sits wholly inside the visible
 * window, centred in it once its size is known, and that nothing paints
 * over it. The avatar mark is absent on both screens.
 */
import { mkdirSync } from "node:fs"
import { join } from "node:path"
import { launch } from "./lib/browser.mjs"
import { attempt } from "./lib/cli.mjs"
import { main } from "./lib/run.mjs"
import { css } from "./lib/selectors.mjs"

/** `host`: a window size the host reports, "pending", "refused", or null for a plain browser. */
const scenarios = [
  {
    name: "panel, default frame",
    surface: "panel",
    stage: { width: 1440, height: 875 },
    host: { width: 420, height: 835 },
    centred: true,
  },
  {
    name: "panel, configured short",
    surface: "panel",
    stage: { width: 1920, height: 1055 },
    host: { width: 420, height: 320 },
    centred: true,
  },
  {
    name: "panel, narrow",
    surface: "panel",
    stage: { width: 1280, height: 695 },
    host: { width: 300, height: 655 },
    centred: true,
  },
  {
    name: "panel, size not yet reported",
    surface: "panel",
    stage: { width: 1440, height: 875 },
    host: "pending",
    visible: { width: 420, height: 320 },
  },
  {
    name: "panel, size refused",
    surface: "panel",
    stage: { width: 1440, height: 875 },
    host: "refused",
    visible: { width: 420, height: 320 },
  },
  {
    name: "panel, frontend never loads",
    surface: "panel",
    stage: { width: 420, height: 800 },
    host: null,
  },
  {
    name: "setup",
    surface: "setup",
    stage: { width: 1000, height: 700 },
    host: null,
    centred: true,
  },
]

/**
 * Installed before the page's own scripts, as Tauri installs its IPC. Only
 * `panel_size` is ever answered: startup, and everything else, waits forever.
 */
function fakeHost({ host, installRequired, holdFirstInstallRead }) {
  if (host === null) return
  let callbacks = 0
  let listener
  const installSnapshot = () => {
    const status = sessionStorage.getItem("nessa-install-attempt")
    if (status === "copying") return { state: "copying", revision: 1 }
    if (status === "installed" || status === "failed")
      return { state: "settled", revision: 2, outcome: status }
    return { state: "idle", revision: 0 }
  }
  if (installRequired) {
    window.progressCopy = (status) => {
      sessionStorage.setItem("nessa-install-attempt", status)
      listener?.(installSnapshot())
    }
  }
  window.__TAURI_INTERNALS__ = {
    transformCallback: () => ++callbacks,
    invoke(command, args) {
      if (installRequired && command === "host_startup")
        return Promise.resolve({ state: "install-required" })
      if (installRequired && command === "observe_nessa_install") {
        window.installReads = (window.installReads ?? 0) + 1
        if (holdFirstInstallRead && window.installReads === 1)
          return new Promise((resolve) => {
            window.finishFirstInstallRead = resolve
          })
        if (window.holdInstallReads)
          return new Promise((resolve) => {
            window.finishHeldInstallRead = resolve
          })
        const state = installSnapshot()
        if (args.after !== state.revision) return Promise.resolve(state)
        window.observingRevision = args.after
        return new Promise((resolve, reject) => {
          listener = resolve
          window.loseCopyObservation = () => reject(new Error("IPC interrupted"))
        })
      }
      if (installRequired && command === "copy_nessa_to_applications") {
        window.copies = (window.copies ?? 0) + 1
        window.requestedInstallRevision = args.expectedRevision
        return new Promise((resolve) => {
          window.replyToMove = resolve
        })
      }
      if (installRequired && command === "quit_nessa") {
        window.quits = (window.quits ?? 0) + 1
        return Promise.resolve()
      }
      if (command !== "panel_size" || host === "pending") return new Promise(() => {})
      if (host === "refused") return Promise.reject(new Error("refused"))
      return Promise.resolve(host)
    },
  }
}

async function measure(page) {
  return page.evaluate(
    ([message, loadMark, startupMark, title, startupLine]) => {
      const messageElement = document.querySelector(message)
      const markElement =
        document.querySelector(startupMark) ?? document.querySelector(loadMark)
      const titleElement =
        document.querySelector(startupLine) ?? document.querySelector(title)
      const rectOf = (element) => {
        const r = element.getBoundingClientRect()
        return { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
      }
      const messageRect = rectOf(messageElement)
      const t = titleElement.getBoundingClientRect()
      const titleRect = { left: t.left, top: t.top, right: t.right, bottom: t.bottom }
      const covering = document.elementFromPoint(
        (t.left + t.right) / 2,
        (t.top + t.bottom) / 2,
      )
      const actions = document.querySelector("[data-nessa-startup-actions]")
      const actionRect = actions ? actions.getBoundingClientRect() : null
      return {
        message: messageRect,
        markPresent: Boolean(markElement),
        titleLayoutOwned: titleElement.offsetParent === messageElement,
        title: titleRect,
        actions: actionRect
          ? {
              left: actionRect.left,
              top: actionRect.top,
              right: actionRect.right,
              bottom: actionRect.bottom,
            }
          : null,
        text: messageElement.textContent.trim(),
        titleOnTop: covering === titleElement || titleElement.contains(covering),
        code:
          document.querySelector("[data-nessa-startup-code]")?.textContent?.trim() ??
          null,
        restart: Boolean(document.querySelector('[aria-label="Restart"]')),
        quit: Boolean(document.querySelector('[aria-label="Quit"]')),
        animations: document.getAnimations().length,
        images: document.images.length,
        overflow:
          document.documentElement.scrollWidth > innerWidth ||
          document.documentElement.scrollHeight > innerHeight,
      }
    },
    [css.loadMessage, css.loadMark, css.startupMark, css.loadTitle, css.startupLine],
  )
}

function check(scenario, m) {
  const failures = []
  const { stage } = scenario
  const window =
    typeof scenario.host === "object" && scenario.host ? scenario.host : scenario.visible
  // The window is pinned to the stage's bottom right; a plain viewport is all window.
  const clip = window
    ? {
        left: stage.width - window.width,
        top: stage.height - window.height,
        right: stage.width,
        bottom: stage.height,
      }
    : { left: 0, top: 0, right: stage.width, bottom: stage.height }
  if (m.markPresent) failures.push("the avatar mark is on the screen")
  if (m.images !== 0)
    failures.push(`the screen shows ${m.images} image${m.images === 1 ? "" : "s"}`)
  const content = {
    left: Math.min(m.title.left, m.actions?.left ?? Infinity),
    top: Math.min(m.title.top, m.actions?.top ?? Infinity),
    right: Math.max(m.title.right, m.actions?.right ?? -Infinity),
    bottom: Math.max(m.title.bottom, m.actions?.bottom ?? -Infinity),
  }
  const inside =
    content.left >= clip.left - 0.5 &&
    content.top >= clip.top - 0.5 &&
    content.right <= clip.right + 0.5 &&
    content.bottom <= clip.bottom + 0.5
  if (!inside)
    failures.push(
      `the line ${JSON.stringify(content)} is not inside the visible window ${JSON.stringify(clip)}`,
    )
  if (!m.titleLayoutOwned)
    failures.push("the fixed message grid does not own the line's layout")
  if (scenario.centred) {
    const dx = (content.left + content.right) / 2 - (clip.left + clip.right) / 2
    const dy = (content.top + content.bottom) / 2 - (clip.top + clip.bottom) / 2
    if (Math.abs(dx) > 1 || Math.abs(dy) > 1)
      failures.push(
        `off centre of the visible window by ${dx.toFixed(1)}, ${dy.toFixed(1)}`,
      )
  }
  if (scenario.host === null) {
    if (!m.text.includes("Nessa couldn’t start"))
      failures.push(`says ${JSON.stringify(m.text)}, not that Nessa couldn’t start`)
    if (m.code !== "STARTUP_MODULE")
      failures.push(`code is ${JSON.stringify(m.code)}, not STARTUP_MODULE`)
    if (m.text.includes("did not serve") || m.text.includes("/src/"))
      failures.push(`the log sentence is on the screen: ${JSON.stringify(m.text)}`)
    if (!m.restart || !m.quit) failures.push("Restart or Quit is missing")
  } else if (m.text !== "Loading")
    failures.push(`says ${JSON.stringify(m.text)}, not "Loading"`)
  if (!m.titleOnTop) failures.push("something paints over the title")
  if (m.overflow) failures.push("the page scrolls")
  return { failures, measured: { clip, content } }
}

await main(
  {
    name: "load-fallback",
    summary:
      "Loading sits inside the visible window, and neither screen shows the avatar",
    defaults: { engine: "chromium,webkit" },
  },
  async ({ options, rep, url }) => {
    const origin = new URL(url).origin
    for (const engine of options.engines) {
      let browser
      try {
        browser = await launch(engine, options)
      } catch (error) {
        rep.add({ name: "launch", engine, cannotRun: true, error: error.message })
        continue
      }
      try {
        for (const motion of ["no-preference", "reduce"])
          for (const scenario of scenarios) {
            if (motion === "reduce" && scenario.name !== "panel, default frame") continue
            const name = `${scenario.name}${motion === "reduce" ? ", reduced motion" : ""}`
            await attempt(
              rep,
              { name, engine, width: scenario.stage.width },
              async () => {
                const context = await browser.newContext({
                  viewport: scenario.stage,
                  deviceScaleFactor: 2,
                  reducedMotion: motion,
                })
                try {
                  await context.addInitScript(fakeHost, { host: scenario.host })
                  const page = await context.newPage()
                  const errors = []
                  const held = new Set()
                  const heldUrls = new Set()
                  page.on("pageerror", (error) =>
                    errors.push(`pageerror: ${error.message.split("\n")[0]}`),
                  )
                  page.on("console", (message) => {
                    if (message.type() !== "error") return
                    // Chromium reports each held-back script once more, as a
                    // failed resource at that script's URL. The calm screen
                    // logs the detailed cause; that line is the log.
                    if (heldUrls.has(message.location()?.url ?? "")) return
                    if (message.text().startsWith("[nessa] ")) return
                    errors.push(`console.error: ${message.text().slice(0, 300)}`)
                  })
                  // Hold the frontend back so the fallback is what stays: every
                  // script the page loads, whether dev's /src/main.tsx or a
                  // production build's hashed entry. The bootstrap is inline.
                  // Without a host the frontend mounts at once, so hold back every
                  // script it loads (dev's /src/main.tsx or a build's hashed entry).
                  const holding = scenario.host === null
                  await page.route("**/*", (route) => {
                    if (!holding || route.request().resourceType() !== "script")
                      return route.continue()
                    held.add(route.request())
                    heldUrls.add(route.request().url())
                    return route.abort()
                  })
                  page.on("requestfailed", (request) => {
                    if (held.has(request) || /favicon\.ico/.test(request.url())) return
                    errors.push(
                      `requestfailed: ${request.url()} ${request.failure()?.errorText ?? ""}`,
                    )
                  })
                  const search = scenario.surface === "setup" ? "?surface=setup" : ""
                  await page.goto(`${origin}/index.html${search}`)
                  await page.waitForSelector(`${css.loadTitle}, ${css.startupLine}`)
                  if (typeof scenario.host === "object" && scenario.host)
                    await page.waitForFunction(() =>
                      document.documentElement.style.getPropertyValue(
                        "--nessa-window-width",
                      ),
                    )
                  else if (scenario.host === null)
                    await page.waitForFunction(
                      () =>
                        document
                          .querySelector("[data-nessa-startup-code]")
                          ?.textContent?.trim() === "STARTUP_MODULE",
                    )
                  else await page.waitForLoadState("networkidle")
                  await page.evaluate(() => new Promise(requestAnimationFrame))
                  const m = await measure(page)
                  const result = {
                    ...check(scenario, m),
                    animations: m.animations,
                  }
                  if (holding && held.size === 0)
                    result.failures.push("no frontend script was held back")
                  if (!(await page.$(css.loadMessage)))
                    result.failures.push("the frontend replaced the fallback")
                  result.failures.push(...errors)
                  if (m.animations !== 0)
                    result.failures.push(
                      `${m.animations} animations run on the load screen`,
                    )
                  return result
                } finally {
                  await context.close()
                }
              },
            )
          }
        await attempt(
          rep,
          { name: "macOS disk-image install guidance", engine, width: 1280 },
          async () => {
            const context = await browser.newContext({
              viewport: { width: 1280, height: 700 },
            })
            try {
              await context.addInitScript(fakeHost, {
                host: { width: 320, height: 320 },
                installRequired: true,
              })
              const page = await context.newPage()
              await page.goto(`${origin}/index.html`)
              const line = page.getByRole("heading", {
                name: "Move Nessa to Applications to continue.",
              })
              const cancel = page.getByRole("button", { name: "Cancel" })
              const done = page.getByRole("button", { name: "Done" })
              const move = page.getByRole("button", { name: "Move to Applications" })
              const failures = []
              await cancel.waitFor({ timeout: 8000 })
              const bounds = await line.boundingBox()
              const cancelBounds = await cancel.boundingBox()
              const moveBounds = await move.boundingBox()
              for (const [name, rect] of [
                ["install instructions", bounds],
                ["Cancel", cancelBounds],
                ["Move to Applications", moveBounds],
              ]) {
                if (
                  !rect ||
                  rect.x < 960 ||
                  rect.y < 380 ||
                  rect.x + rect.width > 1280 ||
                  rect.y + rect.height > 700
                )
                  failures.push(`${name} is outside the visible 320 × 320 panel`)
              }
              if (
                (await line.textContent()) !== "Move Nessa to Applications to continue."
              )
                failures.push("the screen does not tell the user how to install the app")
              if (await page.getByRole("button", { name: "Restart" }).isVisible())
                failures.push(
                  "the screen still offers a restart that cannot fix the refusal",
                )
              if (await page.locator(css.startupCode).isVisible())
                failures.push("the install prompt shows a diagnostic code")
              await move.click()
              await page.waitForFunction(
                () => window.copies === 1 && window.requestedInstallRevision === 0,
                null,
                {
                  timeout: 5000,
                },
              )
              if (await move.isVisible())
                failures.push("the unanswered request still offers another Move")
              await page.reload()
              await page.waitForFunction(() => window.observingRevision === 0, null, {
                timeout: 8000,
              })
              await page.evaluate(() => window.progressCopy("copying"))
              await page.waitForFunction(() => window.observingRevision === 1, null, {
                timeout: 5000,
              })
              const checkStatus = page.getByRole("button", { name: "Check status" })
              if (!(await cancel.isDisabled()) || !(await checkStatus.isEnabled()))
                failures.push(
                  "the admitted copy did not keep read-only recovery and disable Cancel",
                )
              if (await page.evaluate(() => !!window.copies))
                failures.push("the reloading renderer requested a second copy")
              await page.evaluate(() => window.loseCopyObservation())
              await checkStatus.waitFor({ timeout: 5000 })
              if (!(await cancel.isDisabled()))
                failures.push(
                  "losing observation enabled Cancel during a known native copy",
                )
              await page.evaluate(() => window.progressCopy("installed"))
              await checkStatus.click()
              if (await page.evaluate(() => !!window.copies))
                failures.push("checking status admitted another copy")
              await page
                .getByRole("heading", { name: "Nessa is in Applications.", exact: false })
                .waitFor()
              if (await move.isVisible())
                failures.push("the app still offers a copy after installation")
              await done.click()
              await page.waitForFunction(() => window.quits >= 1, null, { timeout: 5000 })
              if ((await page.evaluate(() => window.quits)) !== 1)
                failures.push("Done did not call the host once")
              return { failures, measured: { bounds, cancelBounds, moveBounds } }
            } finally {
              await context.close()
            }
          },
        )
        for (const [scenario, name] of [
          ["first-read", "held first install read has read-only recovery"],
          ["focus", "install primary controls have visible keyboard focus"],
          ["press-key", "a held Check key does not activate Move"],
          ["press-mouse", "a held Check click does not activate Move"],
          ["unanswered", "unanswered Move has read-only recovery"],
          ["copying", "admitted install can check status while its observer hangs"],
          ["installed", "install result survives observer loss"],
          ["failed", "failed install announces a fresh same-revision retry once"],
        ]) {
          await attempt(
            rep,
            {
              name,
              engine,
              width: 1280,
            },
            async () => {
              const context = await browser.newContext({
                viewport: { width: 1280, height: 700 },
              })
              try {
                await context.addInitScript(fakeHost, {
                  host: { width: 320, height: 320 },
                  installRequired: true,
                  holdFirstInstallRead:
                    scenario === "first-read" ||
                    scenario === "focus" ||
                    scenario.startsWith("press-"),
                })
                const page = await context.newPage()
                await page.goto(`${origin}/index.html`)
                const move = page.getByRole("button", { name: "Move to Applications" })
                const checkStatus = page.getByRole("button", { name: "Check status" })
                const cancel = page.getByRole("button", { name: "Cancel" })
                const done = page.getByRole("button", { name: "Done" })
                if (scenario === "focus") {
                  const failures = []
                  await page.waitForFunction(() => window.installReads === 1, null, {
                    timeout: 5000,
                  })
                  await page.keyboard.press("Tab")
                  await page.keyboard.press("Tab")
                  for (const control of [checkStatus, move]) {
                    await control.waitFor({ timeout: 5000 })
                    const ring = await control.evaluate((button) => {
                      const style = getComputedStyle(button)
                      const channels = style.outlineColor.match(/[0-9.]+/g) ?? []
                      const [r, g, b, alpha = 1] = channels.map(Number)
                      const luminance = [r, g, b].map((value) => {
                        const channel = (value * alpha) / 255
                        return channel <= 0.04045
                          ? channel / 12.92
                          : ((channel + 0.055) / 1.055) ** 2.4
                      })
                      return {
                        focused: button === document.activeElement,
                        width: parseFloat(style.outlineWidth),
                        offset: parseFloat(style.outlineOffset),
                        contrast:
                          1 +
                          (0.2126 * luminance[0] +
                            0.7152 * luminance[1] +
                            0.0722 * luminance[2]) /
                            0.05,
                      }
                    })
                    if (
                      !ring.focused ||
                      ring.width < 2 ||
                      ring.offset < 2 ||
                      !(ring.contrast >= 3)
                    )
                      failures.push(
                        `keyboard focus on ${await control.textContent()} has a ${ring.contrast.toFixed(2)}:1 outline against the overlay`,
                      )
                    if (control === checkStatus) {
                      if (options.shots && engine === "chromium") {
                        mkdirSync(options.shots, { recursive: true })
                        await page.screenshot({
                          path: join(options.shots, "install-check-focus.png"),
                          clip: { x: 960, y: 380, width: 320, height: 320 },
                        })
                      }
                      await page.evaluate(() =>
                        window.finishFirstInstallRead({ state: "idle", revision: 0 }),
                      )
                      await move.waitFor({ timeout: 5000 })
                      if (
                        (await page.getByRole("status").textContent()) !==
                        "Move to Applications is available."
                      )
                        failures.push("the status region did not announce Move readiness")
                      if (
                        await move.evaluate((button) => button === document.activeElement)
                      )
                        failures.push(
                          "Move took focus without a separate keyboard action",
                        )
                      await page.keyboard.press("Tab")
                    }
                  }
                  return { failures }
                }
                if (scenario.startsWith("press-")) {
                  const failures = []
                  await page.waitForFunction(() => window.installReads === 1, null, {
                    timeout: 5000,
                  })
                  const keyboard = scenario === "press-key"
                  if (keyboard) {
                    await checkStatus.focus()
                    await page.keyboard.down("Space")
                  } else {
                    await checkStatus.hover()
                    await page.mouse.down()
                  }
                  await page.evaluate(() =>
                    window.finishFirstInstallRead({ state: "idle", revision: 0 }),
                  )
                  await move.waitFor({ timeout: 5000 })
                  if (keyboard) await page.keyboard.up("Space")
                  else await page.mouse.up()
                  const copies = await page.evaluate(async () => {
                    await new Promise((done) =>
                      requestAnimationFrame(() => requestAnimationFrame(done)),
                    )
                    return window.copies ?? 0
                  })
                  if (copies !== 0) {
                    failures.push(
                      "releasing an activation started on Check dispatched Move",
                    )
                    return { failures }
                  }
                  await move.click({ timeout: 5000 })
                  await page.waitForFunction(() => window.copies === 1, null, {
                    timeout: 5000,
                  })
                  if ((await page.evaluate(() => window.requestedInstallRevision)) !== 0)
                    failures.push(
                      "a new Move activation did not send the displayed revision",
                    )
                  return { failures }
                }
                if (scenario === "first-read") {
                  const failures = []
                  await page.waitForFunction(() => window.installReads === 1, null, {
                    timeout: 5000,
                  })
                  if (
                    !(await checkStatus.isVisible()) ||
                    !(await checkStatus.isEnabled()) ||
                    !(await cancel.isEnabled()) ||
                    (await move.isVisible())
                  ) {
                    failures.push(
                      "the held first read did not offer only Cancel and Check status",
                    )
                    return { failures }
                  }
                  if (options.shots && engine === "chromium") {
                    mkdirSync(options.shots, { recursive: true })
                    await page.screenshot({
                      path: join(options.shots, "install-first-read.png"),
                      clip: { x: 960, y: 380, width: 320, height: 320 },
                    })
                  }
                  await checkStatus.click()
                  await move.waitFor({ timeout: 5000 })
                  await page.evaluate(async () => {
                    window.finishFirstInstallRead({
                      state: "settled",
                      revision: 2,
                      outcome: "installed",
                    })
                    await new Promise(requestAnimationFrame)
                  })
                  if (!(await move.isEnabled()) || (await done.isVisible()))
                    failures.push(
                      "the retired first read replaced the fresh actionable snapshot",
                    )
                  const calls = await page.evaluate(() => ({
                    reads: window.installReads,
                    copies: window.copies ?? 0,
                  }))
                  if (calls.reads !== 3 || calls.copies !== 0)
                    failures.push(
                      "Check did not replace observation without dispatching Move",
                    )
                  await cancel.click()
                  await page.waitForFunction(() => window.quits === 1, null, {
                    timeout: 5000,
                  })
                  return { failures }
                }
                await move.click({ timeout: 8000 })
                await page.waitForFunction(
                  () => window.observingRevision === 0 && window.copies === 1,
                  null,
                  { timeout: 5000 },
                )
                const failures = []
                if (scenario === "copying") {
                  await page.evaluate(() => {
                    window.replyToMove({ state: "copying", revision: 1 })
                    sessionStorage.setItem("nessa-install-attempt", "installed")
                  })
                  await page
                    .getByRole("heading", {
                      name: "Moving Nessa to Applications…",
                    })
                    .waitFor({ timeout: 5000 })
                  if (
                    !(await checkStatus.isVisible()) ||
                    !(await cancel.isDisabled()) ||
                    (await move.isVisible())
                  ) {
                    failures.push(
                      "a held observer left an admitted copy without read-only recovery",
                    )
                  } else {
                    await checkStatus.click({ timeout: 5000 })
                    await done.waitFor({ timeout: 5000 })
                  }
                } else if (scenario === "installed") {
                  await page.evaluate(() =>
                    window.replyToMove({
                      state: "settled",
                      revision: 2,
                      outcome: "installed",
                    }),
                  )
                  await done.waitFor({ timeout: 5000 })
                  await page.evaluate(async () => {
                    window.loseCopyObservation()
                    await new Promise((resolve) =>
                      requestAnimationFrame(() => requestAnimationFrame(resolve)),
                    )
                  })
                  if (!(await done.isVisible()) || (await checkStatus.isVisible()))
                    failures.push("an older observer failure replaced native Installed")
                  if (
                    !(await page
                      .getByRole("heading", {
                        name: "Nessa is in Applications. Open it from there.",
                      })
                      .isVisible())
                  )
                    failures.push(
                      "the installed instruction was hidden after losing observation",
                    )
                } else if (scenario === "failed") {
                  const before = await page.evaluate(() => {
                    window.holdInstallReads = true
                    return window.installReads
                  })
                  await checkStatus.click({ timeout: 5000 })
                  await page.waitForFunction(
                    (reads) => window.installReads > reads,
                    before,
                    {
                      timeout: 5000,
                    },
                  )
                  const failed = { state: "settled", revision: 2, outcome: "failed" }
                  const status = page.getByRole("status")
                  await page.evaluate((snapshot) => window.replyToMove(snapshot), failed)
                  const fallback =
                    "Nessa couldn’t be copied. Cancel and drag it into Applications in Finder."
                  await page
                    .getByRole("heading", { name: fallback, exact: true })
                    .waitFor({ timeout: 5000 })
                  if (
                    !(await checkStatus.isEnabled()) ||
                    !(await cancel.isEnabled()) ||
                    (await move.isVisible()) ||
                    (await status.textContent()) !== fallback
                  )
                    failures.push(
                      "a pending observation hid the confirmed failure or disabled recovery",
                    )
                  await status.evaluate((region) => {
                    window.installAnnouncements = []
                    new MutationObserver(() => {
                      window.installAnnouncements.push(region.textContent)
                    }).observe(region, {
                      childList: true,
                      characterData: true,
                      subtree: true,
                    })
                  })
                  const retired = await page.evaluate(async () => {
                    window.progressCopy("failed")
                    await new Promise((resolve) =>
                      requestAnimationFrame(() => requestAnimationFrame(resolve)),
                    )
                    return { copies: window.copies, cues: window.installAnnouncements }
                  })
                  if (
                    (await move.isVisible()) ||
                    (await status.textContent()) !== fallback ||
                    retired.cues.length !== 0 ||
                    retired.copies !== 1
                  )
                    failures.push("the retired same-revision observation unlocked retry")
                  if (failures.length) return { failures }

                  const reads = await page.evaluate(async () => {
                    const count = window.installReads
                    window.finishHeldInstallRead({ state: "copying", revision: 1 })
                    await new Promise((resolve) =>
                      requestAnimationFrame(() => requestAnimationFrame(resolve)),
                    )
                    return count
                  })
                  await page.waitForFunction(
                    (count) => window.installReads > count,
                    reads,
                  )
                  if (
                    (await move.isVisible()) ||
                    (await status.textContent()) !== fallback ||
                    !(await checkStatus.isEnabled())
                  )
                    failures.push("the current lower-revision observation unlocked retry")
                  if (failures.length) return { failures }

                  await checkStatus.focus()
                  await page.keyboard.down("Space")
                  await page.evaluate((snapshot) => {
                    window.finishHeldInstallRead(snapshot)
                  }, failed)
                  await move.waitFor({ timeout: 5000 })
                  await page.keyboard.up("Space")
                  const focusedMove = await move.evaluate(
                    (button) => button === document.activeElement,
                  )
                  const retry =
                    "Nessa couldn’t be copied. You can try Move to Applications again."
                  if (
                    (await status.textContent()) !== retry ||
                    !(await page
                      .getByRole("heading", { name: retry, exact: true })
                      .isVisible())
                  )
                    failures.push(
                      "the status region and heading did not offer a truthful retry",
                    )
                  if (focusedMove || (await checkStatus.isVisible()))
                    failures.push(
                      "Failed retry reused or automatically focused the Move control",
                    )

                  const duplicate = await page.evaluate((snapshot) => {
                    const count = window.installReads
                    window.finishHeldInstallRead(snapshot)
                    return count
                  }, failed)
                  await page.waitForFunction(
                    (count) => window.installReads > count,
                    duplicate,
                  )
                  const announcements = await page.evaluate(async () => {
                    await new Promise((resolve) =>
                      requestAnimationFrame(() => requestAnimationFrame(resolve)),
                    )
                    return window.installAnnouncements
                  })
                  if (announcements.length !== 1 || announcements[0] !== retry)
                    failures.push(
                      `expected one retry announcement after fresh and duplicate status; got ${JSON.stringify(announcements)}`,
                    )
                  if (options.shots && engine === "chromium" && !failures.length) {
                    mkdirSync(options.shots, { recursive: true })
                    await page.screenshot({
                      path: join(options.shots, "install-failed-retry.png"),
                      clip: { x: 960, y: 380, width: 320, height: 320 },
                    })
                  }
                  if ((await page.evaluate(() => window.copies)) !== 1)
                    failures.push(
                      "releasing Check or observing Failed sent an unintended Move",
                    )
                  if (failures.length) return { failures }
                  await move.click({ timeout: 5000 })
                  await page.waitForFunction(
                    () => window.copies === 2 && window.requestedInstallRevision === 2,
                    null,
                    { timeout: 5000 },
                  )
                  return {
                    failures,
                    measured: { announcements, focusedMove, copiesBeforeRetry: 1 },
                  }
                } else {
                  await page.evaluate(() => window.loseCopyObservation())
                  const before = await page.evaluate(() => window.installReads)
                  await checkStatus.click({ timeout: 5000 })
                  await page.waitForFunction(
                    (count) => window.installReads >= count + 2,
                    before,
                    { timeout: 5000 },
                  )
                  for (let heartbeat = 0; heartbeat < 2; heartbeat++) {
                    const count = await page.evaluate(() => {
                      window.progressCopy("idle")
                      return window.installReads
                    })
                    await page.waitForFunction(
                      (reads) => window.installReads > reads,
                      count,
                      { timeout: 5000 },
                    )
                  }
                  if (
                    !(await checkStatus.isVisible()) ||
                    !(await cancel.isEnabled()) ||
                    (await move.isVisible())
                  ) {
                    failures.push(
                      "same-revision Idle hid Check status or Cancel, or offered another Move",
                    )
                  } else {
                    await cancel.click()
                    await page.waitForFunction(() => window.quits === 1, null, {
                      timeout: 5000,
                    })
                  }
                }
                if ((await page.evaluate(() => window.copies)) !== 1)
                  failures.push("the renderer sent more than one Move")
                if (
                  options.shots &&
                  engine === "chromium" &&
                  (scenario === "installed" || scenario === "unanswered") &&
                  !failures.length
                ) {
                  mkdirSync(options.shots, { recursive: true })
                  await page.screenshot({
                    path: join(
                      options.shots,
                      scenario === "installed"
                        ? "install-done.png"
                        : "install-check-status.png",
                    ),
                    clip: { x: 960, y: 380, width: 320, height: 320 },
                  })
                }
                return { failures }
              } finally {
                await context.close()
              }
            },
          )
        }
      } finally {
        await browser.close()
      }
    }
  },
)
