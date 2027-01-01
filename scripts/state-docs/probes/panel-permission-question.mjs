const document = "desktop-chat-answer-a-permission-question-in-the-panel"

const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const without = (spec, action) =>
  replaceOnce(spec, `\n${action} ==\n  /\\ `, `\n${action} ==\n  /\\ FALSE /\\ `)
const fewer = (flag) => (spec) =>
  without(without(without(off(flag)(spec), "Hide"), "DeliverRefused"), "Expire(r)")
const wordsDropped = (spec) =>
  without(without(off("WordsComeBack")(spec), "Hide"), "Expire(r)")
const frontOnly = (flag) => (spec) => without(fewer(flag)(spec), "Choices")
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "A press counts the moment a question appears",
    expectedRules: ["AllowedWasShown"],
    mutate: frontOnly("SettleFirst"),
  },
  {
    document,
    name: "Allow all answers a question that came after its list opened",
    expectedRules: ["AllowedWasShown"],
    mutate: fewer("CoversAreFrozen"),
  },
  {
    document,
    name: "Words close the questions that wait",
    expectedRules: ["QuestionsKeepWaiting"],
    mutate: fewer("WordsLeaveQuestions"),
  },
  {
    document,
    name: "Words do not wait for an answer already on its way",
    expectedRules: ["WordsAfterAnswers"],
    mutate: fewer("WaitsForLate"),
  },
  {
    document,
    name: "Allow all keeps answering after the person sent other words",
    expectedRules: ["NothingAllowedAfterWords"],
    mutate: frontOnly("WordsStopAnswers"),
  },
  {
    document,
    name: "Words are dropped when they could not be sent",
    expectedRules: ["WordsKept"],
    mutate: wordsDropped,
  },
  {
    document,
    name: "A new question takes the place of the one being read",
    expectedRules: ["SettledWasShown"],
    mutate: fewer("FrontKeepsPlace"),
  },
  {
    document,
    name: "Witness: Allow all covers two questions",
    expectedRules: ["Witness"],
    mutate: witness('~(job.verb = "allow" /\\ Cardinality(job.left) = 2)'),
  },
  {
    document,
    name: "Witness: the words are sent while a question waits",
    expectedRules: ["Witness"],
    mutate: witness('~(words = "sent" /\\ \\E r \\in shown : phase[r] = "waiting")'),
  },
]
