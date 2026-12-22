const settlement = "gateway-decision-settlement"

const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)

const safetyOnly = (spec) =>
  replaceOnce(
    replaceOnce(
      spec,
      '\nNeverStuckScreening == \\A a \\in Ids : (st[a] = "screening") ~> (st[a] # "screening")',
      "\nNeverStuckScreening == []TypeOK",
    ),
    '\nEveryDecisionLearned == \\A a \\in LearnAsks : (st[a] \\in {"decided", "returned"}) ~> (learned[a] = 1 /\\ a \\in closed)',
    "\nEveryDecisionLearned == []TypeOK",
  )

const both = (first, second) => (spec) => second(first(spec))

export const probes = [
  {
    document: settlement,
    name: "Let auto-pick bind on a check it made before taking the summary lock",
    expectedRules: ["OneWriterAtATime"],
    mutate: both(
      (spec) =>
        replaceOnce(
          spec,
          "Bind(w, a, k, easy) ==\n  /\\ ~lock\n  /\\ (easy => a \\in EasyAsks)\n  /\\ Allowed(w, a, k, easy)\n",
          'Bind(w, a, k, easy) ==\n  /\\ (easy => a \\in EasyAsks)\n  /\\ (w = "auto" \\/ ~lock)\n  /\\ (IF w = "auto" THEN k = "decided" /\\ st[a] \\in Live /\\ a = newest /\\ a \\in EasyAsks /\\ a \\in shown /\\ a \\in due /\\ a \\notin held /\\ by[a] # "auto" ELSE Allowed(w, a, k, easy))\n',
        ),
      safetyOnly,
    ),
  },
  {
    document: settlement,
    name: "Let auto-pick answer a choice that is hard to undo",
    expectedRules: ["AutoPickOnlyWhenAllowed"],
    mutate: both(
      (spec) =>
        replaceOnce(
          replaceOnce(
            replaceOnce(
              spec,
              "  /\\ due \\subseteq EasyAsks\n",
              "  /\\ due \\subseteq Ids\n",
            ),
            '  /\\ st[a] = "waiting" /\\ a \\in shown /\\ a \\in EasyAsks /\\ a \\notin due\n',
            '  /\\ st[a] = "waiting" /\\ a \\in shown /\\ a \\notin due\n',
          ),
          '/\\ a \\in EasyAsks /\\ a \\in due /\\ a \\notin held /\\ k = "decided"',
          '/\\ a \\in due /\\ a \\notin held /\\ k = "decided"',
        ),
      safetyOnly,
    ),
  },
  {
    document: settlement,
    name: "Let auto-pick answer an ask the person paused",
    expectedRules: ["AutoPickOnlyWhenAllowed"],
    mutate: both(
      (spec) =>
        replaceOnce(
          spec,
          '/\\ a \\in EasyAsks /\\ a \\in due /\\ a \\notin held /\\ k = "decided"',
          '/\\ a \\in EasyAsks /\\ a \\in due /\\ k = "decided"',
        ),
      safetyOnly,
    ),
  },
  {
    document: settlement,
    name: "Drop auto-pick's conditions from the policy",
    expectedRules: ["AutoPickOnlyWhenAllowed"],
    mutate: both(
      (spec) =>
        replaceOnce(
          spec,
          '       [] w = "auto" ->\n            /\\ st[a] \\in (IF RequireShownForActor THEN {"waiting"} ELSE {"screening", "waiting"})\n            /\\ (RequireShownForActor => a \\in shown)\n            /\\ a \\in EasyAsks /\\ a \\in due /\\ a \\notin held /\\ k = "decided"',
          '       [] w = "auto" ->\n            /\\ st[a] = "waiting"\n            /\\ a \\in shown\n            /\\ k = "decided"',
        ),
      safetyOnly,
    ),
  },
  {
    document: settlement,
    name: "Keep a new ask without the summary lock while an answer is in flight",
    expectedRules: ["LockNamesThePendingAsk"],
    mutate: both(
      (spec) => replaceOnce(spec, "Ask ==\n  /\\ ~lock\n", "Ask ==\n  /\\ TRUE\n"),
      safetyOnly,
    ),
  },
  {
    document: settlement,
    name: "Let a repair read an already decided ask as delivered again",
    expectedRules: ["OneConfirmedOutcome"],
    mutate: both(
      (spec) =>
        replaceOnce(
          spec,
          '/\\ ~lock /\\ st[a] = "pending"\n  /\\ IF delivered',
          '/\\ ~lock /\\ (st[a] = "pending" \\/ (st[a] = "decided" /\\ delivered /\\ confirmed[a] < 2))\n  /\\ IF delivered',
        ),
      safetyOnly,
    ),
  },
  {
    document: settlement,
    name: "Let a typed chat message send an ask back",
    expectedRules: ["ReturnedOnlyByPillOrHelper"],
    mutate: both(
      (spec) =>
        replaceOnce(
          replaceOnce(
            spec,
            '(k = "returned" => w \\in {"pill", "helper"})',
            '(k = "returned" => w \\in {"pill", "helper", "chat"})',
          ),
          'st[a] \\in {"screening", "waiting"} /\\ k = "decided"',
          'st[a] \\in {"screening", "waiting"}',
        ),
      safetyOnly,
    ),
  },
  {
    document: settlement,
    name: "Screen access asks and rule questions instead of showing them immediately",
    expectedRules: ["AccessNeverScreened"],
    mutate: both(off("SkipScreenDirect"), safetyOnly),
  },
  {
    document: settlement,
    name: "Let pill or auto-pick settle an ask before it is shown",
    expectedRules: ["NobodyActsOnAnUnshownAsk"],
    mutate: both(off("RequireShownForActor"), safetyOnly),
  },
  {
    document: settlement,
    name: "Run learn on bind before the outcome is confirmed",
    expectedRules: ["LearnsOnlyConfirmed"],
    mutate: both(off("LearnOnlyConfirmedFlag"), safetyOnly),
  },
  {
    document: settlement,
    name: "Send learn again under a new id after a crash",
    expectedRules: ["LearnsOnce"],
    mutate: both(off("SubmitIsIdempotent"), safetyOnly),
  },
  {
    document: settlement,
    name: "Close learn before the helper accepted the turn",
    expectedRules: ["ClosedMeansLearned"],
    mutate: both(off("CloseOnlyAccepted"), safetyOnly),
  },
  {
    document: settlement,
    name: "Disable the 20-second screening deadline timeout",
    expectedRules: ["ScreeningCanFinish"],
    mutate: both(off("ScreenTimeoutEnabled"), safetyOnly),
  },
  {
    document: settlement,
    name: "Disable learn after a decision is confirmed",
    expectedRules: ["ConfirmedCanLearn"],
    mutate: both(off("LearnEnabled"), safetyOnly),
  },
  {
    document: settlement,
    name: "Let the helper answer with a choice that is hard to undo",
    expectedRules: ["HelperOnlyEasyChoices"],
    mutate: both(off("HelperAnswersOnlyEasyChoice"), safetyOnly),
  },
  {
    document: settlement,
    name: "Screen an access ask and let the helper settle it",
    expectedRules: ["HelperOnlyEasyChoices", "AccessNeverScreened"],
    mutate: both(both(off("SkipScreenDirect"), off("HelperSkipsDirect")), safetyOnly),
  },
  {
    document: settlement,
    name: "Send Change as a plain message that answers the newer ask",
    expectedRules: ["FollowUpsSettleOnlyTheirAsk"],
    mutate: both(off("FollowUpNamesItsAsk"), safetyOnly),
  },
]
