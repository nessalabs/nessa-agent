const document = "client-call"

const swap = (from, to) => (spec) => {
  if (!spec.includes(from)) throw new Error(`no text ${from}`)
  return spec.replace(from, () => to)
}

const only = (kind, mutate) => (spec) =>
  swap(
    'Kinds == {"read", "safe", "remembered", "once"}',
    `Kinds == {"${kind}"}`,
  )(mutate(spec))

const mayRepeat = 'MayRepeat == kind # "once" /\\ sends < MaxSends'

export const probes = [
  {
    document,
    name: "Repeat a call the contract says to send once",
    expectedRules: ["OnceIsSentOnce", "DoneOnce"],
    mutate: swap(mayRepeat, "MayRepeat == sends < MaxSends"),
  },
  {
    document,
    name: "Repeat after the last send the bound allows",
    expectedRules: ["RepeatsAreBounded"],
    mutate: only("read", (spec) =>
      swap(
        "Sends == 1..MaxSends",
        "Sends == 1..(MaxSends + 1)",
      )(swap(mayRepeat, 'MayRepeat == kind # "once" /\\ sends < MaxSends + 1')(spec)),
    ),
  },
  {
    document,
    name: "Repeat on whichever gateway the new connection reached",
    expectedRules: ["RepeatsStayOnOneGateway"],
    mutate: only(
      "remembered",
      swap('IF link = "up" /\\ gateway = "first" THEN Send', 'IF link = "up" THEN Send'),
    ),
  },
  {
    document,
    name: "Say nothing happened whatever was sent before",
    expectedRules: ["NoMeansNotDone"],
    mutate: swap('IF Changes /\\ earlier THEN "unknown" ELSE "no"', '"no"'),
  },
  {
    document,
    name: "Take a repeat's refusal as proof the first send did nothing",
    expectedRules: ["NoMeansNotDone"],
    mutate: swap('End("refused", Doubt(s > 1), s)', 'End("refused", "no", s)'),
  },
  {
    document,
    name: "Say unknown for a call that was never sent",
    expectedRules: ["UnknownNeedsASend"],
    mutate: swap('End("stopped", Doubt(sends > 0), 0)', 'End("stopped", "unknown", 0)'),
  },
  {
    document,
    name: "Tell the caller again when news comes after they cancelled",
    expectedRules: ["ToldOnce"],
    mutate: only(
      "remembered",
      swap(
        'Listens(s) == phase = "sent" /\\ s = sends',
        'Listens(s) == phase \\in {"sent", "ended"} /\\ s = sends /\\ ends < 2',
      ),
    ),
  },
  {
    document,
    name: "Take late news of an earlier send for news of the newest",
    expectedRules: ["EndedByTheNewestSend"],
    mutate: swap(
      'Listens(s) == phase = "sent" /\\ s = sends',
      'Listens(s) == phase = "sent" /\\ s <= sends',
    ),
  },
  {
    document,
    name: "Forget on the gateway that a remembered request was done",
    expectedRules: ["DoneOnce"],
    mutate: swap(
      'Guarded == kind \\in {"safe", "remembered"}',
      'Guarded == kind = "safe"',
    ),
  },
  {
    document,
    name: "Mark a plain setter safe, so a late first send does its work again",
    expectedRules: ["DoneOnce"],
    mutate: swap(
      'Guarded == kind \\in {"safe", "remembered"}',
      'Guarded == kind = "remembered"',
    ),
  },
  {
    document,
    name: "Take a lost send for an answered one",
    expectedRules: ["AnsweredMeansDone"],
    mutate: swap('news[s] = "answer" /\\ End', 'news[s] \\in {"answer", "lost"} /\\ End'),
  },
  {
    document,
    name: "Say unknown when the only send was refused",
    expectedRules: ["RefusedOnlySendSaysNo"],
    mutate: swap('End("refused", Doubt(s > 1), s)', 'End("refused", Doubt(TRUE), s)'),
  },
]
