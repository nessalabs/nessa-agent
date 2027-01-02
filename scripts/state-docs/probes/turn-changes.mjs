function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique turn-changes action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const controlOf = (document) => (name, expectedRules, before, after) => ({
  document,
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})
const snapshots = controlOf("gateway-turn-snapshots")
const undo = controlOf("gateway-turn-undo")

export const probes = [
  snapshots(
    "Keep a start that came after the agent began",
    ["StartHasNothingOfTheTurn"],
    `InTime == phase = "starting" /\\ looking.of = turn`,
    `InTime == looking.of = turn`,
  ),
  snapshots(
    "Look at the end before the turn has ended",
    ["EndHasAllOfTheTurn"],
    `/\\ phase = "running" /\\ looking = NoLook\n  /\\ phase' = "ending"`,
    `/\\ phase = "running" /\\ looking = NoLook\n  /\\ phase' = "running"`,
  ),
  snapshots(
    "Let the next turn start before the last one's end is kept",
    ["EndHasNothingLater"],
    `/\\ phase = "idle" /\\ turn < 2 /\\ looking = NoLook\n  /\\ turn' = turn + 1 /\\ phase' = "starting"\n  /\\ looking' = Look(turn + 1, "start")`,
    `/\\ phase \\in {"idle", "ending"} /\\ turn < 2\n  /\\ turn' = turn + 1 /\\ phase' = IF phase = "idle" THEN "starting" ELSE "running"\n  /\\ looking' = IF phase = "idle" THEN Look(turn + 1, "start") ELSE looking`,
  ),
  snapshots(
    "Show a turn that was not kept as one that changed nothing",
    ["MissingIsNotEmpty"],
    `IsShown(t) == start[t] # None /\\ end[t] # None`,
    `IsShown(t) == t <= turn /\\ phase = "idle"`,
  ),
  undo(
    "Put the files back as they were, whatever was edited since",
    ["EditsStay"],
    `[l \\in Lines |-> IF now[l] = from[l] THEN to[l] ELSE now[l]]`,
    `to`,
  ),
  undo(
    "Write without looking whether a file moved",
    ["EditsStay"],
    `  /\\ op.done = {} => Unmoved\n  /\\ files[line] = op.saw[line]\n`,
    ``,
  ),
  undo(
    "Let a turn start during an undo",
    ["NoTurnMeanwhile"],
    `TurnRuns ==\n  /\\ op = Idle /\\ ~running\n`,
    `TurnRuns ==\n  /\\ ~running\n`,
  ),
  undo(
    "Keep the later turns after the next message",
    ["SetAsideEndsWithTheNextMessage"],
    `/\\ last' = Nothing /\\ aside' = Nothing\n  /\\ UNCHANGED <<files, turns, op, edits, lost, other, half, whole>>`,
    `/\\ last' = Nothing\n  /\\ UNCHANGED <<files, turns, op, aside, edits, lost, other, half, whole>>`,
  ),
  undo(
    "Write the step down only after the files",
    ["AnUnfinishedStepIsKnown"],
    `noted |-> TRUE, stopped`,
    `noted |-> FALSE, stopped`,
  ),
]
