import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const SETTINGS = ".settings"
const SETTINGS_CATEGORY = ".settings-nav-item"
const RESUME_ROW = '[data-setting="terminal-resume"]'
const RESUME_SWITCH = `${RESUME_ROW} [role="switch"]`
const PROGRAM_INPUT = "[data-terminal-resume-program]"
const ADD_BUTTON = "[data-terminal-resume-add-button]"

const TERM_ALLOWED = "t_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
const TERM_REFUSED = "t_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"

type ResumeRule = {
  program: string
  folder?: string
  args?: string
  action: "allow" | "never"
}

export default story(
  {
    rule: "TERMRESUME-001",
    scenario: "terminal-resume-settings-rule-kept-programs-and-disable",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    const state: {
      enabled: boolean
      rules: ResumeRule[]
      saved: Array<{
        terminalId: string
        title: string
        command: string
        savedAtMs: number
        open: boolean
      }>
    } = {
      enabled: false,
      rules: [],
      saved: [
        {
          terminalId: TERM_ALLOWED,
          title: "resume-probe.sh",
          command: "resume-probe.sh resumed eval",
          savedAtMs: 1_000,
          open: true,
        },
        {
          terminalId: TERM_REFUSED,
          title: "other-probe.sh",
          command: "other-probe.sh resumed eval-other",
          savedAtMs: 1_100,
          open: true,
        },
      ],
    }

    const resumePayload = () => ({
      settings: {
        enabled: state.enabled,
        rules: state.rules,
      },
      saved: state.enabled
        ? state.saved.map((entry) => ({
            ...entry,
            comesBack: state.rules.some(
              (rule) => rule.action === "allow" && entry.title === rule.program,
            ),
          }))
        : [],
      more: false,
    })

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      methods: [
        "server.health",
        "auth.session",
        "workspace.publish",
        "conversation.subscribeList",
        "conversation.unsubscribe",
        "channel.list",
        "mcpServers.list",
        "terminal.list",
        "terminal.resumeSettings",
        "terminal.setResumeSettings",
        "terminal.forgetSaved",
        "agents.describe",
        "agents.list",
        "voice.status",
        "share.received",
        "share.candidates",
        "org.linkStatus",
        "budget.list",
        "credential.list",
      ],
      handle: (method, params) => {
        if (method === "terminal.resumeSettings") {
          return { ok: true, payload: resumePayload() }
        }
        if (method === "terminal.setResumeSettings") {
          state.enabled = Boolean(params.enabled)
          if (Array.isArray(params.rules)) {
            state.rules = params.rules as ResumeRule[]
          }
          if (!state.enabled) {
            state.saved = []
          }
          return { ok: true, payload: resumePayload() }
        }
        if (method === "terminal.forgetSaved") {
          const id = String(params.terminalId ?? "")
          state.saved = state.saved.filter((entry) => entry.terminalId !== id)
          return { ok: true, payload: resumePayload() }
        }
        return undefined
      },
    })

    try {
      const { page } = scripted
      await waitFor(
        () => page.locator("[data-workspace]").count(),
        (count) => count > 0,
        abort,
        "workspace to mount before opening Terminal settings",
      )
      await page.keyboard.press("ControlOrMeta+,")
      await waitFor(
        () => page.locator(SETTINGS).isVisible(),
        (visible) => visible,
        abort,
        "Settings dialog to open",
      )
      await page.locator(SETTINGS_CATEGORY, { hasText: "Terminal" }).click()

      const toggle = page.locator(RESUME_SWITCH)
      await waitFor(
        () => toggle.count(),
        (count) => count === 1,
        abort,
        "terminal-resume switch to appear",
      )
      assert.equal(await toggle.getAttribute("aria-checked"), "false")

      await toggle.click()
      await waitFor(
        async () =>
          (await toggle.count()) > 0 ? toggle.getAttribute("aria-checked") : null,
        (checked) => checked === "true",
        abort,
        "terminal-resume switch to turn on",
      )
      assert.equal(state.enabled, true)

      await page.locator(PROGRAM_INPUT).fill("resume-probe.sh")
      await page.locator(ADD_BUTTON).click()
      await waitFor(
        () => page.locator('[data-terminal-resume-rule="resume-probe.sh"]').count(),
        (count) => count === 1,
        abort,
        "added allow rule to appear in Settings",
      )

      const allowedRow = page.locator(`[data-terminal-resume-kept="${TERM_ALLOWED}"]`)
      const refusedRow = page.locator(`[data-terminal-resume-kept="${TERM_REFUSED}"]`)
      await waitFor(
        async () =>
          (await allowedRow.count()) === 1 &&
          (await allowedRow.getAttribute("data-terminal-resume-comes-back")) === "true",
        (ok) => ok,
        abort,
        "allowed terminal to report comesBack=true",
      )
      await waitFor(
        async () =>
          (await refusedRow.count()) === 1 &&
          (await refusedRow.getAttribute("data-terminal-resume-comes-back")) === "false",
        (ok) => ok,
        abort,
        "disallowed terminal to report comesBack=false",
      )

      await toggle.click()
      await waitFor(
        async () =>
          (await toggle.count()) > 0 &&
          (await toggle.getAttribute("aria-checked")) === "false",
        (off) => off,
        abort,
        "terminal-resume switch to turn off and forget kept programs",
      )
      assert.equal(state.enabled, false)
      assert.equal(state.saved.length, 0)

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
