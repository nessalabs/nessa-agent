const document = "client-call"

const swap = (from, to) => (spec) => {
  if (!spec.includes(from)) throw new Error(`no text ${from}`)
  return spec.replace(from, () => to)
}

export const probes = [
  {
    document,
    name: "Repeat a call the contract says to send once",
    expectedRules: ["OnceIsSentOnce", "DoneOnce"],
    mutate: swap(
      'MayRepeat == kind # "once" /\\ sends < MaxSends',
      "MayRepeat == sends < MaxSends",
    ),
  },
  {
    document,
    name: "Repeat for as long as connections keep dropping",
    expectedRules: ["RepeatsAreBounded"],
    mutate: swap(
      'MayRepeat == kind # "once" /\\ sends < MaxSends',
      'MayRepeat == kind # "once" /\\ sends < MaxSends + 1',
    ),
  },
  {
    document,
    name: "Repeat on whichever gateway the new connection reached",
    expectedRules: ["RepeatsStayOnOneGateway"],
    mutate: swap('THEN IF to = "first"', 'THEN IF to \\in {"first", "other"}'),
  },
  {
    document,
    name: "Say nothing happened when the connection was lost after sending",
    expectedRules: ["NoMeansNotDone"],
    mutate: swap(
      'Doubt == IF Changes /\\ sends > 0 THEN "unknown" ELSE "no"',
      'Doubt == "no"',
    ),
  },
  {
    document,
    name: "Take a repeat's refusal as proof the first send did nothing",
    expectedRules: ["NoMeansNotDone"],
    mutate: swap('(said = "unknown" \\/ sends > 1)', 'said = "unknown"'),
  },
  {
    document,
    name: "Tell the caller again when an answer comes after they cancelled",
    expectedRules: ["ToldOnce"],
    mutate: swap(
      '/\\ phase = "sent" /\\ reply # "none"',
      '/\\ phase \\in {"sent", "ended"} /\\ ends < 2 /\\ reply # "none"',
    ),
  },
  {
    document,
    name: "Forget on the gateway that a remembered request was done",
    expectedRules: ["DoneOnce"],
    mutate: swap('(kind = "remembered" /\\ effects > 0)', "FALSE"),
  },
  {
    document,
    name: "Take the end of a wait for an answer",
    expectedRules: ["AnsweredMeansDone"],
    mutate: swap('Deadline == Stop("timedOut")', 'Deadline == Stop("answered")'),
  },
]
