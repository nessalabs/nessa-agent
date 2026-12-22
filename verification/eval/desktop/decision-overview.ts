import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { Page } from "playwright"
import type { CheckContext } from "../src/index.ts"
import { chat } from "../turns/pages/chat.ts"
import { STEP_MS, waitForTurn } from "../turns/turns.ts"

const ASK = {
  question: "Ship the payments release on Friday?",
  summary: "Changes are ready but Friday deploys have less coverage.",
  background: "Tests are green on main.",
  choices: [
    {
      label: "Ship Friday",
      consequence: "Customers get the fix before the weekend.",
      effort: "small",
      undo: "easy",
    },
    {
      label: "Monday instead",
      consequence: "Full team is awake if anything needs a rollback.",
      effort: "small",
      undo: "easy",
    },
  ],
  recommended: 0,
  reason: "Customers get the fix two days sooner.",
}

interface A11yAuditResult {
  readonly unnamed: readonly string[]
  readonly smallTargets: readonly string[]
  readonly lowContrast: readonly string[]
  readonly docOverflowPx: number
  readonly rootOverflowPx: number
}

async function auditRegionA11y(page: Page, selector: string): Promise<A11yAuditResult> {
  return page.evaluate((targetSelector) => {
    const root = document.querySelector<HTMLElement>(targetSelector)
    if (!root) {
      return {
        unnamed: [`missing ${targetSelector}`],
        smallTargets: [],
        lowContrast: [],
        docOverflowPx: 0,
        rootOverflowPx: 0,
      }
    }

    const canvas = document.createElement("canvas")
    canvas.width = 1
    canvas.height = 1
    const ctx = canvas.getContext("2d", { willReadFrequently: true })

    const parseColor = (raw: string): [number, number, number, number] | null => {
      const match = raw.match(
        /rgba?\(\s*([\d.]+)\s*,\s*([\d.]+)\s*,\s*([\d.]+)(?:\s*,\s*([\d.]+))?\s*\)/,
      )
      if (match) {
        return [
          Number(match[1]),
          Number(match[2]),
          Number(match[3]),
          match[4] === undefined ? 1 : Number(match[4]),
        ]
      }
      if (!ctx || !raw || raw === "transparent") return null
      ctx.clearRect(0, 0, 1, 1)
      ctx.fillStyle = "rgba(0, 0, 0, 0)"
      ctx.fillStyle = raw
      ctx.fillRect(0, 0, 1, 1)
      const data = ctx.getImageData(0, 0, 1, 1).data
      return [data[0], data[1], data[2], data[3] / 255]
    }

    const blend = (
      fg: [number, number, number, number],
      bg: [number, number, number],
    ): [number, number, number] => {
      const a = fg[3]
      return [
        fg[0] * a + bg[0] * (1 - a),
        fg[1] * a + bg[1] * (1 - a),
        fg[2] * a + bg[2] * (1 - a),
      ]
    }

    const effectiveBg = (element: HTMLElement): [number, number, number] => {
      const layers: [number, number, number, number][] = []
      let current: HTMLElement | null = element
      while (current) {
        const bg = parseColor(getComputedStyle(current).backgroundColor)
        if (bg && bg[3] > 0) layers.push(bg)
        current = current.parentElement
      }
      let color: [number, number, number] = [255, 255, 255]
      for (let i = layers.length - 1; i >= 0; i -= 1) {
        color = blend(layers[i], color)
      }
      return color
    }

    const luminance = ([r, g, b]: [number, number, number]): number => {
      const channel = (c: number) => {
        const s = c / 255
        return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4
      }
      return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
    }

    const contrastRatio = (
      a: [number, number, number],
      b: [number, number, number],
    ): number => {
      const l1 = luminance(a)
      const l2 = luminance(b)
      const lighter = Math.max(l1, l2)
      const darker = Math.min(l1, l2)
      return (lighter + 0.05) / (darker + 0.05)
    }

    const isDisabled = (element: HTMLElement): boolean =>
      element.matches(":disabled") ||
      element.getAttribute("aria-disabled") === "true" ||
      element.closest(':disabled, [aria-disabled="true"]') !== null

    const unnamed: string[] = []
    const smallTargets: string[] = []
    const controls = Array.from(
      root.querySelectorAll<HTMLElement>(
        'button, input, select, textarea, a[href], [role="button"], [role="switch"], [role="option"]',
      ),
    )
    const visibleControls: { el: HTMLElement; rect: DOMRect; label: string }[] = []
    for (const control of controls) {
      const rect = control.getBoundingClientRect()
      if (rect.width === 0 && rect.height === 0) continue
      const style = getComputedStyle(control)
      if (style.visibility === "hidden" || style.display === "none") continue
      const ariaLabel = control.getAttribute("aria-label")?.trim()
      const labelledBy = control
        .getAttribute("aria-labelledby")
        ?.split(/\s+/)
        .map((id) => document.getElementById(id)?.textContent?.trim() ?? "")
        .join(" ")
        .trim()
      const text = control.textContent?.trim()
      const title = control.getAttribute("title")?.trim()
      const placeholder = control.getAttribute("placeholder")?.trim()
      const label = ariaLabel || labelledBy || text || title || placeholder || ""
      if (!label) {
        unnamed.push(control.outerHTML.slice(0, 120))
      }
      visibleControls.push({ el: control, rect, label: label || control.tagName })
    }
    for (const { el, rect, label } of visibleControls) {
      if (isDisabled(el)) continue
      if (rect.width >= 24 - 0.5 && rect.height >= 24 - 0.5) continue
      if (el.getAttribute("role") === "switch") {
        const cx = rect.left + rect.width / 2
        const cy = rect.top + rect.height / 2
        const overlapsOther = visibleControls.some(({ el: other, rect: otherRect }) => {
          if (other === el) return false
          const dx = Math.max(otherRect.left - cx, 0, cx - otherRect.right)
          const dy = Math.max(otherRect.top - cy, 0, cy - otherRect.bottom)
          return Math.hypot(dx, dy) < 12
        })
        if (!overlapsOther) continue
      }
      smallTargets.push(`${label}: ${rect.width.toFixed(1)}x${rect.height.toFixed(1)}`)
    }

    const lowContrast: string[] = []
    const textNodes = Array.from(
      root.querySelectorAll<HTMLElement>(
        'h3, h4, p, td, th, button, input, .decisions-overview-tile, [data-slot="stat-caption"], [data-slot="stat-value"], [data-slot="settings-row-label"], [data-slot="settings-row-detail"], [data-slot="settings-group-footnote"], .decisions-overview-faint, .decisions-overview-tag, [data-decisions-day-shown], [data-decisions-recent] li, [data-decisions-recent] span',
      ),
    )
    for (const node of textNodes) {
      if (isDisabled(node)) continue
      const rect = node.getBoundingClientRect()
      if (rect.width === 0 || rect.height === 0) continue
      const style = getComputedStyle(node)
      if (style.visibility === "hidden" || style.display === "none") continue
      const text =
        node instanceof HTMLInputElement
          ? node.value.trim()
          : (node.textContent?.trim() ?? "")
      if (!text) continue
      const fg = parseColor(style.color)
      if (!fg) continue
      const bg = effectiveBg(node)
      const blendedFg = blend(fg, bg)
      const ratio = contrastRatio(blendedFg, bg)
      const fontSize = Number.parseFloat(style.fontSize)
      const fontWeight = Number.parseInt(style.fontWeight, 10) || 400
      const large = fontSize >= 24 || (fontSize >= 18.66 && fontWeight >= 700)
      const minimum = large ? 3.0 : 4.5
      if (ratio < minimum) {
        lowContrast.push(
          `${node.tagName}.${node.className} "${text.slice(0, 32)}": ${ratio.toFixed(2)}:1 (< ${minimum}:1)`,
        )
      }
    }

    const docOverflowPx = Math.max(
      0,
      document.documentElement.scrollWidth - document.documentElement.clientWidth,
    )
    const rootOverflowPx = Math.max(0, root.scrollWidth - root.clientWidth)
    return { unnamed, smallTargets, lowContrast, docOverflowPx, rootOverflowPx }
  }, selector)
}

