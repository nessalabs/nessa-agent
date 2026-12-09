import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

const LOAD_MESSAGE = "[data-nessa-load-message]"
const LOAD_MARK = "[data-nessa-load-mark]"
const STARTUP_MARK = "[data-nessa-startup-mark]"
const LOAD_TITLE = "[data-nessa-load-title]"
const STARTUP_LINE = "[data-nessa-startup-line]"
const STARTUP_CODE = "[data-nessa-startup-code]"

type LoadScenario = {
  readonly name: string
  readonly surface: "panel" | "setup"
  readonly stage: { readonly width: number; readonly height: number }
  readonly host:
    { readonly width: number; readonly height: number } | "pending" | "refused" | null
  readonly visible?: { readonly width: number; readonly height: number }
  readonly centred?: boolean
  readonly reducedMotion?: "no-preference" | "reduce"
}

const LOAD_SCENARIOS: readonly LoadScenario[] = [
  {
    name: "panel, default frame",
    surface: "panel",
    stage: { width: 1440, height: 875 },
    host: { width: 420, height: 835 },
    centred: true,
    reducedMotion: "no-preference",
  },
  {
    name: "panel, default frame, reduced motion",
    surface: "panel",
    stage: { width: 1440, height: 875 },
    host: { width: 420, height: 835 },
    centred: true,
    reducedMotion: "reduce",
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

function installLoadFakeHost(config: {
  readonly host: LoadScenario["host"]
  readonly installRequired?: boolean
  readonly holdFirstInstallRead?: boolean
}): void {
  const { host, installRequired, holdFirstInstallRead } = config
  if (host === null) return
  let callbacks = 0
  let listener: ((value: unknown) => void) | undefined
  const win = window as unknown as Record<string, unknown>
  const installSnapshot = () => {
    const status = sessionStorage.getItem("nessa-install-attempt")
    if (status === "copying") return { state: "copying", revision: 1 }
    if (status === "installed" || status === "failed")
      return { state: "settled", revision: 2, outcome: status }
    return { state: "idle", revision: 0 }
  }
  if (installRequired) {
    win.progressCopy = (status: string) => {
      sessionStorage.setItem("nessa-install-attempt", status)
      listener?.(installSnapshot())
    }
  }
  win.__TAURI_INTERNALS__ = {
    transformCallback: () => ++callbacks,
    invoke(command: string, args: Record<string, unknown>) {
      if (installRequired && command === "host_startup")
        return Promise.resolve({ state: "install-required" })
      if (installRequired && command === "observe_nessa_install") {
        win.installReads = Number(win.installReads ?? 0) + 1
        if (holdFirstInstallRead && win.installReads === 1)
          return new Promise((resolve) => {
            win.finishFirstInstallRead = resolve
          })
        if (win.holdInstallReads)
          return new Promise((resolve) => {
            win.finishHeldInstallRead = resolve
          })
        const state = installSnapshot()
        if (args.after !== state.revision) return Promise.resolve(state)
        win.observingRevision = args.after
        return new Promise((resolve, reject) => {
          listener = resolve
          win.loseCopyObservation = () => reject(new Error("IPC interrupted"))
        })
      }
      if (installRequired && command === "copy_nessa_to_applications") {
        win.copies = Number(win.copies ?? 0) + 1
        win.requestedInstallRevision = args.expectedRevision
        return new Promise((resolve) => {
          win.replyToMove = resolve
        })
      }
      if (installRequired && command === "quit_nessa") {
        win.quits = Number(win.quits ?? 0) + 1
        return Promise.resolve()
      }
      if (command !== "panel_size" || host === "pending") return new Promise(() => {})
      if (host === "refused") return Promise.reject(new Error("refused"))
      return Promise.resolve(host)
    },
  }
}

async function measureLoadFallback(page: Page) {
  return page.evaluate(
    ([message, loadMark, startupMark, title, startupLine]) => {
      const messageElement = document.querySelector(message)
      const markElement =
        document.querySelector(startupMark) ?? document.querySelector(loadMark)
      const titleElement =
        document.querySelector(startupLine) ?? document.querySelector(title)
      if (!messageElement || !titleElement) return null
      const rectOf = (element: Element) => {
        const r = element.getBoundingClientRect()
        return { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
      }
      const titleRect = rectOf(titleElement)
      const covering = document.elementFromPoint(
        (titleRect.left + titleRect.right) / 2,
        (titleRect.top + titleRect.bottom) / 2,
      )
      const actions = document.querySelector("[data-nessa-startup-actions]")
      return {
        markPresent: Boolean(markElement),
        titleLayoutOwned: (titleElement as HTMLElement).offsetParent === messageElement,
        title: titleRect,
        actions: actions ? rectOf(actions) : null,
        text: (messageElement.textContent ?? "").trim(),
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
    [LOAD_MESSAGE, LOAD_MARK, STARTUP_MARK, LOAD_TITLE, STARTUP_LINE],
  )
}

export default story(
  {
    rule: "LOADFALL-001",
    scenario: "load-fallback-and-macos-install-guidance-lifecycle",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const origin = new URL(baseWindow.page.url()).origin
    const browser = baseWindow.page.context().browser()
    assert.ok(browser, "browser available for load fallback checks")

    for (const scenario of LOAD_SCENARIOS) {
      const context = await browser.newContext({
        viewport: scenario.stage,
        deviceScaleFactor: 2,
        reducedMotion: scenario.reducedMotion ?? "no-preference",
      })
      const errors: string[] = []
      try {
        await context.addInitScript(installLoadFakeHost, { host: scenario.host })
        const page = await context.newPage()
        const heldUrls = new Set<string>()
        const heldRequests = new Set<unknown>()
        page.on("pageerror", (error) => errors.push(`pageerror: ${error.message}`))
        page.on("console", (message) => {
          if (message.type() !== "error") return
          if (heldUrls.has(message.location()?.url ?? "")) return
          if (message.text().startsWith("[nessa] ")) return
          errors.push(`console.error: ${message.text().slice(0, 300)}`)
        })
        const holding = scenario.host === null
        await page.route("**/*", (route) => {
          if (!holding || route.request().resourceType() !== "script")
            return route.continue()
          heldRequests.add(route.request())
          heldUrls.add(route.request().url())
          return route.abort()
        })
        page.on("requestfailed", (request) => {
          if (heldRequests.has(request) || /favicon\.ico/.test(request.url())) return
          errors.push(`requestfailed: ${request.url()}`)
        })

        const search = scenario.surface === "setup" ? "?surface=setup" : ""
        await page.goto(`${origin}/index.html${search}`)
        await waitFor(
          () => page.locator(`${LOAD_TITLE}, ${STARTUP_LINE}`).count(),
          (count) => count > 0,
          abort,
          `${scenario.name}: fallback title to render`,
        )

        if (typeof scenario.host === "object" && scenario.host) {
          await waitFor(
            () =>
              page.evaluate(() =>
                Boolean(
                  document.documentElement.style.getPropertyValue("--nessa-window-width"),
                ),
              ),
            (ready) => ready,
            abort,
            `${scenario.name}: window width CSS var to publish`,
          )
        } else if (scenario.host === null) {
          await waitFor(
            () =>
              page.evaluate(
                (codeSel) =>
                  document.querySelector(codeSel)?.textContent?.trim() ===
                  "STARTUP_MODULE",
                STARTUP_CODE,
              ),
            (ready) => ready,
            abort,
            `${scenario.name}: STARTUP_MODULE code to render`,
          )
        }

        const measured = await measureLoadFallback(page)
        assert.ok(measured, `${scenario.name}: measured load fallback`)
        assert.equal(measured.markPresent, false, `${scenario.name}: no avatar mark`)
        assert.equal(measured.images, 0, `${scenario.name}: no images`)
        assert.equal(measured.animations, 0, `${scenario.name}: no animations`)
        assert.equal(measured.titleLayoutOwned, true, `${scenario.name}: grid owns title`)
        assert.equal(measured.titleOnTop, true, `${scenario.name}: title on top`)
        assert.equal(measured.overflow, false, `${scenario.name}: no scroll overflow`)

        const visibleWindow =
          typeof scenario.host === "object" && scenario.host
            ? scenario.host
            : scenario.visible
        const clip = visibleWindow
          ? {
              left: scenario.stage.width - visibleWindow.width,
              top: scenario.stage.height - visibleWindow.height,
              right: scenario.stage.width,
              bottom: scenario.stage.height,
            }
          : {
              left: 0,
              top: 0,
              right: scenario.stage.width,
              bottom: scenario.stage.height,
            }
        const content = {
          left: Math.min(measured.title.left, measured.actions?.left ?? Infinity),
          top: Math.min(measured.title.top, measured.actions?.top ?? Infinity),
          right: Math.max(measured.title.right, measured.actions?.right ?? -Infinity),
          bottom: Math.max(measured.title.bottom, measured.actions?.bottom ?? -Infinity),
        }
        assert.ok(
          content.left >= clip.left - 0.5 &&
            content.top >= clip.top - 0.5 &&
            content.right <= clip.right + 0.5 &&
            content.bottom <= clip.bottom + 0.5,
          `${scenario.name}: content ${JSON.stringify(content)} inside ${JSON.stringify(clip)}`,
        )
        if (scenario.centred) {
          const dx = (content.left + content.right) / 2 - (clip.left + clip.right) / 2
          const dy = (content.top + content.bottom) / 2 - (clip.top + clip.bottom) / 2
          assert.ok(
            Math.abs(dx) <= 1 && Math.abs(dy) <= 1,
            `${scenario.name}: centred within 1px (dx=${dx}, dy=${dy})`,
          )
        }
        if (scenario.host === null) {
          assert.ok(
            heldRequests.size > 0,
            `${scenario.name}: at least one script held back`,
          )
          assert.ok(
            measured.text.includes("Nessa couldn’t start"),
            `${scenario.name}: calm startup screen line`,
          )
          assert.equal(measured.code, "STARTUP_MODULE")
          assert.equal(measured.restart, true)
          assert.equal(measured.quit, true)
        } else {
          assert.equal(measured.text, "Loading", `${scenario.name}: says Loading`)
        }
        assert.deepEqual(errors, [], `${scenario.name}: errors ${errors.join("; ")}`)
      } finally {
        await context.close()
      }
    }

    const installContext = await browser.newContext({
      viewport: { width: 1280, height: 700 },
    })
    const installErrors: string[] = []
    try {
      await installContext.addInitScript(installLoadFakeHost, {
        host: { width: 320, height: 320 },
        installRequired: true,
      })
      const page = await installContext.newPage()
      page.on("pageerror", (error) => installErrors.push(`pageerror: ${error.message}`))
      await page.goto(`${origin}/index.html`)

      const line = page.getByRole("heading", {
        name: "Move Nessa to Applications to continue.",
      })
      const cancel = page.getByRole("button", { name: "Cancel" })
      const done = page.getByRole("button", { name: "Done" })
      const move = page.getByRole("button", { name: "Move to Applications" })
      await waitFor(
        () => cancel.isVisible(),
        (visible) => visible,
        abort,
        "install guidance Cancel button to appear",
      )
      for (const [label, locator] of [
        ["instructions", line],
        ["Cancel", cancel],
        ["Move to Applications", move],
      ] as const) {
        const rect = await locator.boundingBox()
        assert.ok(
          rect &&
            rect.x >= 960 &&
            rect.y >= 380 &&
            rect.x + rect.width <= 1280 &&
            rect.y + rect.height <= 700,
          `${label} must fit inside visible 320x320 panel: ${JSON.stringify(rect)}`,
        )
      }
      assert.equal(await page.getByRole("button", { name: "Restart" }).isVisible(), false)
      assert.equal(await page.locator(STARTUP_CODE).isVisible(), false)

      await move.click()
      await waitFor(
        () =>
          page.evaluate(() => {
            const win = window as unknown as {
              copies?: number
              requestedInstallRevision?: number
            }
            return win.copies === 1 && win.requestedInstallRevision === 0
          }),
        (ok) => ok,
        abort,
        "Move to Applications to invoke copy_nessa_to_applications",
      )
      assert.equal(await move.isVisible(), false)

      await page.reload()
      await waitFor(
        () =>
          page.evaluate(
            () =>
              (window as unknown as { observingRevision?: number }).observingRevision ===
              0,
          ),
        (ok) => ok,
        abort,
        "reloaded install screen to observe revision 0",
      )
      await page.evaluate(() =>
        (window as unknown as { progressCopy: (s: string) => void }).progressCopy(
          "copying",
        ),
      )
      await waitFor(
        () =>
          page.evaluate(
            () =>
              (window as unknown as { observingRevision?: number }).observingRevision ===
              1,
          ),
        (ok) => ok,
        abort,
        "copying state to observe revision 1",
      )
      const checkStatus = page.getByRole("button", { name: "Check status" })
      assert.equal(await cancel.isDisabled(), true)
      assert.equal(await checkStatus.isEnabled(), true)

      await page.evaluate(async () => {
        ;(window as unknown as { loseCopyObservation: () => void }).loseCopyObservation()
        await new Promise((resolve) =>
          requestAnimationFrame(() => requestAnimationFrame(resolve)),
        )
      })
      await waitFor(
        () => checkStatus.isEnabled(),
        (enabled) => enabled,
        abort,
        "Check status to remain enabled after observer loss",
      )
      assert.equal(await cancel.isDisabled(), true)

      await page.evaluate(() =>
        (window as unknown as { progressCopy: (s: string) => void }).progressCopy(
          "installed",
        ),
      )
      await checkStatus.click()
      const installedHeading = page.getByRole("heading", {
        name: "Nessa is in Applications.",
        exact: false,
      })
      await waitFor(
        () => installedHeading.isVisible(),
        (visible) => visible,
        abort,
        "installed heading after Check status",
      )
      assert.equal(await move.isVisible(), false)

      await done.click()
      await waitFor(
        () => page.evaluate(() => (window as unknown as { quits?: number }).quits ?? 0),
        (quits) => quits >= 1,
        abort,
        "Done button to invoke quit_nessa",
      )
      assert.equal(
        await page.evaluate(() => (window as unknown as { quits?: number }).quits),
        1,
      )
      assert.deepEqual(
        installErrors,
        [],
        `install guidance errors: ${installErrors.join("; ")}`,
      )
    } finally {
      await installContext.close()
    }

    const firstReadContext = await browser.newContext({
      viewport: { width: 1280, height: 700 },
    })
    const firstReadErrors: string[] = []
    try {
      await firstReadContext.addInitScript(installLoadFakeHost, {
        host: { width: 320, height: 320 },
        installRequired: true,
        holdFirstInstallRead: true,
      })
      const page = await firstReadContext.newPage()
      page.on("pageerror", (error) => firstReadErrors.push(`pageerror: ${error.message}`))
      await page.goto(`${origin}/index.html`)

      await waitFor(
        () =>
          page.evaluate(
            () => (window as unknown as { installReads?: number }).installReads === 1,
          ),
        (ok) => ok,
        abort,
        "held first install read to start",
      )
      const checkStatus = page.getByRole("button", { name: "Check status" })
      const move = page.getByRole("button", { name: "Move to Applications" })
      const cancel = page.getByRole("button", { name: "Cancel" })
      const done = page.getByRole("button", { name: "Done" })
      assert.equal(await checkStatus.isVisible(), true)
      assert.equal(await checkStatus.isEnabled(), true)
      assert.equal(await cancel.isEnabled(), true)
      assert.equal(await move.isVisible(), false)

      await checkStatus.focus()
      await page.keyboard.down("Space")
      await page.evaluate(() =>
        (
          window as unknown as { finishFirstInstallRead: (v: unknown) => void }
        ).finishFirstInstallRead({ state: "idle", revision: 0 }),
      )
      await waitFor(
        () => move.isVisible(),
        (visible) => visible,
        abort,
        "Move button to appear after first read resolves",
      )
      await page.keyboard.up("Space")
      assert.equal(
        await page.evaluate(() => (window as unknown as { copies?: number }).copies ?? 0),
        0,
        "releasing Space held on Check status must not activate Move",
      )
      assert.equal(await done.isVisible(), false)
      await cancel.click()
      await waitFor(
        () => page.evaluate(() => (window as unknown as { quits?: number }).quits === 1),
        (ok) => ok,
        abort,
        "Cancel to invoke quit_nessa",
      )
      assert.deepEqual(
        firstReadErrors,
        [],
        `first-read install errors: ${firstReadErrors.join("; ")}`,
      )
    } finally {
      await firstReadContext.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
