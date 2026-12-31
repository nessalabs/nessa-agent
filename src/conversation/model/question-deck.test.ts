import { expect, it } from "vitest"
import { checkReachable } from "../../desktop/model/check-reachable"
import {
  deckAfter,
  deckDone,
  deckWords,
  deskDeck,
  deskHolding,
  emptyQuestionDesk,
  fieldSettled,
  freshDeck,
  questionDeskListing,
  type AskedField,
  type DeckAnswer,
  type DeckEvent,
  type QuestionDeck,
} from "./question-deck"

const field = (key: string, more: Partial<AskedField> = {}): AskedField => ({
  key,
  prompt: `Asked under ${key}`,
  multiSelect: false,
  freeText: true,
  required: false,
  options: [
    { value: "a", label: "A" },
    { value: "b", label: "B" },
  ],
  ...more,
})

const run = (fields: readonly AskedField[], ...events: DeckEvent[]) =>
  events.reduce<{ deck: QuestionDeck; answer?: DeckAnswer }>(
    ({ deck }, event) => deckAfter(deck, fields, event),
    { deck: freshDeck },
  )

const events: readonly DeckEvent[] = [
  { kind: "pick", value: "a" },
  { kind: "pick", value: "b" },
  { kind: "words", words: " mine " },
  { kind: "skip" },
  { kind: "wordsBack" },
  { kind: "move", by: 1 },
  { kind: "move", by: -1 },
  { kind: "enter" },
  { kind: "enter", focused: "a" },
  { kind: "enter", focused: "b" },
]

interface World {
  readonly deck: QuestionDeck
  readonly answer?: DeckAnswer
  readonly by?: DeckEvent
  readonly before?: QuestionDeck
  readonly displaced?: string
}

const explored = (fields: readonly AskedField[]) =>
  checkReachable<World, number>({
    initial: { deck: freshDeck },
    actions: events.map((_, index) => index),
    step: (world, action) => {
      const event = events[action]
      if (world.answer !== undefined || !event) return undefined
      return { ...deckAfter(world.deck, fields, event), by: event, before: world.deck }
    },
    key: ({ deck, answer, by }) =>
      JSON.stringify([deck.at, deck.step, [...deck.given].sort(), answer, by]),
    invariants: [
      {
        name: "words stay on their card or are handed back, unless other words replace them",
        check: ({ deck, before, by, displaced }) =>
          by?.kind === "words" ||
          !before ||
          deckWords(before).length ===
            deckWords(deck).length + (displaced === undefined ? 0 : 1),
      },
      {
        name: "one card is in front",
        check: ({ deck }) => fields[deck.at] !== undefined,
      },
      {
        name: "an answer waits for every question, or declines the whole",
        check: ({ deck, answer }) =>
          answer === undefined || answer === null || deckDone(deck, fields),
      },
      {
        name: "an answer says what each card holds",
        check: ({ deck, answer }) =>
          !answer ||
          fields.every((each) => {
            const given = deck.given.get(each.key)
            const said = answer.find(({ key }) => key === each.key)
            return given
              ? said?.values.join() === given.values.join() &&
                  said.ownWords === given.ownWords
              : said === undefined
          }),
      },
      {
        name: "a required question is never answered without a pick",
        check: ({ answer }) =>
          !answer ||
          fields.every(
            (each) =>
              !each.required ||
              (answer.find(({ key }) => key === each.key)?.values.length ?? 0) > 0,
          ),
      },
      {
        name: "a single choice holds one value at most",
        check: ({ deck }) =>
          fields.every(
            (each) =>
              each.multiSelect || (deck.given.get(each.key)?.values.length ?? 0) <= 1,
          ),
      },
      {
        name: "several questions are sent only by Enter or by declining",
        check: ({ answer, by }) =>
          fields.length === 1 ||
          answer === undefined ||
          by?.kind === "enter" ||
          (by?.kind === "skip" && answer === null),
      },
    ],
  })

it.each([
  ["one", [field("x")]],
  ["one with several picks", [field("x", { multiSelect: true })]],
  ["one required", [field("x", { required: true })]],
  ["two", [field("x"), field("y", { multiSelect: true })]],
  ["required and optional", [field("x", { required: true }), field("y")]],
])(
  "[PANELASK-012|test|every-way-through-the-cards] %s: every order of presses keeps the rules",
  (_, fields) => {
    const result = explored(fields)
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
  },
)

