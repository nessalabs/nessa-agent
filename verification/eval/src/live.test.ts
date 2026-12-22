import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { describe, test } from "node:test"
import { UndeclaredError, type Person } from "./api.ts"
import { absences, systemCapabilityEnv } from "./capabilities.ts"
import { mock, person } from "./fixtures.ts"
import { gateway } from "./gateway.ts"
import {
  advancedMode,
  openSettings,
  openSettingsTab,
  settingsPanel,
} from "./window-settings.ts"
import { offerApp } from "../desktop/pages/apps.ts"
import { browserSignedIn, principalOf } from "./person.ts"
import { startWorld, systemWorldDependencies } from "./world.ts"
import { waitFor } from "./wait.ts"
import { AGENT_MODELS } from "./agents.ts"

const absent = absences(systemCapabilityEnv())
const noGateway = absent("world.local")
const noWindow = absent("world.window.chromium")

test(
  "where CI built the gateway, the web window and the browsers, a live world is reached",
  {
    skip: process.env.NESSA_EVAL_LIVE !== "required" && "NESSA_EVAL_LIVE is not required",
  },
  () => {
    assert.equal(noGateway, undefined)
    assert.equal(noWindow, undefined)
  },
)

describe("a live world", { skip: noGateway }, () => {
  test("people the check names sign in with their own credentials; a gateway restart closes their clients and the next ask reaches the new run", async () => {
    let appAfter: Awaited<ReturnType<Person["app"]>> | undefined
    const world = await startWorld(
      {
        needs: ["world.local"],
        gateway: gateway.local(),
        people: {
          owner: person({ role: "owner" }),
          ada: person(),
          bea: person(),
        },
      },
      systemWorldDependencies(),
    )
    try {
      const ada = world.person("ada")
      assert.equal(ada.principalId, principalOf("ada"))
      assert.equal(ada.role, "member")
      assert.equal(world.person("bea").principalId, principalOf("bea"))
      const before = await ada.client()
      const session = await before.auth.session()
      assert.equal(session.principalId, principalOf("ada"))
      assert.equal(session.membershipId, ada.membershipId)
      const owner = await world.person("owner").client()
      assert.notEqual((await owner.auth.session()).principalId, session.principalId)
      assert.equal(await ada.client(), before)
      const appBefore = await world.person("owner").app()
      await world.server.restart({ env: { RUST_LOG: "warn" } })
      assert.equal(before.connectionState.status, "closed")
      assert.equal(appBefore.connectionState.status, "closed")
      appAfter = await world.person("owner").app()
      assert.notEqual(appAfter, appBefore)
      const after = await ada.client()
      assert.notEqual(after, before)
      assert.equal((await after.auth.session()).principalId, principalOf("ada"))
      const second = await world.server.run(["server"], { timeoutMs: 20_000 })
      assert.notEqual(second.status, 0)
      assert.notEqual(second.status, null)
    } finally {
      const report = await world.stop()
      assert.deepEqual(report.problems, [])
    }
    assert.equal(appAfter?.connectionState.status, "closed")
  })

  test(
    "a person's window is the gateway-served desktop window signed in as them",
    { skip: noWindow },
    async () => {
      const world = await startWorld(
        {
          needs: ["world.local", "world.window.chromium"],
          gateway: gateway.local(),
          people: { owner: person({ role: "owner" }), ada: person() },
        },
        systemWorldDependencies(),
      )
      try {
        assert.deepEqual(world.faults.processes(), ["gateway"])
        await assert.rejects(world.faults.kill("window.chromium"), /window browser/)
        const owner = await world.person("owner").window()
        assert.equal(owner.engine, "chromium")
        const status = await owner.page.evaluate(
          async () =>
            (
              await fetch("/browser/check", {
                method: "POST",
                headers: { "x-nessa-browser": "1" },
              })
            ).status,
        )
        assert.equal(status, 204)
        assert.equal(await browserSignedIn(owner.page), 204)
        assert.deepEqual(owner.errors(), [], "signing the window in leaves no page error")
        const browser = owner.page.context().browser()
        assert.ok(browser)
        const outsider = await browser.newContext()
        try {
          const page = await outsider.newPage()
          const said: string[] = []
          page.on("console", (message) => {
            if (message.type() === "error") said.push(message.text())
          })
          const blank = new URL("/", owner.page.url()).href
          await page.route(blank, (route) =>
            route.fulfill({
              contentType: "text/html",
              body: "<!doctype html><title>probe</title>",
            }),
          )
          await page.goto(blank)
          assert.equal(await browserSignedIn(page), 401)
          assert.deepEqual(
            said,
            [],
            "a sign-in probe that is refused is not a page error",
          )
        } finally {
          await outsider.close()
        }
        const stop = new AbortController()
        const limit = setTimeout(() => stop.abort(), 60_000)
        try {
          await advancedMode(owner.page, stop.signal)
          await advancedMode(owner.page, stop.signal)
          await openSettingsTab(owner.page, stop.signal, "Advanced", "Mode")
          assert.equal(
            await owner.page
              .locator(settingsPanel)
              .getByRole("switch", { name: "Advanced mode" })
              .isChecked(),
            true,
          )
        } finally {
          clearTimeout(limit)
        }
        await owner.close()
        await assert.rejects(
          world.person("ada").window(),
          (error) =>
            error instanceof UndeclaredError && error.capability === "people.window",
        )
        await assert.rejects(
          world.person("ada").app(),
          (error) =>
            error instanceof UndeclaredError && error.capability === "people.window",
        )
      } finally {
        const report = await world.stop()
        assert.deepEqual(report.problems, [])
      }
    },
  )

  test(
    "a hosted world signs in an admin and a member, survives gateway restart, and opens a non-owner window",
    { skip: noWindow },
    async () => {
      const world = await startWorld(
        {
          needs: [
            "world.hosted",
            "people.many",
            "people.window",
            "world.window.chromium",
          ],
          gateway: gateway.hosted(),
          people: {
            owner: person({ role: "owner" }),
            ada: person({ role: "admin" }),
            bea: person({ role: "member" }),
          },
        },
        systemWorldDependencies(),
      )
      try {
        const ada = world.person("ada")
        assert.match(ada.principalId, /^pe_/)
        assert.equal(ada.role, "admin")
        const bea = world.person("bea")
        assert.match(bea.principalId, /^pe_/)
        assert.notEqual(ada.principalId, bea.principalId)

        const adaApp = await ada.app()
        assert.equal((await adaApp.auth.session()).principalId, ada.principalId)

        const adaWindow = await ada.window("chromium")
        try {
          assert.equal(await browserSignedIn(adaWindow.page), 204)
          assert.deepEqual(adaWindow.errors(), [])
        } finally {
          await adaWindow.close()
        }

        await world.server.restart({ env: { RUST_LOG: "warn" } })
        const afterRestart = await ada.client()
        assert.equal((await afterRestart.auth.session()).principalId, ada.principalId)
      } finally {
        const report = await world.stop()
        assert.deepEqual(report.problems, [])
      }
    },
  )
  test(
    "a chat the owner starts through the app shows in the owner's window; one started with the owner credential does not",
    { skip: noWindow },
    async () => {
      const world = await startWorld(
        {
          needs: ["world.local", "agent.mock", "world.window.chromium"],
          gateway: gateway.local(),
          agents: { codex: { kind: "codex", native: false } },
        },
        systemWorldDependencies(),
      )
      try {
        const owner = world.person("owner")
        const app = await owner.app()
        assert.equal(await owner.app(), app)
        const admin = await owner.client()
        assert.notEqual(
          (await app.auth.session()).principalId,
          (await admin.auth.session()).principalId,
        )
        const shown = await app.conversation.create({ agent: "codex" })
        await app.conversation.submit(
          app.conversation.prepare(shown.conversationId, "from the app"),
        )
        const hidden = await admin.conversation.create({ agent: "codex" })
        await admin.conversation.submit(
          admin.conversation.prepare(hidden.conversationId, "from the credential"),
        )
        const window = await owner.window()
        await window.page.getByText("from the app").first().waitFor({ timeout: 30_000 })
        assert.equal(await window.page.getByText("from the credential").count(), 0)
      } finally {
        const report = await world.stop()
        assert.deepEqual(report.problems, [])
      }
    },
  )
  test("a world's mock agent plays the turn a check queued, records its frames, and a second connection of the owner is its own", async () => {
    const world = await startWorld(
      {
        needs: ["world.local", "agent.mock"],
        gateway: gateway.local(),
        agents: { codex: { kind: "codex", native: false } },
      },
      systemWorldDependencies(),
    )
    try {
      const owner = world.person("owner")
      const client = await owner.client()
      const second = await owner.connect()
      assert.notEqual(second, client)
      const agent = world.agent("codex")
      await agent.queueTurn({
        steps: [{ do: "text", chunks: ["queued ", "reply"] }, { do: "end" }],
      })
      await assert.rejects(agent.queueTurn({ steps: [] }), /has not played/)
      const created = await client.conversation.create({ agent: "codex" })
      const prepared = client.conversation.prepare(created.conversationId, "hello")
      await client.conversation.submit(prepared)
      const deadline = Date.now() + 60_000
      let said = ""
      while (Date.now() < deadline) {
        const view = await second.conversation.read(created.conversationId)
        said = JSON.stringify(view.messages)
        if (said.includes("queued reply")) break
        await new Promise((resolve) => setTimeout(resolve, 200))
      }
      assert.match(said, /queued reply/)
      const config = JSON.parse(
        readFileSync(join(world.gateway?.namespace ?? "", "config.json"), "utf8"),
      )
      assert.ok(Object.hasOwn(config.agents.runtimes, "codex"))
      const frames = await agent.frames()
      assert.ok(frames.some((frame) => frame.direction === "received"))
      assert.ok(frames.some((frame) => frame.direction === "sent"))
      await agent.queueTurn({ steps: [{ do: "end" }] })
      await assert.rejects(agent.holdTool("Read"), /did not declare agent\.hold/)
    } finally {
      const report = await world.stop()
      assert.deepEqual(report.problems, [])
    }
  })
  test("a world's claude agent is mock-claude as the gateway's claude runtime, running the model the gateway launched it with", async () => {
    const world = await startWorld(
      {
        needs: ["world.local", "agent.mock", "agent.mock.claude"],
        gateway: gateway.local(),
        agents: { claude: { kind: "claude", native: false } },
      },
      systemWorldDependencies(),
    )
    try {
      const client = await world.person("owner").client()
      const agent = world.agent("claude")
      await agent.queueTurn({
        steps: [{ do: "text", chunks: ["claude ", "reply"] }, { do: "end" }],
      })
      const created = await client.conversation.create({ agent: "claude" })
      await client.conversation.submit(
        client.conversation.prepare(created.conversationId, "hello"),
      )
      const said = await waitFor(
        async () =>
          JSON.stringify(
            (await client.conversation.read(created.conversationId)).messages,
          ),
        (text) => text.includes("claude reply"),
        AbortSignal.timeout(60_000),
        "the claude reply",
      )
      assert.match(said, /claude reply/)
      const frames = JSON.stringify(await agent.frames())
      assert.match(
        frames,
        new RegExp(
          `"id":"model","name":"Model"[^}]*"currentValue":"${AGENT_MODELS.claude}"`,
        ),
      )
    } finally {
      const report = await world.stop()
      assert.deepEqual(report.problems, [])
    }
  })
  test("a world's opencode agent is mock-opencode as the gateway's opencode runtime, configured to the requested model and plan mode", async () => {
    const world = await startWorld(
      {
        needs: ["world.local", "agent.mock", "agent.mock.opencode"],
        gateway: gateway.local(),
        agents: { opencode: { kind: "opencode", native: false } },
      },
      systemWorldDependencies(),
    )
    try {
      const client = await world.person("owner").client()
      const agent = world.agent("opencode")
      await agent.queueTurn({
        steps: [{ do: "text", chunks: ["opencode ", "reply"] }, { do: "end" }],
      })
      const created = await client.conversation.create({ agent: "opencode" })
      await client.conversation.submit(
        client.conversation.prepare(created.conversationId, "hello"),
      )
      const said = await waitFor(
        async () =>
          JSON.stringify(
            (await client.conversation.read(created.conversationId)).messages,
          ),
        (text) => text.includes("opencode reply"),
        AbortSignal.timeout(60_000),
        "the opencode reply",
      )
      assert.match(said, /opencode reply/)
      const frames = JSON.stringify(await agent.frames())
      assert.match(
        frames,
        new RegExp(`"configId":"model","value":"${AGENT_MODELS.opencode}"`),
      )
      assert.match(frames, /"configId":"mode","value":"plan"/)
    } finally {
      const report = await world.stop()
      assert.deepEqual(report.problems, [])
    }
  })
  test("a world's kiro agent is mock-kiro as the gateway's kiro runtime, configured to the requested Kiro agent mode", async () => {
    const world = await startWorld(
      {
        needs: ["world.local", "agent.mock", "agent.mock.kiro"],
        gateway: gateway.local(),
        agents: { kiro: { kind: "kiro", native: false } },
      },
      systemWorldDependencies(),
    )
    try {
      const client = await world.person("owner").client()
      const agent = world.agent("kiro")
      await agent.queueTurn({
        steps: [{ do: "text", chunks: ["kiro ", "reply"] }, { do: "end" }],
      })
      const created = await client.conversation.create({ agent: "kiro" })
      await client.conversation.submit(
        client.conversation.prepare(created.conversationId, "hello"),
      )
      const said = await waitFor(
        async () =>
          JSON.stringify(
            (await client.conversation.read(created.conversationId)).messages,
          ),
        (text) => text.includes("kiro reply"),
        AbortSignal.timeout(60_000),
        "the kiro reply",
      )
      assert.match(said, /kiro reply/)
      const frames = JSON.stringify(await agent.frames())
      assert.match(
        frames,
        new RegExp(`"method":"session/set_mode"[^}]*"modeId":"${AGENT_MODELS.kiro}"`),
      )
    } finally {
      const report = await world.stop()
      assert.deepEqual(report.problems, [])
    }
  })

  test(
    "a window under the desktop host installs an app through its setup sheet; the served window and an undeclared host cannot",
    { skip: noWindow },
    async () => {
      const plain = await startWorld(
        {
          needs: ["world.local", "world.window.chromium"],
          gateway: gateway.local(),
        },
        systemWorldDependencies(),
      )
      try {
        await assert.rejects(
          plain.person("owner").window("chromium", { host: "desktop" }),
          (error) =>
            error instanceof UndeclaredError && error.capability === "world.window.host",
        )
      } finally {
        const report = await plain.stop()
        assert.deepEqual(report.problems, [])
      }
      const world = await startWorld(
        {
          needs: [
            "world.local",
            "world.window.chromium",
            "world.window.host",
            "agent.mock",
          ],
          gateway: gateway.local(),
          agents: { codex: mock.codex() },
        },
        systemWorldDependencies(),
      )
      const stop = new AbortController()
      const limit = setTimeout(() => stop.abort(), 120_000)
      try {
        const owner = world.person("owner")
        const offered = await offerApp(await owner.client(), "hosted-app")
        const card = `[data-plugin="catalogue:hosted-app:${offered}"]`
        const served = await owner.window("chromium")
        assert.equal(served.host, undefined)
        await openSettings(served.page, stop.signal, "Plugins")
        await served.page.locator(card).waitFor()
        assert.equal(await served.page.locator("[data-plugin-add]").count(), 0)
        await served.close()

        const hosted = await owner.window("chromium", { host: "desktop" })
        const host = hosted.host
        assert.ok(host)
        await openSettings(hosted.page, stop.signal, "Plugins")
        await hosted.page.locator(`${card} [data-plugin-add]`).click()
        await hosted.page
          .locator('[data-setup-sheet="hosted-app"] [data-setup-accept]')
          .click()
        const asked = await waitFor(
          () => host.asked(),
          (seen) => seen.appPlaced.some((each) => each.appId === "hosted-app"),
          stop.signal,
          "the host to place the installed app's launcher",
        )
        assert.deepEqual(
          asked.appConfirms.map((each) => each.appId),
          ["hosted-app"],
        )
        assert.equal(
          asked.appPlaced.find((each) => each.appId === "hosted-app")?.digest,
          asked.appConfirms[0].digest,
        )
        const installed = (await (await owner.client()).apps.installed()).map(
          (app) => app.appId,
        )
        assert.deepEqual(installed, ["hosted-app"])
        assert.deepEqual(hosted.errors(), [])
      } finally {
        clearTimeout(limit)
        const report = await world.stop()
        assert.deepEqual(report.problems, [])
      }
    },
  )
})
