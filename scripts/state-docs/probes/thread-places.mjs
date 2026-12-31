function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique thread-places action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, before, after) => ({
  document: "gateway-thread-places",
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

export const probes = [
  control(
    "Look for a thread's worktree only at the first chat",
    ["FoundWhereItWorks"],
    `ELSE IF has[chat] THEN chat ELSE Found(StartedBy[chat])`,
    `ELSE IF has["lead"] THEN "lead" ELSE Project`,
  ),
  control(
    "Start a worktree although something is open there",
    ["NothingLeftOut"],
    `/\\ chat # "lead" /\\ on /\\ ~open[Begins(chat)]`,
    `/\\ chat # "lead" /\\ on`,
  ),
  control(
    "Give a worktree in a project that doesn't want them",
    ["OnlyWhenWanted"],
    `/\\ chat # "lead" /\\ on /\\ ~open[Begins(chat)]`,
    `/\\ chat # "lead" /\\ ~open[Begins(chat)]`,
  ),
  control(
    "End a chat before the threads that work in its folder",
    ["ItsFolderIsThere", "FoundWhereItWorks"],
    `  /\\ \\A other \\in Chats : StartedBy[other] = chat => stands[other] # "open"\n`,
    ``,
  ),
  control(
    "Clear a worktree with open work",
    ["NoWorkIsCleared"],
    `/\\ stands[chat] = "gone" /\\ ~open[chat]`,
    `/\\ stands[chat] = "gone"`,
  ),
  control(
    "Clear a worktree before its thread is there",
    ["ItsFolderIsThere", "FoundWhereItWorks"],
    `/\\ stands[chat] = "gone" /\\ ~open[chat]`,
    `/\\ stands[chat] \\in {"making", "gone"} /\\ ~open[chat]`,
  ),
  control(
    "Refuse a thread and keep its worktree",
    ["NothingStaysBehind"],
    `  /\\ stands' = [stands EXCEPT ![chat] = "none"]
  /\\ has' = [has EXCEPT ![chat] = FALSE]`,
    `  /\\ stands' = [stands EXCEPT ![chat] = "none"]
  /\\ has' = has`,
  ),
  control(
    "Refuse a thread when it can't have a worktree",
    ["AlwaysStarts"],
    `  /\\ stands[chat] = "none" /\\ IsThere(StartedBy[chat])
  /\\ stands' = [stands EXCEPT ![chat] = "open"]`,
    `  /\\ stands[chat] = "none" /\\ IsThere(StartedBy[chat]) /\\ chat = "lead"
  /\\ stands' = [stands EXCEPT ![chat] = "open"]`,
  ),
]
