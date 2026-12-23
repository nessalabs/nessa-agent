const document = "sdk-turn-events"

const withoutPromise = (spec, name, promise) => {
  const changed = spec.replace(`${name} == ${promise}`, `${name} == []TRUE`)
  if (changed === spec) throw new Error(`The model has no ${name} promise to set aside`)
  return changed
}

export const probes = [
  {
    document,
    name: "Skip events without telling the reader",
    expectedRules: ["GapIsTold"],
    mutate: (spec) =>
      withoutPromise(
        spec.replace(
          `  /\\ open /\\ ~ended /\\ Skipped /\\ told' = TRUE`,
          `  /\\ open /\\ ~ended /\\ Skipped /\\ told' = told`,
        ),
        "ReaderEnds",
        `open ~> ended`,
      ),
  },
  {
    document,
    name: "Join a running turn as if from its start",
    expectedRules: ["GapIsTold"],
    mutate: (spec) =>
      spec.replace(
        `Skipped == next < Oldest \\/ (late /\\ ~told /\\ next > 1 /\\ seen = {})`,
        `Skipped == next < Oldest`,
      ),
  },
  {
    document,
    name: "End the events when the reader caught up with a running turn",
    expectedRules: ["EndsOnlySettled"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ open /\\ ~ended /\\ settled /\\ ~Skipped /\\`,
        `  /\\ open /\\ ~ended /\\ ~Skipped /\\`,
      ),
  },
  {
    document,
    name: "End as soon as the turn settled, with events still unread",
    expectedRules: ["LastIsGiven"],
    mutate: (spec) =>
      spec.replace(
        `/\\ ~Skipped /\\ next > published /\\ ended' = TRUE`,
        `/\\ ended' = TRUE`,
      ),
  },
  {
    document,
    name: "Give a result before the turn settled",
    expectedRules: ["ResultNeedsSettlement"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ open /\\ settled /\\ result = "None"`,
        `  /\\ open /\\ result = "None"`,
      ),
  },
  {
    document,
    name: "Give the result only to a reader that skipped nothing",
    expectedRules: ["ResultCanBeRead"],
    mutate: (spec) =>
      withoutPromise(
        spec.replace(
          `  /\\ open /\\ settled /\\ result = "None"`,
          `  /\\ open /\\ settled /\\ ~told /\\ result = "None"`,
        ),
        "ResultArrives",
        `open ~> (result = "Read")`,
      ),
  },
  {
    document,
    name: "Never end for a reader that was told about a gap",
    expectedRules: ["ReaderCanFinish"],
    mutate: (spec) =>
      withoutPromise(
        spec.replace(
          `  /\\ open /\\ ~ended /\\ settled /\\ ~Skipped /\\`,
          `  /\\ open /\\ ~ended /\\ settled /\\ ~told /\\ ~Skipped /\\`,
        ),
        "ReaderEnds",
        `open ~> ended`,
      ),
  },
]
