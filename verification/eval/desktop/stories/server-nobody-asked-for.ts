import assert from "node:assert/strict"
import { mkdtempSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { basename, join } from "node:path"
import { freePort } from "../../src/gateway-env.ts"
import { advancedMode, gateway, mock, story } from "../../src/index.ts"
import { systemProcesses } from "../../src/process.ts"
import { runTurn } from "../artifacts.ts"
import { projectChatInWindow } from "../linked-pages.ts"

const serverOn = (port: number) =>
  `require("node:http").createServer((_, to) => to.end("the docs")).listen(${port}, "127.0.0.1", () => console.log("ready"))`

export default story(
  {
    rule: "FOUNDSERVER-011",
    scenario: "found-opened-gone",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const codex = world.agent("codex")
    const { page, errors } = await people.owner.window("chromium", { host: "desktop" })
    await page.setViewportSize({ width: 1280, height: 860 })
    await advancedMode(page, abort)
    await projectChatInWindow(page, owner, codex, "In the app.", abort)
    const { items } = await owner.sessions.list({})
    assert.equal(items.length, 1, "the one chat")
    const sessionId = items[0]!.sessionId

    const notes = mkdtempSync(join(tmpdir(), "nessa-eval-found-"))
    const says = join(notes, "folder")
    const asks = [{ do: "run", script: `pwd -P > '${says}'` }]
    await runTurn(owner, codex, sessionId, "Where are you?", asks, "Here.", abort)
    const folder = readFileSync(says, "utf8").trim()
    rmSync(notes, { recursive: true })
    const beside = page.locator('[data-companion="/services"]')
    assert.equal(await beside.count(), 0, "no server runs yet")

    const port = await freePort()
    const processes = systemProcesses()
    let ready = () => {}
    const listens = new Promise<void>((resolve) => (ready = resolve))
    const server = processes.spawn({
      command: process.execPath,
      args: ["-e", serverOn(port)],
      env: {},
      cwd: folder,
      tag: "found-server",
      onStdout: ready,
    })
    try {
      const isUp = await Promise.race([
        listens.then(() => true),
        server.exited.then(() => false),
      ])
      assert.ok(isUp, `the server did not start:\n${server.output()}`)
      await runTurn(owner, codex, sessionId, "Thanks.", [], "Any time.", abort)
      await beside.click()
      const big = page.locator('[data-companion-view="services"]')
      const program = basename(process.execPath)
      await big.getByRole("heading", { name: "Other servers in this folder" }).waitFor()
      const row = big.locator(`[data-found="${port}"]`)
      await row.getByText("In this chat’s folder").waitFor()
      await row
        .getByRole("link", { name: `Open ${program} at localhost:${port}` })
        .click()
      await page.locator(`[data-live-page="http://localhost:${port}/"]`).waitFor()
      await page.keyboard.press("Escape")

      processes.signalGroup(server.pid, "SIGTERM")
      await server.exited
      await big.getByText("No services", { exact: true }).waitFor()
      assert.equal(await row.count(), 0)
      await beside.waitFor({ state: "detached" })
    } finally {
      processes.signalGroup(server.pid, "SIGKILL")
    }
    assert.deepEqual(errors(), [])
  },
)
