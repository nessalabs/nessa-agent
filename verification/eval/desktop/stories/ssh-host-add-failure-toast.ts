import assert from "node:assert/strict"
import {
  advancedMode,
  gateway,
  mock,
  openSettingsTab,
  story,
  waitFor,
} from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const ROW = '[data-ssh-host="devbox"]'
const ADD = `${ROW} [data-ssh-host-action="add"]`
const TOAST = "[data-toasts] [data-toast]"
const CLOSE = '[data-toast-action="close"]'
const COPY = '[data-toast-action="copy"]'

export default story(
  {
    rule: "TOAST-003",
    scenario: "ssh-host-add-refused-raises-a-toast",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()
    const adds: string[] = []
    let refuse = true

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      desktopHost: true,
      methods: [
        "gateway.getHealth",
        "connection.get",
        "window.publish",
        "sessions.followList",
        "follows.stop",
        "projects.list",
        "mcpServers.list",
        "terminals.list",
        "agents.listDetails",
        "agents.list",
        "voice.getStatus",
        "shares.listReceived",
        "shares.getCandidates",
        "organization.getLink",
        "budgets.list",
        "credentials.list",
        "remoteGateways.list",
      ],
      beforeGoto: async (page) => {
        await page.exposeFunction(
          "__NESSA_SSH_HOST",
          (command: string, args: Record<string, unknown>) => {
            if (command === "ssh_forwards_hold") return []
            if (command === "ssh_host_run" && args?.action === "add") {
              adds.push(String(args.alias))
              if (!refuse) return { ok: true, operation: "add", host: String(args.alias) }
              return {
                ok: false,
                operation: "add",
                host: "devbox",
                refusal: "ssh_failed",
                detail: "ssh: connect to host devbox port 22: Connection refused",
              }
            }
            if (command === "ssh_host_run")
              return {
                ok: true,
                operation: String(args?.action ?? "list"),
                host: "",
                hosts: [{ name: "devbox" }],
              }
            return null
          },
        )
      },
      handle: (method) => {
        if (method === "remoteGateways.list") return { ok: true, payload: { items: [] } }
        return undefined
      },
    })

    try {
      const { page } = scripted
      await waitFor(
        () => page.locator("[data-workspace]").count(),
        (count) => count > 0,
        abort,
        "workspace to mount",
      )
      await advancedMode(page, abort)
      await openSettingsTab(page, abort, "Connections", "Gateways")
      await waitFor(
        () => page.locator(ADD).count(),
        (count) => count === 1,
        abort,
        "devbox to be listed with an Add action",
      )
      assert.equal(await page.locator(TOAST).count(), 0)

      await page.locator(ADD).click()
      const toast = page.locator(TOAST)
      await waitFor(
        () => toast.count(),
        (count) => count === 1,
        abort,
        "a refused add to raise one failure toast",
      )
      assert.deepEqual(adds, ["devbox"])
      const opacity = (selector: string) =>
        page
          .locator(`${TOAST} ${selector}`)
          .evaluate((element) => getComputedStyle(element).opacity)
      await waitFor(
        async () => [await opacity(CLOSE), await opacity(COPY)].join(" "),
        (shown) => shown === "0 0",
        abort,
        "a toast at rest to show only its mark and words",
      )
      const said = (await toast.innerText()).replace(/\s+/g, " ")
      assert.match(said, /Couldn’t add devbox/)
      assert.match(said, /Could not reach it\./)
      assert.doesNotMatch(said, /Connection refused/)
      const row = (await page.locator(ROW).innerText()).replace(/\s+/g, " ")
      assert.doesNotMatch(row, /Could not reach it|Connection refused|Last try/)

      const box = await toast.boundingBox()
      const view = page.viewportSize()
      assert.ok(box && view, "the toast and the window have a size")
      assert.ok(view.width - (box.x + box.width) < 48, "the toast sits at the right edge")
      assert.ok(view.height - (box.y + box.height) < 48, "the toast sits at the bottom")

      await page.locator(ADD).click()
      await waitFor(
        () => toast.innerText(),
        (text) => /×2/.test(text),
        abort,
        "the same failure again to fold into the one toast and count it",
      )
      assert.equal(await toast.count(), 1)

      await toast.hover()
      await waitFor(
        async () => [await opacity(CLOSE), await opacity(COPY)].join(" "),
        (shown) => shown === "1 1",
        abort,
        "pointing at the toast to show copy and the close badge",
      )
      const copy = await page.locator(`${TOAST} ${COPY}`).boundingBox()
      assert.ok(copy, "copy has a size")
      const hit = await page.evaluate(
        ([x, y]) =>
          document
            .elementFromPoint(x, y)
            ?.closest("[data-toast-action]")
            ?.getAttribute("data-toast-action"),
        [copy.x + copy.width / 2, copy.y + copy.height / 2],
      )
      assert.equal(hit, "copy", "nothing covers the copy button")
      await page.locator(`${TOAST} ${CLOSE}`).click()
      await waitFor(
        () => toast.count(),
        (count) => count === 0,
        abort,
        "the close badge to close the toast",
      )

      await page.locator(ADD).click()
      await waitFor(
        () => toast.count(),
        (count) => count === 1,
        abort,
        "another refused add to raise the toast again",
      )
      refuse = false
      await page.locator(ADD).click()
      await waitFor(
        () => toast.count(),
        (count) => count === 0,
        abort,
        "an add that goes through to close the toast its refusal raised",
      )

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
