const follower = "gateway-copy-follower"
const standing = "gateway-copy-standing"

const probe = (document, name, expectedRules, before, after) => ({
  document,
  name,
  expectedRules,
  mutate: (spec) => {
    if (spec.split(before).length !== 2)
      throw new Error(`The expected unique copy-follower text was not found: ${before}`)
    return spec.replace(before, () => after)
  },
})

export const probes = [
  probe(
    follower,
    "Record the artifact's newest change instead of the one that was read",
    ["CopiedIsThere"],
    "Recorded(c) == c",
    "Recorded(c) == src",
  ),
  probe(
    follower,
    "Send a copy before writing down that one may be there",
    ["NoneForgotten"],
    'BeforeSending == IF there = "leaving" THEN "leaving" ELSE "maybe"',
    "BeforeSending == there",
  ),
  probe(
    follower,
    "Trust the copy the cloud shows while a removal may still be on its way",
    ["CopiedIsThere"],
    'AlreadySays(c) == there # "leaving" /\\ cloud.copy = c',
    "AlreadySays(c) == cloud.copy = c",
  ),
  probe(
    follower,
    "Remove a copy without starting a new attempt first",
    ["NoneForgotten"],
    "FencesRemoval == TRUE",
    "FencesRemoval == FALSE",
  ),
  probe(
    follower,
    "Let another device's save bring back a copy that was removed",
    ["NoneForgotten"],
    "EndsAttempt == TRUE",
    "EndsAttempt == FALSE",
  ),
  probe(
    standing,
    "Call copies off before the cloud let them go",
    ["NothingAfterOff"],
    'AfterOff(p) == IF p = "off" THEN "off" ELSE "stopping"',
    'AfterOff(p) == "off"',
  ),
  probe(
    standing,
    "Start again whenever the cloud says the copies were stopped",
    ["StoppedElsewhereStays"],
    'AfterRefusal(a) == IF shelf[a].open THEN "starting" ELSE "off"',
    'AfterRefusal(a) == "starting"',
  ),
  probe(
    standing,
    "Take a save for a run that was stopped",
    ["NothingAfterOff"],
    "RunFits(m) == shelf[m.who].open /\\ ",
    "RunFits(m) == ",
  ),
  probe(
    standing,
    "Open the shelf again for a start that was answered before",
    ["SignedOutIsOwed"],
    "AnsweredBefore(m) == m.run <= shelf[m.who].start",
    "AnsweredBefore(m) == FALSE",
  ),
  probe(
    standing,
    "Call copies off without learning what an unanswered start did",
    ["SignedOutIsOwed"],
    "MustLearnStart(a) == ~ask[a].known",
    "MustLearnStart(a) == FALSE",
  ),
  probe(
    standing,
    "Let copies be turned on while a sign-out is under way",
    ["LeavingOnlyStops"],
    "MayDecide == ~leaving",
    "MayDecide == TRUE",
  ),
  probe(
    standing,
    "Work on a stop that is owed to an account that is signed out",
    ["OnlyTheSignedIn"],
    "WorksFor(a) == who = a",
    'WorksFor(a) == who # None /\\ (who = a \\/ phase[a] = "stopping")',
  ),
]
