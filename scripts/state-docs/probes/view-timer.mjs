const page = "gateway-view-timer"

const safetyOnly = (spec) =>
  spec.replace(/^RunningTimerEnds ==[^]*?\n\n/m, "RunningTimerEnds == []TypeOK\n\n")

const withoutMessages = (spec) => spec.replace("  \\/ NextMessage\n", "")

const breaks = [
  {
    document: page,
    name: "Apply a press made on an older state of the timer",
    expectedRules: ["AppliedToWhatWasSeen"],
    mutate: (spec) =>
      withoutMessages(spec).replace("  /\\ press.revision = revision\n", "  /\\ TRUE\n"),
  },
  {
    document: page,
    name: "Ring before the timer is due",
    expectedRules: ["NeverRingsEarly"],
    mutate: (spec) => spec.replace("  /\\ now >= endsAt\n", "  /\\ TRUE\n"),
  },
  {
    document: page,
    name: "Pause a timer that has already run out",
    expectedRules: ["StoppedTimerKeepsItsTime"],
    mutate: (spec) =>
      spec.replace(
        'control = "pause" -> state = "running" /\\ now < endsAt',
        'control = "pause" -> state = "running" /\\ now <= endsAt',
      ),
  },
  {
    document: page,
    name: "Start without arming the alarm of a running timer",
    expectedRules: ["AlarmIsForTheRunningTimer"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ alarm\' = IF state = "running" THEN revision ELSE 0\n',
        "  /\\ alarm' = 0\n",
      ),
  },
  {
    document: page,
    name: "Undo a cancelled timer after its window",
    expectedRules: ["UndoOnlyInItsWindow"],
    mutate: (spec) =>
      spec.replace(
        'state = "cancelled" /\\ ~messaged /\\ now - closedAt <= UndoWindow\n',
        'state = "cancelled" /\\ ~messaged\n',
      ),
  },
  {
    document: page,
    name: "Undo a cancelled timer after the next message in the chat",
    expectedRules: ["UndoOnlyInItsWindow"],
    mutate: (spec) =>
      spec.replace('state = "cancelled" /\\ ~messaged /\\', 'state = "cancelled" /\\'),
  },
  {
    document: page,
    name: "Ring a finished timer again",
    expectedRules: ["RingsAtMostOnce"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ alarm # 0\n  /\\ alarm = revision\n  /\\ state = "running"\n',
        '  /\\ \\/ alarm = revision /\\ state = "running"\n     \\/ state = "finished" /\\ Cardinality(rings) = 1 /\\ revision <= MaxRevision\n',
      ),
  },
  {
    document: page,
    name: "Keep the alarm of a timer whose chat was deleted",
    expectedRules: ["DeletedChatHasNoTimer", "AlarmIsForTheRunningTimer"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ state' = \"gone\"\n  /\\ alarm' = 0\n",
        "  /\\ state' = \"gone\"\n  /\\ alarm' = alarm\n",
      ),
  },
  {
    document: page,
    name: "Start again from the whole length on Resume",
    expectedRules: ["RunsForItsWholeLength"],
    mutate: (spec) => spec.replace("endsAt' = now + remaining", "endsAt' = now + Length"),
  },
  {
    document: page,
    name: "Start a finished timer again with the time it had before",
    expectedRules: ["RunsForItsWholeLength", "NeverRingsEarly"],
    mutate: (spec) => spec.replace("endsAt' = now + Length", "endsAt' = now"),
  },
]

export const probes = breaks.map((probe) => ({
  ...probe,
  mutate: (spec) => {
    const broken = probe.mutate(spec)
    return broken === spec ? spec : safetyOnly(broken)
  },
}))
