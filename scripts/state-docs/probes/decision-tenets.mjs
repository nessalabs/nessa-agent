const page = "gateway-decision-tenets"

export const probes = [
  {
    document: page,
    name: "Let the helper confirm a rule directly",
    expectedRules: ["ConfirmedOnlyByPerson"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ actor = "person"\n  /\\ ruleState = "none"\n',
        '  /\\ actor \\in {"person", "helper"}\n  /\\ ruleState = "none"\n',
      ),
  },
  {
    document: page,
    name: "Accept an ask citing a rule that is not confirmed at that revision",
    expectedRules: ["AcceptedBasisWasCurrent"],
    mutate: (spec) =>
      spec.replace('  /\\ ruleState = "confirmed" /\\ citedRev = rev\n', "  /\\ TRUE\n"),
  },
  {
    document: page,
    name: "Skip refreshing shown basis status when a rule is edited",
    expectedRules: ["ShownTenetIsCurrent"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ lostEdit' = (lostEdit \\/ (baseRev /= rev))\n  /\\ shownStatus' = LiveBasis(\"confirmed\", rev + 1, askState, askBasis, askCitedRev)\n",
        "  /\\ lostEdit' = (lostEdit \\/ (baseRev /= rev))\n  /\\ shownStatus' = shownStatus\n",
      ),
  },
  {
    document: page,
    name: "Open a second rule question while one is already open",
    expectedRules: ["OneQuestionAtATime"],
    mutate: (spec) =>
      spec.replace(
        "OpenRuleQuestion ==\n  /\\ openQuestions = 0\n",
        "OpenRuleQuestion ==\n  /\\ openQuestions < MaxGuesses\n",
      ),
  },
  {
    document: page,
    name: "Open a rule question without a settled guess decision",
    expectedRules: ["QuestionsFollowGuesses"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ questionsOpened < guessDecisions\n",
        "  /\\ questionsOpened < MaxGuesses\n",
      ),
  },
  {
    document: page,
    name: "Apply a stale proposal without checking baseRev",
    expectedRules: ["NoLostEdit"],
    mutate: (spec) => spec.replace("  /\\ propBaseRev = rev\n", "  /\\ TRUE\n"),
  },
  {
    document: page,
    name: "Open another rule question after the person declined the rule",
    expectedRules: ["NoQuestionAfterDecline"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ questionsOpened < guessDecisions\n  /\\ ruleState /= "declined"\n',
        "  /\\ questionsOpened < guessDecisions\n  /\\ TRUE\n",
      ),
  },
  {
    document: page,
    name: "Let auto-pick settle an ask whose cited rule revision changed",
    expectedRules: ["NoAutoOnChangedTenet"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ actor = "auto" => (askBasis /= "rule" \\/ (ruleState = "confirmed" /\\ rev = askCitedRev))\n',
        "  /\\ TRUE\n",
      ),
  },
]
