import { chat, openModelPicker, pickModel } from "../../turns/pages/chat.ts"
import { EDGE_SAME } from "../coherence-measure.ts"
import { composerControls, css, names } from "./selectors.mjs"

export const turnOutcomesPage = (state) =>
  `/verification/eval/desktop/fixtures/turn-outcomes/index.html?state=${state}`

const transcript = [
  "src/desktop/workspace/ui/transcript/message.tsx",
  "src/desktop/workspace/ui/transcript/transcript.css",
]
const composer = [
  "src/desktop/ui/composer.tsx",
  "src/desktop/workspace/ui/panes/conversation.tsx",
]
const delivery = [...transcript, "src/desktop/workspace/ui/transcript/unsent-row.tsx"]
const waiting = "[data-waiting-model]"
const target = "MiniMax M3"
const retry = "[data-unsent-retry]"

function screen(state, sources, open, scope = css.transcript) {
  return {
    name: `model-${state}`,
    page: turnOutcomesPage(state),
    ready: css.message,
    size: { width: 1440, height: 900 },
    sources,
    scope,
    open: async (page) => {
      const dock = page.locator(chat.dock)
      await open(page, dock)
      await settleChat(page)
    },
  }
}

export async function settleChat(page) {
  await page.evaluate(async () => {
    await document.fonts.ready
    await Promise.allSettled(
      document
        .getAnimations()
        .filter((animation) =>
          Number.isFinite(animation.effect?.getComputedTiming().endTime),
        )
        .map((animation) => animation.finished),
    )
  })
}

async function send(dock) {
  const field = dock.getByRole("textbox", { name: "Message" }).first()
  await field.fill("Review the final text.")
  await field.press("Enter")
}

async function queueAnswer(page, dock) {
  await pickModel(page, dock, names.modelWithLeastLevel)
  await page.locator("[data-owner-ask-decide]").click()
  const decision = page.locator("[data-decisions-decide]")
  await decision.locator("[data-decisions-choice]").nth(1).click()
  await decision.locator("[data-decisions-send]").click()
  await decision.locator("[data-decisions-waiting]").waitFor()
}

async function pickerRailFindings(page) {
  const positions = await page.locator(chat.modelRail).evaluateAll((rows) =>
    rows.map((row) => {
      const [mark, label] = row.children
      const { left, width } = mark.getBoundingClientRect()
      return { left, width, text: label.getBoundingClientRect().left }
    }),
  )
  if (positions.length < 2) return ["Missing provider rows in the model picker"]
  return ["left", "width", "text"].flatMap((edge) => {
    const values = positions.map((row) => row[edge])
    const gap = Math.max(...values) - Math.min(...values)
    return gap > EDGE_SAME ? [`Provider rail ${edge} differs by ${gap} px`] : []
  })
}

export const selectionScreens = [
  {
    ...screen(
      "picker",
      [...composer, ...transcript, "src/desktop/ui/catalogue-model-picker.tsx"],
      async (page, dock) => {
        const picker = await openModelPicker(page, dock)
        await picker.getByRole("button", { name: "OpenCode", exact: true }).click()
        await picker
          .locator(chat.modelOptionLabel)
          .getByText(target, { exact: true })
          .waitFor()
      },
      '[data-slot="model-level-picker-list"]',
    ),
    check: pickerRailFindings,
  },
  screen("waiting", delivery, async (page, dock) => {
    await pickModel(page, dock, names.modelWithLeastLevel)
    await send(dock)
    await page.locator(waiting).getByRole("button", { name: "Remove" }).hover()
  }),
  screen("retry", delivery, async (page, dock) => {
    await send(dock)
    await page
      .locator(retry)
      .filter({ hasText: /^Send on / })
      .hover()
  }),
  screen(
    "team-retry",
    [...delivery, "src/desktop/ui/composer-profile-picker.tsx"],
    async (page, dock) => {
      await dock
        .locator('[data-profile-picker][aria-label="Profile: Reviewer"]')
        .waitFor()
      await send(dock)
      await page
        .locator(retry)
        .filter({ hasText: /^Retry$/ })
        .hover()
    },
  ),
  screen("handoff", transcript, async (page) => {
    await page.locator(chat.handoffLine).nth(2).waitFor()
  }),
  screen("approval", [...composer, ...transcript], async (page, dock) => {
    const shield = (mode) =>
      dock.locator(`${chat.accessShield}[data-access-mode="${mode}"]`)
    await shield(composerControls.accessValue.full).waitFor()
    await pickModel(page, dock, target)
    await send(dock)
    await page.locator(chat.handoffLine).waitFor()
    await shield(composerControls.accessValue.ask).hover()
    await page
      .locator(`${css.tooltip}[data-shown]`)
      .getByText("This conversation uses Ask for approval.")
      .waitFor()
  }),
  screen(
    "decisions",
    [
      "src/desktop/workspace/ui/decisions/decision-answers.tsx",
      "src/desktop/workspace/ui/decisions/decisions-view.tsx",
      "src/desktop/workspace/ui/decisions/decisions-view.css",
    ],
    queueAnswer,
    chat.decisionsView,
  ),
]