it("[PANELASK-012|test|one-press-answers] one question with one pick is answered by the press", () => {
  expect(run([field("x")], { kind: "pick", value: "b" }).answer).toEqual([
    { key: "x", values: ["b"] },
  ])
})

it("[PANELASK-012|test|enter-goes-on] Enter goes to the next open card, then sends", () => {
  const fields = [field("x", { multiSelect: true }), field("y")]
  const next = run(fields, { kind: "pick", value: "a" }, { kind: "enter" })
  expect([next.deck.at, next.answer]).toEqual([1, undefined])
  const picked = deckAfter(next.deck, fields, { kind: "enter", focused: "b" })
  expect(picked.answer).toBeUndefined()
  expect(deckAfter(picked.deck, fields, { kind: "enter" }).answer).toEqual([
    { key: "x", values: ["a"] },
    { key: "y", values: ["b"] },
  ])
})

it("[PANELASK-012|test|enter-with-nothing] Enter sends nothing while nothing is picked", () => {
  expect(run([field("x")], { kind: "enter" })).toEqual({ deck: freshDeck })
})

it("[PANELASK-012|test|enter-picks-the-focused] Enter on another option picks that one", () => {
  const fields = [field("x"), field("y")]
  const back = run(fields, { kind: "pick", value: "a" }, { kind: "move", by: -1 })
  const turned = deckAfter(back.deck, fields, { kind: "enter", focused: "b" })
  expect(turned.deck.given.get("x")).toEqual({ values: ["b"] })
})

it("[PANELASK-013|test|words-for-a-required-question] words alone do not answer a question that needs a pick", () => {
  const fields = [field("x", { required: true })]
  const written = run(fields, { kind: "words", words: "mine" })
  expect(written.answer).toBeUndefined()
  expect(fieldSettled(written.deck, fields[0]!)).toBe(false)
  expect(deckAfter(written.deck, fields, { kind: "pick", value: "a" }).answer).toEqual([
    { key: "x", values: ["a"], ownWords: "mine" },
  ])
})

it("[PANELASK-013|test|words-are-an-answer] words answer the card in front and are kept until they leave", () => {
  const fields = [field("x"), field("y")]
  const written = run(fields, { kind: "words", words: "mine" })
  expect(deckWords(written.deck)).toEqual(["mine"])
  const back = deckAfter(written.deck, fields, { kind: "move", by: -1 })
  for (const event of [
    { kind: "wordsBack" },
    { kind: "pick", value: "a" },
    { kind: "skip" },
  ] as const) {
    const turned = deckAfter(back.deck, fields, event)
    expect([deckWords(turned.deck), turned.displaced]).toEqual([[], "mine"])
  }
})

it("[PANELASK-012|test|skipped] skipping every question, or a required one, declines the whole", () => {
  expect(run([field("x")], { kind: "skip" }).answer).toBeNull()
  expect(
    run(
      [field("x"), field("y", { required: true })],
      { kind: "move", by: 1 },
      { kind: "skip" },
    ).answer,
  ).toBeNull()
  expect(
    run([field("x"), field("y")], { kind: "skip" }, { kind: "skip" }, { kind: "enter" })
      .answer,
  ).toBeNull()
})

it("[PANELASK-012|test|inherited-names] keys an object would have inherited are ordinary keys", () => {
  const fields = [field("__proto__"), field("toString")]
  expect(
    run(
      fields,
      { kind: "pick", value: "a" },
      { kind: "pick", value: "b" },
      { kind: "enter" },
    ).answer,
  ).toEqual([
    { key: "__proto__", values: ["a"] },
    { key: "toString", values: ["b"] },
  ])
})

it("[PANELASK-011|test|question-keeps-its-place] a newer question waits behind the one being read, and each keeps its picks", () => {
  const settled = { ...questionDeskListing(emptyQuestionDesk, ["q1"]), settled: true }
  const held = deskHolding(settled, "q1", { ...freshDeck, at: 1 })
  expect(questionDeskListing(held, ["q2", "q1"])).toBe(held)
  expect(held.settled).toBe(false)
  const next = questionDeskListing(held, ["q2"])
  expect([next.front, next.settled, deskDeck(next)]).toEqual(["q2", false, freshDeck])
  expect(deskDeck(questionDeskListing(next, ["q1"])).at).toBe(1)
})
