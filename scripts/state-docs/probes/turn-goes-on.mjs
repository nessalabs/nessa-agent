const document = "sdk-turn-goes-on"
const onlyStops = (spec) =>
  spec.replace(
    `who \\in {"Stops", "StopsWaitingOnly", "Reads"} /\\ open = TRUE`,
    `who = "Stops" /\\ open = TRUE`,
  )

export const probes = [
  {
    document,
    name: "Say a message that is still owed has ended",
    expectedRules: ["EndedMeansOver"],
    mutate: (spec) =>
      spec.replace(
        `CASE place = "Over" ->`,
        `CASE place = "Over" \\/ (place = "Owed" /\\ open) ->`,
      ),
  },
  {
    document,
    name: "Say an owed message has ended because a later one holds it back",
    expectedRules: ["EndedMeansOver"],
    mutate: (spec) =>
      spec.replace(
        `CASE place = "Over" ->`,
        `CASE place = "Over" \\/ (place = "Owed" /\\ held) ->`,
      ),
  },
  {
    document,
    name: "Say a run whose ending is being saved has ended",
    expectedRules: ["EndedMeansOver"],
    mutate: (spec) =>
      spec.replace(
        `CASE place = "Over" ->`,
        `CASE place = "Over" \\/ (place = "Settles" /\\ open) ->`,
      ),
  },
  {
    document,
    name: "Say ok although the stop was not saved",
    expectedRules: ["OkMeansNeverAgain"],
    mutate: (spec) =>
      spec
        .replace(`Say(c, "Unrecorded")\n`, `Say(c, "Ok") /\\ kept' = run\n`)
        .replace(
          `marker, saved, kept, cut, handle>>\n\nFollowTurn`,
          `marker, saved, cut, handle>>\n\nFollowTurn`,
        ),
  },
  {
    document,
    name: "Owe a run that a stop ended",
    expectedRules: ["OkMeansNeverAgain"],
    mutate: (spec) => onlyStops(spec).replace(`/\\ here /\\ marker = 0\n`, `/\\ here\n`),
  },
  {
    document,
    name: "Forget a saved stop when the process dies",
    expectedRules: ["OkMeansNeverAgain"],
    mutate: (spec) =>
      onlyStops(spec).replace(`\\/ ~saved /\\ place' = "Owed"`, `\\/ place' = "Owed"`),
  },
  {
    document,
    name: "Resume without looking whether the message is over",
    expectedRules: ["OkMeansNeverAgain"],
    mutate: (spec) =>
      onlyStops(spec).replace(
        `place = "Owed" /\\ ~held\n`,
        `(place = "Owed" \\/ (kept = run /\\ place = "Over")) /\\ ~held\n`,
      ),
  },
  {
    document,
    name: "Mark a message through an agent that is closed",
    expectedRules: ["NoMeansUntouched"],
    mutate: (spec) =>
      spec.replace(
        `Say(c, "Closed") /\\ UNCHANGED <<place, held, marker, saved, kept>>`,
        `Say(c, "Closed") /\\ marker' = c /\\ UNCHANGED <<place, held, saved, kept>>`,
      ),
  },
  {
    document,
    name: "Mark a run that the agent cannot stop",
    expectedRules: ["NoMeansUntouched"],
    mutate: (spec) =>
      spec.replace(
        `Say(c, "Unsupported") /\\ UNCHANGED <<place, held, marker, saved, kept>>`,
        `Say(c, "Unsupported") /\\ marker' = c /\\ UNCHANGED <<place, held, saved, kept>>`,
      ),
  },
  {
    document,
    name: "Give events of a later run without saying that some are missing",
    expectedRules: ["LateIsTold"],
    mutate: (spec) => spec.replace(`at = run /\\ (late => told) /\\`, `at = run /\\`),
  },
  {
    document,
    name: "Say a cut run is over for good",
    expectedRules: ["OverIsFinal"],
    mutate: (spec) =>
      spec.replace(
        `res' = (IF at # run \\/ place = "Owed" THEN "Owed" ELSE "Over")`,
        `res' = "Over"`,
      ),
  },
  {
    document,
    name: "Say a finished run is owed",
    expectedRules: ["OwedIsTrue"],
    mutate: (spec) =>
      spec.replace(
        `res' = (IF at # run \\/ place = "Owed" THEN "Owed" ELSE "Over")`,
        `res' = "Owed"`,
      ),
  },
  {
    document,
    name: "Leave a run settling after the process that held it died",
    expectedRules: ["StopCanAnswer"],
    mutate: (spec) =>
      spec.replace(
        `IF place \\in Live \\cup {"Settles"} THEN Judged`,
        `IF place \\in Live \\cup {"Settles"} THEN place' = "Settles" /\\ UNCHANGED cut`,
      ),
  },
  {
    document,
    name: "Leave a stop without an answer when its agent is closed",
    expectedRules: ["StopCanAnswer"],
    mutate: (spec) =>
      spec.replace(
        `Say(c, "Closed") /\\ UNCHANGED <<place`,
        `FALSE /\\ Say(c, "Closed") /\\ UNCHANGED <<place`,
      ),
  },
]
