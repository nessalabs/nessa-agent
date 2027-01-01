function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique project-tools action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, before, after) => ({
  document: "gateway-project-tools",
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

const mayAsk = `MayAsk == record.stands \\in {"none", "showing"}`

export const probes = [
  control(
    "Suggest again after an answer",
    ["AskedOnce"],
    mayAsk,
    `MayAsk == record.stands # "open"`,
  ),
  control(
    "Let every card that was shown be answered",
    ["OneCardToAnswer"],
    `/\\ card \\in shown /\\ record.card = card /\\ record.stands \\in`,
    `/\\ card \\in shown /\\ record.stands \\in`,
  ),
  control(
    "Suggest a tool whatever its way is",
    ["NeverNamesWhatIsOff"],
    `  /\\ \\A tool \\in named : way[tool] = "helps"\n`,
    ``,
  ),
  control(
    "Suggest while suggestions are off",
    ["NotWhenTurnedOff"],
    `/\\ named # {} /\\ allowed /\\ MayAsk`,
    `/\\ named # {} /\\ MayAsk`,
  ),
  control(
    "Answer the card and add only one tool",
    ["AnswerIsWhole"],
    `IF tool \\in picked THEN "always" ELSE way[tool]]`,
    `IF tool = "services" THEN "always" ELSE way[tool]]`,
  ),
  control(
    "Make the suggested tools Always when the card opens",
    ["OnlyThePersonChooses"],
    `  /\\ asked' = asked \\cup {working}
  /\\ UNCHANGED <<way, allowed, made, shown, added, slips>>`,
    `  /\\ asked' = asked \\cup {working}
  /\\ way' = [tool \\in Tools |-> IF tool \\in record.tools THEN "always" ELSE way[tool]]
  /\\ UNCHANGED <<allowed, made, shown, added, slips>>`,
  ),
  control(
    "Call a card open that isn't saved yet",
    ["CanStillAsk"],
    `/\\ record.card = card /\\ record.stands = "showing"`,
    `/\\ record.card = card /\\ record.stands = "open"`,
  ),
  control(
    "Keep the claim when the gateway stopped before the card",
    ["CanStillAsk"],
    mayAsk,
    `MayAsk == record.stands = "none"`,
  ),
]
