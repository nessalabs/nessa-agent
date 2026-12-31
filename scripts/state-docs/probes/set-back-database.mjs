function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique set-back-database action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, before, after) => ({
  document: "gateway-set-back-database",
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

export const probes = [
  control(
    "Let a turn begin while a database is set back",
    ["NotWhileItWorks"],
    `chat = "rests" /\\ step = "none"
  /\\ chat' = "works"`,
    `chat = "rests"
  /\\ chat' = "works"`,
  ),
  control(
    "Write it down only after the file has changed",
    ["TheAgentKnows"],
    `before' = word /\\ word' = <<"going back", word[2] + 1>>`,
    `before' = word /\\ word' = word`,
  ),
  control(
    "Say the same words each time",
    ["TheAgentKnows"],
    `word' = <<"going back", word[2] + 1>>`,
    `word' = <<"going back", 1>>`,
  ),
  control(
    "Write into the file without a transaction",
    ["NeverHalf"],
    `  /\\ UNCHANGED <<chat, file, before, told, unsaid, consent>>
Ends ==`,
    `  /\\ file' \\in {file, "half"}
  /\\ UNCHANGED <<chat, before, told, unsaid, consent>>
Ends ==`,
  ),
  control(
    "Say it is done before that is kept",
    ["DoneIsDone"],
    `word' = word /\\ answer' = "refused"`,
    `word' = word /\\ answer' = "done"`,
  ),
  control(
    "Call it set back when it didn't land",
    ["WordOfAFile"],
    `word' \\in {before, word}`,
    `word' = <<"set back", word[2]>>`,
  ),
  control(
    "Put a missing copy over what is there by then",
    ["NothingLostUnasked"],
    `/\\ (file = "none" \\/ agreed)`,
    "",
  ),
]
