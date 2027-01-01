import { expect, it } from "vitest"
import {
  mayChangeModel,
  planModelChange,
  sameSelection,
  type ModelAttempt,
  type ModelIntent,
  type ModelNeeds,
  type ModelSelection,
} from "./model-change"

const opus = { agent: "claude", modelId: "opus" }
const sonnet = { agent: "claude", modelId: "sonnet" }
const astra = { agent: "codex", modelId: "astra" }
const mine: ModelAttempt = { requestId: "mine", method: "setModel" }
const earlier: ModelAttempt = { requestId: "earlier", method: "switchAgent" }

const plan = (needs: Partial<ModelNeeds>) =>
  planModelChange(
    {
      wanted: sonnet,
      intent: "pick",
      attempt: undefined,
      current: opus,
      unread: false,
      unknown: undefined,
      changing: false,
      ...needs,
    },
    () => "new",
  )

it("[CHATCORE-001|test|every-case-has-one-answer] sends on the chat's own model, asks for a pick, and stops otherwise", () => {
  const models: (ModelSelection | undefined)[] = [undefined, opus, sonnet, astra]
  const intents: (ModelIntent | undefined)[] = [undefined, "guard", "pick", "retry"]
  const cases = models.flatMap((current) =>
    intents.flatMap((intent) =>
      [undefined, mine].flatMap((attempt) =>
        [undefined, sonnet, astra].flatMap((was) =>
          [false, true].flatMap((unread) =>
            [false, true].map((changing) => ({
              current,
              intent,
              attempt,
              unknown: was && { selection: was, attempt: earlier },
              unread,
              changing,
            })),
          ),
        ),
      ),
    ),
  )
  const wrong = cases.filter((given) => {
    const { current, intent, attempt, unknown, unread, changing } = given
    const answer = plan(given)
    const isPick = intent === "pick" || intent === "retry"
    const isCurrent = current !== undefined && sameSelection(current, sonnet)
    if (answer.step === "send")
      return !(
        isCurrent &&
        !unread &&
        answer.settlesPick === isPick &&
        (!isPick || (!attempt && !unknown))
      )
    if (answer.step === "ask") return !isPick || unread || changing
    if (answer.why === "changing") return !isPick || unread || !changing
    if (answer.why === "selection-changed") return isPick || !current || isCurrent
    return !(unread || (!isPick && !current))
  })
  expect(cases).toHaveLength(384)
  expect(wrong).toEqual([])
})

it("[CHATCORE-001|test|waits-for-a-running-turn] lets a message go while a turn runs only when it is sure to need no change", () => {
  const needs = {
    wanted: sonnet,
    attempt: undefined,
    current: sonnet,
    unknown: undefined,
  }
  expect(mayChangeModel(needs)).toBe(false)
  for (const given of [
    { current: undefined },
    { current: opus },
    { attempt: mine },
    { unknown: { selection: opus, attempt: earlier } },
  ])
    expect(mayChangeModel({ ...needs, ...given })).toBe(true)
})

it("[CHATCORE-001|test|same-request-again] asks again with the same request while an outcome is unknown, and with a new one for another model", () => {
  expect(plan({ attempt: mine, current: sonnet })).toEqual({ step: "ask", attempt: mine })
  const unknown = { selection: sonnet, attempt: earlier }
  expect(plan({ unknown })).toEqual({ step: "ask", attempt: earlier })
  expect(plan({ attempt: mine, unknown })).toEqual({ step: "ask", attempt: mine })
  expect(plan({ unknown, wanted: opus })).toEqual({
    step: "ask",
    attempt: { requestId: "new", method: "setModel" },
  })
  expect(plan({ wanted: astra })).toEqual({
    step: "ask",
    attempt: { requestId: "new", method: "switchAgent" },
  })
})
