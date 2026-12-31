function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique chat-work-combine action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, before, after) => ({
  document: "gateway-chat-work-combine",
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

const itself = `ask = "well" /\\ ~later /\\ ~marks /\\ ~bare`

export const probes = [
  control(
    "Take a turn that ended well for a finished job",
    ["MarksStayOut"],
    `IsOpen == marks \\/ ask # "well"`,
    `IsOpen == ask # "well"`,
  ),
  control(
    "Look for marks only",
    ["OpenFilesAreRead"],
    `IsOpen == marks \\/ ask # "well"`,
    `IsOpen == marks`,
  ),
  control(
    "Add a file without marks by itself",
    ["OpenFilesAreRead"],
    itself,
    `ask = "well" /\\ ~later /\\ ~marks`,
  ),
  control(
    "Add by itself after a later message",
    ["OnlyTheAskedTurnAdds"],
    itself,
    `ask = "well" /\\ ~marks /\\ ~bare`,
  ),
  control(
    "Add by itself after the turn failed",
    ["OnlyTheAskedTurnAdds"],
    itself,
    `ask \\in {"well", "badly"} /\\ ~later /\\ ~marks /\\ ~bare`,
  ),
  control(
    "Ask again by itself when the turn failed",
    ["OneAskForAPress"],
    `ask = "sending" /\\ ask' = "runs"`,
    `ask \\in {"sending", "badly"} /\\ asks < MostPresses /\\ ask' = "runs"`,
  ),
  control(
    "Leave the project's new changes out",
    ["NothingIsLeftOut"],
    `  /\\ clash = "none"\n  /\\ Lands("itself")`,
    `  /\\ Lands("itself")`,
  ),
  control(
    "Wait for an answer that was never asked for",
    ["AlwaysAWayOn"],
    `AtRest /\\ presses < MostPresses`,
    `ask \\notin {"sending", "runs", "lost"} /\\ presses < MostPresses`,
  ),
  control(
    "Forget the clash when the agent writes its commit again",
    ["MarksStayOut"],
    `Rewrites == ask = "runs" /\\ taken /\\ UNCHANGED vars`,
    `Rewrites ==
  /\\ ask = "runs" /\\ taken /\\ taken' = FALSE /\\ ask' = "none"
  /\\ UNCHANGED <<project, marks, bare, later, presses, asks, landed, how>>`,
  ),
  control(
    "Keep waiting after a try that added nothing",
    ["NoWaitForNothing"],
    `marks \\/ bare \\/ clash # "none"\n  /\\ later' = TRUE`,
    `marks \\/ bare\n  /\\ later' = TRUE`,
  ),
]
