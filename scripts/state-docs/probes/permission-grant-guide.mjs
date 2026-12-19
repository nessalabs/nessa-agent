function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique permission-grant action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const document = "host-permissions-grant-by-dragging"

export const probes = [
  {
    document,
    name: "Leave the surface on an old view after the guide moves on",
    expectedRules: ["ShownIsTheLatest"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "  /\\ shown' = View(guide')\n",
        "  /\\ UNCHANGED shown\n",
      ),
  },
  {
    document,
    name: "Let a stale probe answer grant the newer guide",
    expectedRules: ["GrantedHasEvidence"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'IF m.kind = "probe" /\\ Current(m.attempt) /\\ m.value\n       THEN /\\ guide\' = Granted(m.attempt, guide.perm)',
        'IF m.kind = "probe" /\\ guide.st = "Guiding" /\\ m.value\n       THEN /\\ guide\' = Granted(guide.attempt, guide.perm)',
      ),
  },
  {
    document,
    name: "End a drag on whatever guide is showing",
    expectedRules: ["DroppedOnlyFromItsDrop"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '  /\\ IF Current(drag.of) /\\ guide.hand = "Dragging"\n       THEN guide\' = [guide EXCEPT !.hand = IF accepted',
        '  /\\ IF guide.st = "Guiding"\n       THEN guide\' = [guide EXCEPT !.hand = IF accepted',
      ),
  },
  {
    document,
    name: "Count any accepted drop as one onto the list",
    expectedRules: ["DroppedOnlyFromItsDrop"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '!.hand = IF accepted /\\ onList /\\ guide.settings THEN "Dropped"',
        '!.hand = IF accepted THEN "Dropped"',
      ),
  },
  {
    document,
    name: "Keep the target hot after System Settings is lost",
    expectedRules: ["HotOnlyWhileDragging"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "!.settings = m.value, !.over = guide.over /\\ m.value]",
        "!.settings = m.value, !.over = guide.over]",
      ),
  },
  {
    document,
    name: "Open without taking a new attempt",
    expectedRules: ["GuideIsLatest"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "       ELSE /\\ guide' = Guiding(latest + 1, p)",
        "       ELSE /\\ guide' = Guiding(latest, p)",
      ),
  },
]
