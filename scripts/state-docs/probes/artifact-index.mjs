const index = "gateway-artifact-index"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique artifact-index text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

export const probes = [
  {
    document: index,
    name: "No owed row: a save marks nothing, so a stop before the drain is never repaired",
    expectedRules: ["WholeOnlyWhenNothingOwed"],
    mutate: (spec) =>
      replaceOnce(spec, "OweRow == owed' = tok + 1", "OweRow == owed' = owed"),
  },
  {
    document: index,
    name: "Feed the listing from the heads each save emits, so a late event brings back a removed artifact",
    expectedRules: ["RemovedStaysRemoved"],
    mutate: (spec) => replaceOnce(spec, "EventFed == FALSE", "EventFed == TRUE"),
  },
  {
    document: index,
    name: "Clear the owed row after any drain, whatever token it holds",
    expectedRules: ["WholeOnlyWhenNothingOwed"],
    mutate: (spec) => replaceOnce(spec, "Clears(e) == owed = e.t", "Clears(e) == TRUE"),
  },
  {
    document: index,
    name: "Drain without the listing's lock of the chat",
    expectedRules: ["WholeOnlyWhenNothingOwed"],
    mutate: (spec) =>
      replaceOnce(spec, 'DrainLock == sv \\in {"idle", "loose"}', "DrainLock == TRUE"),
  },
  {
    document: index,
    name: "Run two drains of one chat at once",
    expectedRules: ["RemovedStaysRemoved"],
    mutate: (spec) => replaceOnce(spec, "DrainOne == dr = {}", "DrainOne == TRUE"),
  },
  {
    document: index,
    name: "Give an unchanged head a new seq on each drain",
    expectedRules: ["WalkMissesNone"],
    mutate: (spec) =>
      replaceOnce(spec, "KeepsSeq(a, e) == row[a].h = e.h[a]", "KeepsSeq(a, e) == FALSE"),
  },
  {
    document: index,
    name: "Say whole while a chat is owed",
    expectedRules: ["WholeOnlyWhenNothingOwed"],
    mutate: (spec) => replaceOnce(spec, "Whole == owed = 0", "Whole == TRUE"),
  },
  {
    document: index,
    name: "Page by recorded_at, strictly after the cursor (every version in one millisecond)",
    expectedRules: ["WalkMissesNone"],
    mutate: (spec) => replaceOnce(spec, "Key(a) == row[a].s", "Key(a) == 1"),
  },
  {
    document: index,
    name: "Page from the cursor inclusive",
    expectedRules: ["WalkNoRepeat"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "After(k) == cur = 0 \\/ k < cur",
        "After(k) == cur = 0 \\/ k <= cur",
      ),
  },
  {
    document: index,
    name: "Take a cursor from a listing file that was made again",
    expectedRules: ["WalkNoRepeat"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "CursorFresh == cur = 0 \\/ walkInc = inc",
        "CursorFresh == TRUE",
      ),
  },
  {
    document: index,
    name: "Admit the chat once per walk instead of once per request",
    expectedRules: ["PagesOnlyWhileShared"],
    mutate: (spec) => replaceOnce(spec, "PageAdmit == shared", "PageAdmit == walkShared"),
  },
  {
    document: index,
    name: "Show an opened mark after the share is revoked",
    expectedRules: ["MarkShownOnlyWhileReadable"],
    mutate: (spec) => replaceOnce(spec, "MarkAdmit == shared", "MarkAdmit == TRUE"),
  },
  {
    document: index,
    name: "Keep the opened mark after its listing row is deleted",
    expectedRules: ["MarkGoesWithItsRow"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "MarkStays(e) == RowOf(e.h[MarkArt]) # 0",
        "MarkStays(e) == TRUE",
      ),
  },
  {
    document: index,
    name: "Write the mark on the admission's answer without checking again",
    expectedRules: ["MarkWrittenOnlyWhenReadable"],
    mutate: (spec) =>
      replaceOnce(spec, "Readable == shared /\\ Visible(MarkArt)", "Readable == TRUE"),
  },
  {
    document: index,
    name: "Let a save go on when its owed mark cannot be written",
    expectedRules: ["WholeOnlyWhenNothingOwed"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        '\\/ mode = "outbox" /\\ sv\' = "idle" /\\ UNCHANGED owed',
        '\\/ mode = "outbox" /\\ sv\' = w /\\ UNCHANGED owed',
      ),
  },
  {
    document: index,
    name: "Let the lock go when the save's caller stops waiting, while the save still runs",
    expectedRules: ["WholeOnlyWhenNothingOwed"],
    mutate: (spec) => replaceOnce(spec, "HoldsGuard == TRUE", "HoldsGuard == FALSE"),
  },
  {
    document: index,
    name: "Erase or discard a chat's history without marking it owed",
    expectedRules: ["WholeOnlyWhenNothingOwed"],
    mutate: (spec) => replaceOnce(spec, "EraseMarks == TRUE", "EraseMarks == FALSE"),
  },
  {
    document: index,
    name: "Create a new listing file without marking every chat owed",
    expectedRules: ["WholeOnlyWhenNothingOwed"],
    mutate: (spec) => replaceOnce(spec, "RebuildMarks == TRUE", "RebuildMarks == FALSE"),
  },
]
