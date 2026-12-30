function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique chat-secrets action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const document = "gateway-chat-secrets"

const probe = (name, rules, before, after) => ({
  document,
  name,
  expectedRules: rules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

export const probes = [
  probe(
    "The view is answered before the key is kept",
    ["ToldOnlyAfterKept"],
    'Look(w, "keeping")',
    'Look(w, "answering")',
  ),
  probe(
    "An answered view takes another answer",
    ["AnsweredOnce"],
    '/\\ step[w] \\in {"answering", "declining"}\n  /\\ IsAsked\n',
    '/\\ step[w] \\in {"answering", "declining"}\n  /\\ card = "open"\n',
  ),
  probe(
    "A key that was given while the window closed can't be told",
    ["AskCanBeAnswered"],
    "SayGiven(w) ==\n",
    'SayGiven(w) ==\n  /\\ w = "left"\n',
  ),
  probe(
    "An answer that comes too late is never settled",
    ["GivingEnds"],
    " \\/ RefuseAnswer(w)\n",
    "\n",
  ),
]
