import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { gatewayHost } from "../../src/desktop-host.mjs"

export default story(
  {
    rule: "LINGER-001",
    scenario: "linux-linger-offer-enable-and-unsupported-states",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "agent.mock.claude",
    ],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served !== undefined, "local gateway must be running")
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const setupUrl = new URL("/index.html?surface=setup", baseWindow.page.url()).href
    const endpoint = served.url.replace(/^http/, "ws")
    const credential = readFileSync(served.ownerTokenFile, "utf8").trim()
    const context = baseWindow.page.context()

    const runPhase = async (initial: { shown: string }, onAccept?: { shown: string }) => {
      let accepts = 0
      const page = await context.newPage()
      const pageErrors: string[] = []
      const consoleErrors: string[] = []
      page.on("pageerror", (error) => pageErrors.push(error.message))
      page.on("console", (msg) => {
        if (msg.type() === "error" && !msg.text().includes("favicon"))
          consoleErrors.push(msg.text())
      })
      try {
        await page.setViewportSize({ width: 900, height: 900 })
        await page.addInitScript(gatewayHost, {
          endpoint,
          credential,
          setup: true,
        })
        await page.exposeFunction("__EVAL_LINGER", (op: string) => {
          if (op === "accept") {
            accepts += 1
            return onAccept ?? initial
          }
          return initial
        })
        await page.addInitScript(() => {
          const internals = (
            window as unknown as {
              __TAURI_INTERNALS__?: {
                invoke: (cmd: string, args?: unknown) => Promise<unknown>
              }
            }
          ).__TAURI_INTERNALS__
          if (!internals) return
          const orig = internals.invoke.bind(internals)
          internals.invoke = (cmd: string, args?: unknown) => {
            const bridge = (
              window as unknown as { __EVAL_LINGER?: (op: string) => Promise<unknown> }
            ).__EVAL_LINGER
            if (cmd === "linger_status" && bridge) return bridge("status")
            if (cmd === "linger_accept" && bridge) return bridge("accept")
            return orig(cmd, args)
          }
        })

        await page.goto(setupUrl)
        const getStarted = page.getByRole("button", { name: "Get started", exact: true })
        await waitFor(
          () => getStarted.count(),
          (count) => count === 1,
          abort,
          "Get started button to render on welcome step",
        )
        await getStarted.click()

        const claude = page
          .getByRole("group", { name: "Agent" })
          .getByRole("button", { name: "Claude", exact: true })
        await waitFor(
          () => claude.count(),
          (count) => count === 1,
          abort,
          "Claude to be offered as ready on the agent step",
        )
        await claude.click()
        const continueBtn = page.getByRole("button", { name: "Continue", exact: true })
        await waitFor(
          () => continueBtn.count(),
          (count) => count === 1,
          abort,
          "Continue button to render on agent step",
        )
        await continueBtn.click()

        const skip = page.getByRole("button", { name: "Skip this step", exact: true })
        await waitFor(
          () => skip.count(),
          (count) => count === 1,
          abort,
          "Skip this step button to render on summon step",
        )
        await skip.click()

        const panel = page.locator("[data-linger]")
        await waitFor(
          () => panel.count(),
          (count) => count === 1,
          abort,
          "Linux linger panel to appear after skipping agent step",
        )
        const shown = await panel.getAttribute("data-linger")
        const claim = await panel.getAttribute("data-linger-claim")

        if (initial.shown === "offer" && onAccept) {
          assert.equal(shown, "offer")
          assert.equal(claim, "no")
          await page.getByRole("button", { name: "Keep it running", exact: true }).click()
          await waitFor(
            async () =>
              (await panel.count()) > 0 ? panel.getAttribute("data-linger-claim") : null,
            (val) => val === "yes",
            abort,
            "linger panel to report data-linger-claim=yes after acceptance",
          )
          assert.equal(accepts, 1)
        } else if (initial.shown === "unsupported") {
          assert.equal(shown, "unsupported")
          assert.equal(claim, "no")
          assert.equal(accepts, 0)
        }

        assert.deepEqual(pageErrors, [])
        assert.deepEqual(consoleErrors, [])
      } finally {
        await page.close()
      }
    }

    await runPhase({ shown: "offer" }, { shown: "enabled" })
    await runPhase({ shown: "unsupported" })

    assert.deepEqual(baseWindow.errors(), [])
  },
)