function assertCleanA11y(audit: A11yAuditResult, label: string) {
  assert.deepEqual(audit.unnamed, [], `${label} unnamed controls`)
  assert.deepEqual(audit.smallTargets, [], `${label} small targets`)
  assert.deepEqual(audit.lowContrast, [], `${label} low contrast`)
  assert.equal(audit.docOverflowPx, 0, `${label} document horizontal overflow`)
  assert.ok(
    audit.rootOverflowPx <= 2,
    `${label} root horizontal overflow ${audit.rootOverflowPx}px`,
  )
}

export async function runDecisionOverviewStory(
  browser: "chromium" | "webkit",
  { world, people, abort }: CheckContext,
) {
  const client = await people.owner.app()
  const codex = world.agent("codex")
  const catalog = await client.agents.list()
  const codexAgent = catalog.agents.find((each) => each.agent === "codex")
  const model =
    codexAgent?.defaultModel ?? codexAgent?.models[0]?.modelId ?? "gpt-6-astra"
  const createdChannel = await client.channels.create({
    requestId: `payments-${browser}-${randomUUID()}`,
    name: "payments",
    agent: "codex",
    model,
    coordinator: false,
  })
  const created = await client.conversation.create({
    conversationId: randomUUID(),
    requestId: randomUUID(),
    agent: "codex",
    channelId: createdChannel.channelId,
  })
  const conversationId = created.conversationId
  await codex.queueTurn({
    steps: [{ do: "text", chunks: ["Seed reply."] }, { do: "end" }],
  })
  await client.conversation.submit(
    client.conversation.prepare(conversationId, "chat asking about Friday release"),
  )
  await waitForTurn(
    client,
    conversationId,
    new Set(),
    "chat asking about Friday release",
    abort,
    "seed turn to complete",
  )

  await codex.queueTurn({
    steps: [
      {
        do: "tool",
        title: "Ask owner for a decision",
        call: { server: "nessa-agents", tool: "ask_owner", arguments: ASK },
        save: "asked",
      },
      { do: "text", chunks: ["Waiting on your decision."] },
      { do: "end" },
    ],
  })
  const before = new Set(
    (await client.conversation.read(conversationId)).messages.map(
      (each) => each.executionId,
    ),
  )
  const prompt = "ask about Friday release"
  await client.conversation.submit(client.conversation.prepare(conversationId, prompt))
  const { view: asked } = await waitForTurn(
    client,
    conversationId,
    before,
    prompt,
    abort,
    "ask_owner turn to complete",
  )

  const ask = (await client.conversation.list({})).conversations.find(
    (each) => each.conversationId === conversationId,
  )?.ask
  assert.ok(ask, "conversation row carries the ask")

  const window = await people.owner.window(browser, { host: "desktop" })
  try {
    await window.page.setViewportSize({ width: 1280, height: 800 })
    const entry = window.page.locator(".decisions-entry")
    await entry.waitFor({ state: "visible", timeout: STEP_MS })
    await entry.click({ timeout: STEP_MS })

    const view = window.page.locator(chat.decisionsView)
    const decidePage = view.locator(`[data-decisions-decide="${ask.askId}"]`)
    await decidePage.waitFor({ state: "visible", timeout: STEP_MS })

    await codex.queueTurn({
      steps: [{ do: "text", chunks: ["Holding until Monday."] }, { do: "end" }],
    })
    await decidePage
      .locator('[data-decisions-choice="Monday instead"]')
      .click({ timeout: STEP_MS })
    await decidePage.locator("[data-decisions-send]").click({ timeout: STEP_MS })

    const seen = new Set(asked.messages.map((each) => each.executionId))
    await waitForTurn(
      client,
      conversationId,
      seen,
      "Monday instead",
      abort,
      "answer turn to complete",
    )

    const whyPrompt = view.locator('[data-decisions-reason-step="why"]')
    const whyInput = view.locator("[data-decisions-why]")
    await whyInput.waitFor({ state: "visible", timeout: STEP_MS })
    await whyInput.fill("Nobody watches Friday releases")

    assertCleanA11y(
      await auditRegionA11y(window.page, '[data-decisions-reason-step="why"]'),
      `why 1280px (${browser})`,
    )
    await window.page.setViewportSize({ width: 320, height: 700 })
    await whyPrompt.waitFor({ state: "visible", timeout: STEP_MS })
    assertCleanA11y(
      await auditRegionA11y(window.page, '[data-decisions-reason-step="why"]'),
      `why 320px (${browser})`,
    )
    await window.page.setViewportSize({ width: 1280, height: 800 })
    await whyPrompt.waitFor({ state: "visible", timeout: STEP_MS })

    await view.locator("[data-decisions-why-save]").click({ timeout: STEP_MS })
    const offer = view.locator('[data-decisions-reason-step="offer"]')
    await offer.waitFor({ state: "visible", timeout: STEP_MS })
    await view.locator("[data-decisions-just-once]").click({ timeout: STEP_MS })
    await view
      .locator("[data-decisions-reason-saved]")
      .waitFor({ state: "visible", timeout: STEP_MS })

    const overviewTab = view.locator('[data-decisions-place="overview"]')
    await overviewTab.click({ timeout: STEP_MS })

    const overview = view.locator('[data-decisions-overview="all"]')
    await overview.waitFor({ state: "visible", timeout: STEP_MS })

    const tilesText = await overview.locator("[data-decisions-tiles]").innerText()
    assert.match(tilesText, /1 by you/)
    assert.match(tilesText, /100%/)

    const bars = overview.locator("[data-decisions-day]")
    assert.equal(await bars.count(), 14)
    const lastBar = bars.nth(13)
    await lastBar.focus()
    await window.page.keyboard.press("ArrowLeft")
    assert.equal(await bars.nth(12).getAttribute("aria-pressed"), "true")
    await window.page.keyboard.press("Home")
    assert.equal(await bars.nth(0).getAttribute("aria-pressed"), "true")
    await window.page.keyboard.press("End")
    assert.equal(await bars.nth(13).getAttribute("aria-pressed"), "true")

    assertCleanA11y(
      await auditRegionA11y(window.page, "[data-decisions-overview]"),
      `overview 1280px (${browser})`,
    )

    const projectBtn = overview.locator("[data-decisions-project-button]")
    await projectBtn.focus()
    await window.page.keyboard.press("Enter")
    await overview
      .locator('[data-decisions-project-filter="open"]')
      .waitFor({ state: "visible", timeout: STEP_MS })
    await window.page.keyboard.press("Escape")
    await overview
      .locator('[data-decisions-project-filter=""]')
      .waitFor({ state: "visible", timeout: STEP_MS })

    await projectBtn.click({ timeout: STEP_MS })
    const filterSearch = overview.locator('[data-decisions-project-filter="open"] input')
    await filterSearch.waitFor({ state: "visible", timeout: STEP_MS })
    await filterSearch.fill("payments")
    await window.page.keyboard.press("ArrowDown")
    await window.page.keyboard.press("Enter")

    const scopedOverview = view.locator(
      `[data-decisions-overview="${createdChannel.channelId}"]`,
    )
    await scopedOverview.waitFor({ state: "visible", timeout: STEP_MS })
    const recentText = await scopedOverview.locator("[data-decisions-recent]").innerText()
    assert.match(recentText, /Ship the payments release on Friday\?/)
    assert.match(recentText, /Monday instead/)
    assert.match(recentText, /Said “Nobody watches Friday releases”/)

    await window.page.setViewportSize({ width: 320, height: 700 })
    await scopedOverview.waitFor({ state: "visible", timeout: STEP_MS })
    assertCleanA11y(
      await auditRegionA11y(window.page, "[data-decisions-overview]"),
      `overview 320px (${browser})`,
    )
  } finally {
    await window.close()
  }
}
