function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique list-first-rows action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

export const probes = [
  {
    document: "desktop-workspace-list-first-rows",
    name: "A resync index answers while a replay is under way",
    expectedRules: ["ResyncWhole"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "         /\\ opened => (everComplete /\\ ~inReplay)\n",
        "",
      ),
  },
  {
    document: "desktop-workspace-list-first-rows",
    name: "The window shows every frame's fold",
    expectedRules: ["ShownWhole"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "/\\ screen' = IF everComplete THEN screen\n                                        ELSE (screen \\cup f.rows) \\ f.removed",
        "/\\ screen' = next",
      ),
  },
]
