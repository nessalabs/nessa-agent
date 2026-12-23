const replaceOnce = (spec, before, after) => {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const probesOf = (document, arrives) => (name, expectedRules, before, after) => ({
  document,
  name,
  expectedRules,
  mutate: (spec) => {
    const mutated = replaceOnce(spec, before, after)
    return arrives ? replaceOnce(mutated, arrives, "Arrives == [][TRUE]_vars") : mutated
  },
})

const changes = probesOf("gateway-follow", "Arrives == <>[]UpToDate")
const start = probesOf("gateway-follow-start", "Arrives == <>[]UpToDate")
const live = probesOf("gateway-follow-live", "Arrives == <>[](shown = now)")
const places = probesOf("gateway-follow-places")
const batch = probesOf("gateway-follow-batch", "Arrives == <>[]UpToDate")

export const probes = [
  changes(
    "Open again while received changes still wait",
    ["NoGapAndNoRepeat"],
    'phase = "between" /\\ linked /\\ waiting = <<>>',
    `phase = "between" /\\ linked
     /\\ (waiting = <<>> \\/ (faults = 0 /\\ held # Nowhere))`,
  ),
  changes(
    "Open again after the newest change instead of the last one taken",
    ["NoGapAndNoRepeat", "NeverStuck"],
    "OpensFrom == held",
    "OpensFrom == Newest",
  ),
  changes(
    "Drop a change the caller has no room for and carry on",
    ["NeverStuck"],
    `ELSE /\\ phase' = "between" /\\ follow' = Off
          /\\ UNCHANGED waiting`,
    "ELSE UNCHANGED <<follow, phase, waiting>>",
  ),
  changes(
    "Keep every change however slow the caller is",
    ["Bounded"],
    "Fits == Len(waiting) < Room",
    "Fits == Len(waiting) <= Room",
  ),
  changes(
    "Go on although the changes after the place are forgotten",
    ["NothingLost"],
    "Name(scope) /\\ place.at >= kept",
    "Name(scope)",
  ),
  changes(
    "Restore a store without giving it a new name",
    ["NeverStuck"],
    "Name(one) == one",
    "Name(one) == 1",
  ),
  changes(
    "Start afresh on every open",
    ["OneStartPerLoss"],
    "OpensFrom == held",
    "OpensFrom == IF faults = 0 THEN Nowhere ELSE held",
  ),
  changes(
    "Read on after access is taken away",
    ["NothingReadAfterRevoke"],
    "MayRead == allowed",
    "MayRead == TRUE",
  ),
  changes(
    "Never send anything",
    ["NeverStuck"],
    "MayRead == allowed",
    "MayRead == FALSE",
  ),
  changes(
    "Say nothing when access is taken away",
    ["NeverStuck"],
    'Refuse == ~allowed /\\ End("refused")',
    'Refuse == FALSE /\\ End("refused")',
  ),
  changes(
    "Let a follow go without telling the caller",
    ["NeverStuck"],
    'LetGo == Fault /\\ End("again")',
    `LetGo ==
  /\\ Fault /\\ follow.on /\\ down = <<>> /\\ follow' = Off
  /\\ UNCHANGED <<scope, head, kept, allowed, linked, down, phase, waiting, held, due>>`,
  ),
  changes(
    "Throw when the gateway only lets go",
    ["OnlyARefusalIsThrown"],
    `IF frame.kind = "again" THEN phase' = "between"`,
    `IF frame.kind = "again" THEN phase' = "refused"`,
  ),
  changes(
    "Throw before the caller took what waits",
    ["ThrowsLast"],
    'phase = "refused" /\\ waiting = <<>>',
    'phase = "refused"',
  ),
  start(
    "Go on after a cut from what was sent",
    ["AStartIsOneMoment", "NeverStuck"],
    "GoesOnFrom == took",
    "GoesOnFrom == IF wire.sent /\\ head = 2 THEN wire.place ELSE took",
  ),
  start(
    "Call a start complete when the walk is done",
    ["AStartIsOneMoment"],
    "More(at) == IsLeft(at)",
    "More(at) == ToWalk(at) # {} \\/ (~at.starting /\\ IsLeft(at))",
  ),
  start(
    "Go on although changes after the place are forgotten",
    ["NeverStuck"],
    "CanGoOn(at) == at.bound >= kept",
    "CanGoOn(at) == at.bound > 0",
  ),
  start(
    "Show part of a later start",
    ["ShowsHalfOnlyAtFirst"],
    "Shows == ~(InAStart /\\ wire.more) \\/ ~had",
    "Shows == TRUE",
  ),
  start(
    "Name the newest change instead of the row's own",
    ["NothingMadeUp"],
    "change |-> IF row = 0 THEN 0 ELSE Stored[row]",
    "change |-> IF row = 0 THEN 0 ELSE head",
  ),
  start(
    "Put a fresh start on top of what was held",
    ["AStartIsOneMoment"],
    "Base(whole) == IF whole THEN Empty ELSE copy",
    "Base(whole) == copy",
  ),
  live(
    "Tell only what changed since the last open",
    ["NeverStuck"],
    "ToldAtOpen == 0",
    "ToldAtOpen == told",
  ),
  live(
    "Tell the fact before it is so",
    ["NeverAhead"],
    "wire' = now /\\ told' = now",
    "wire' = now + 1 /\\ told' = now",
  ),
  live(
    "Tell the fact on open but not again after a fresh start",
    ["NeverStuck"],
    "ToldAfterStart == 0",
    "ToldAfterStart == told",
  ),
  places(
    "Give every open of a connection the same number",
    ["OnlyMyChanges"],
    "Name(open) == open",
    "Name(open) == IF open = 2 THEN 1 ELSE open",
  ),
  places(
    "Let an open overtake the stop before it",
    ["AlwaysAPlace"],
    "up' = Append(up, [stop |-> FALSE, open |-> opened + 1])",
    "up' = IF opened = 2 /\\ faults = 0 THEN <<[stop |-> FALSE, open |-> 3]>> \\o up ELSE Append(up, [stop |-> FALSE, open |-> opened + 1])",
  ),
  places(
    "Give up an open without a stop",
    ["ServesWhatIsFollowed"],
    "StopFor(open) == <<[stop |-> TRUE, open |-> open]>>",
    "StopFor(open) == <<>>",
  ),
  places(
    "Forget a stop",
    ["ServesWhatIsFollowed"],
    "served' = served \\ Stopped(asked.open)",
    "served' = served",
  ),
  places(
    "Keep a caller's open when the gateway ended it",
    ["ServesWhatIsFollowed"],
    "IF frame.ends /\\ Takes(caller, frame.open) THEN 0 ELSE mine[caller]",
    "mine[caller]",
  ),
  batch(
    "Read before watching",
    ["NothingMissed"],
    "WatchesFirst == TRUE",
    "WatchesFirst == FALSE",
  ),
  batch(
    "Clear the notice after sending",
    ["NothingMissed"],
    "NoticeAfterSending == dirty",
    "NoticeAfterSending == FALSE",
  ),
  batch(
    "Go on after the newest change was not written",
    ["NothingMissed"],
    'WhenNotWritten == "ended"',
    'WhenNotWritten == "idle"',
  ),
  batch(
    "Look again only when something changed",
    ["NeverStuck"],
    "LooksAgain == ~Allowed",
    "LooksAgain == FALSE",
  ),
  batch(
    "Send what was read without asking again who may read",
    ["NothingReadAfterRevoke"],
    "MayGoOut == Allowed",
    "MayGoOut == TRUE",
  ),
]
