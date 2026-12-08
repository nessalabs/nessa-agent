function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique eval-world text was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const edits = (spec, pairs) =>
  pairs.reduce((text, [before, after]) => replaceExactlyOnce(text, before, after), spec)

export const probes = [
  {
    document: "tooling-eval-world",
    name: "Stop ignores dependents",
    expectedRules: ["StopsDependentsFirst"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ Live(r)\n  /\\ \\A x \\in Dependents(r) : ~Live(x)\n  /\\ res\' = [res EXCEPT ![r] = "stopped"]',
        '/\\ Live(r)\n  /\\ res\' = [res EXCEPT ![r] = "stopped"]',
      ),
  },
  {
    document: "tooling-eval-world",
    name: "A check starts on a partial world",
    expectedRules: ["CheckOnlyOnAWholeWorld"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ \\A r \\in R : res[r] = "up"\n  /\\ phase\' = "checking"',
        '/\\ phase\' = "checking"',
      ),
  },
  {
    document: "tooling-eval-world",
    name: "Finish leaves a process running",
    expectedRules: ["NothingLeftRunning"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ \\A r \\in R : ~Live(r)\n  /\\ Visible = {}\n  /\\ phase\' = "done"',
        '/\\ Visible = {}\n  /\\ phase\' = "done"',
      ),
  },
  {
    document: "tooling-eval-world",
    name: "A start failure passes",
    expectedRules: ["StartFailureFails"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ verdict\' = "fail"\n  /\\ UNCHANGED <<res, kills, escaped, outside, crashed, pendingKill, reallyCrashed>>\n\nDiedDuringStart',
        '/\\ verdict\' = "pass"\n  /\\ UNCHANGED <<res, kills, escaped, outside, crashed, pendingKill, reallyCrashed>>\n\nDiedDuringStart',
      ),
  },
  {
    document: "tooling-eval-world",
    name: "Stop does not kill the process group",
    expectedRules: ["NothingLeftRunning"],
    mutate: (spec) =>
      replaceExactlyOnce(spec, "/\\ escaped' = escaped \\ {r}", "/\\ escaped' = escaped"),
  },
  {
    document: "tooling-eval-world",
    name: "A death during start is not noticed",
    expectedRules: ["NoDeadEnd"],
    mutate: (spec) =>
      edits(spec, [
        ["  \\/ DiedDuringStart\n", ""],
        [" /\\ WF_vars(DiedDuringStart)", ""],
      ]),
  },
  {
    document: "tooling-eval-world",
    name: "A hung stop is never killed",
    expectedRules: ["NoDeadEnd"],
    mutate: (spec) =>
      edits(spec, [
        [
          'Live(r) == res[r] \\in {"up", "dead", "hung"}',
          'Live(r) == res[r] \\in {"up", "dead", "hung"}\nStoppable(r) == res[r] \\in {"up", "dead"}',
        ],
        [
          '/\\ phase = "ending"\n  /\\ Live(r)\n  /\\ \\A x',
          '/\\ phase = "ending"\n  /\\ Stoppable(r)\n  /\\ \\A x',
        ],
      ]),
  },
  {
    document: "tooling-eval-world",
    name: "Nothing looks for processes outside the group",
    expectedRules: ["NothingLeftRunning"],
    mutate: (spec) =>
      edits(spec, [
        ["  \\/ Sweep\n", ""],
        [" /\\ WF_vars(Sweep)", ""],
        ['  /\\ Visible = {}\n  /\\ phase\' = "done"', '  /\\ phase\' = "done"'],
      ]),
  },
  {
    document: "tooling-eval-world",
    name: "A child outside the sweep's reach is a leak that goes unnoticed",
    expectedRules: ["NothingLeftRunning"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "Sees(r) == r \\in Seen",
        'Sees(r) == r \\in Seen /\\ r # "g"',
      ),
  },
  {
    document: "tooling-eval-world",
    name: "A leaked process is cleaned up but the run still passes",
    expectedRules: ["LeakFails"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "  /\\ outside' = outside \\ Visible\n  /\\ verdict' = \"fail\"",
        "  /\\ outside' = outside \\ Visible\n  /\\ verdict' = verdict",
      ),
  },
  {
    document: "tooling-eval-world",
    name: "An unplanned crash passes",
    expectedRules: ["CrashFails"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ verdict\' = IF crashed THEN "fail" ELSE verdict',
        "/\\ verdict' = verdict",
      ),
  },
  {
    document: "tooling-eval-world",
    name: "A pending kill is enough to call an exit planned",
    expectedRules: ["CrashFails"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ crashed\' = (crashed \\/ cause = "crashed")',
        '/\\ crashed\' = (crashed \\/ (cause = "crashed" /\\ r \\notin pendingKill))',
      ),
  },
]
