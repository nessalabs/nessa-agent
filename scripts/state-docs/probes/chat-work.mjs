function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique chat-work action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, before, after) => ({
  document: "gateway-chat-work",
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

export const probes = [
  control(
    "Move the branch without looking whether somebody else did",
    ["CommitsStay"],
    `CanLand == tip = op.tip /\\ edit # "same file"`,
    `CanLand == edit # "same file"`,
  ),
  control(
    "Write over an open edit",
    ["EditsStay"],
    `CanLand == tip = op.tip /\\ edit # "same file"`,
    `CanLand == tip = op.tip`,
  ),
  control(
    "Add again after an undo with a plain merge",
    ["AddBringsAll"],
    `IF HasLast /\\ Last.kind = "undo"\n    THEN`,
    `IF FALSE\n    THEN`,
  ),
  control(
    "Undo by going back to what was there before",
    ["CommitsStay", "UndoTakesOnlyTheAdd"],
    `after |-> Combine(Last.after, content, Last.before)]`,
    `after |-> Last.before]`,
  ),
  control(
    "Write a step down only after it landed",
    ["KnowsWhatLanded"],
    `/\\ steps' = Append(steps, Step)\n  /\\ op' = [op EXCEPT !.is = "written"]`,
    `/\\ op' = [op EXCEPT !.is = "written"]\n  /\\ UNCHANGED steps`,
  ),
  control(
    "Let a turn start during an add",
    ["NoTurnMeanwhile"],
    `AgentWrites(piece) ==\n  /\\ op = Idle\n`,
    `AgentWrites(piece) ==\n`,
  ),
  control(
    "Go on while an earlier step has no audit event",
    ["OneAtMostIsUnnoted"],
    `IsSettled == owed = 0`,
    `IsSettled == TRUE`,
  ),
]
