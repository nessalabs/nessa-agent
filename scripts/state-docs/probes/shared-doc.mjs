const carry = "gateway-shared-doc"
const change = "gateway-shared-doc-switch"
const keys = "gateway-shared-doc-keys"

const swap = (spec, [from, to]) => {
  if (spec.split(from).length !== 2) throw new Error(`expected once: ${from}`)
  return spec.replace(from, () => to)
}

const control = (document, name, expectedRules, from, to, ...narrower) => ({
  document,
  name,
  expectedRules,
  mutate: (spec) => [[from, to], ...narrower].reduce(swap, spec),
})

const nothingFails = [" \\/ Lose \\/ Stop\n", "\n"]
const oneChange = ["now \\in 1..MaxChanges", "now \\in 1..2"]
const noOtherDevice = ["\\/ CompareElsewhere(p)", ""]
const withoutFairness = (rule, body) => [`${rule} == ${body}`, `${rule} == [][TRUE]_vars`]

export const probes = [
  control(
    carry,
    "Count a change from outside as dealt with before the document has it",
    ["OutsideIsKept"],
    "THEN /\\ doc' = doc \\cup next.adds\n",
    "THEN /\\ doc' = doc\n",
    nothingFails,
  ),
  control(
    carry,
    "Forget that the room already holds what came from it",
    ["NoEcho"],
    "/\\ mirror' = mirror \\cup next.adds\n",
    "/\\ mirror' = mirror\n",
    nothingFails,
    ["/\\ CaughtUp /\\ ~unfit", "/\\ ids < 1 /\\ CaughtUp /\\ ~unfit"],
  ),
  control(
    carry,
    "Go on from the old place after someone replaced the content",
    ["OutsideIsKept"],
    "/\\ IF seen = gen\n",
    "/\\ IF TRUE\n",
  ),
  control(
    carry,
    "Save a copy that skips a change the document could not take",
    ["CopyIsExact"],
    "/\\ linked /\\ ~unfit /\\ held > copy.through",
    "/\\ linked /\\ held > copy.through",
    nothingFails,
  ),
  control(
    carry,
    "Save the document itself as the room's copy",
    ["CopyIsExact"],
    "taken' = [through |-> held, adds |-> mirror]",
    "taken' = [through |-> held, adds |-> doc]",
    nothingFails,
  ),
  control(
    carry,
    "Go on with a copy that was taken before the content was replaced",
    ["CopyIsExact"],
    "/\\ linked' = FALSE\n  /\\ taken' = NoCopy\n",
    "/\\ linked' = FALSE\n  /\\ taken' = taken\n",
    nothingFails,
  ),
  control(
    carry,
    "Replace the content without reading the room's last changes",
    ["ReplacedKeepsAll"],
    "  /\\ held = Len(room)\n  /\\ dropped'",
    "  /\\ dropped'",
    nothingFails,
  ),
  control(
    change,
    "Let people in before the new room has its content",
    ["NothingLeftBehind"],
    "/\\ ~waits /\\ now \\notin typed",
    "/\\ now \\notin typed",
    oneChange,
  ),
  control(
    change,
    "Fill the new room without reading the old one to its end",
    ["NothingLeftBehind"],
    "/\\ waits /\\ read /\\ (IsPrivate",
    "/\\ waits /\\ (IsPrivate",
    oneChange,
  ),
  control(
    change,
    "Switch twice and look for the content in the room that never got it",
    ["NothingLeftBehind"],
    "from' = IF waits THEN from ELSE now",
    "from' = now",
  ),
  control(
    change,
    "Count an app's old room as read after a stop forgot what it held",
    ["NothingLeftBehind"],
    "/\\ stops < MaxStops /\\ stops' = stops + 1 /\\ read' = FALSE",
    "/\\ stops < MaxStops /\\ stops' = stops + 1 /\\ read' = read",
  ),
  control(
    change,
    "Fill a private room that has no key yet",
    ["PrivateStaysLocked"],
    "/\\ waits /\\ read /\\ (IsPrivate => roomKey[now] # 0)",
    "/\\ waits /\\ read",
  ),
  control(
    change,
    "Lock a page that goes private again with its earlier key",
    ["EachRoomItsOwnKey"],
    "/\\ keys' = keys + 1 /\\ keyOf' = [keyOf EXCEPT ![now] = keys + 1]",
    "/\\ keys' = 1 /\\ keyOf' = [keyOf EXCEPT ![now] = 1]",
  ),
  control(
    change,
    "Give the room a key that the account does not keep for it",
    ["OneKeyForRoom"],
    "roomKey' = [roomKey EXCEPT ![now] = keyOf[now]]",
    "roomKey' = [roomKey EXCEPT ![now] = keyOf[now] + 1]",
  ),
  control(
    change,
    "Open the new room empty",
    ["FilledBeforeOpen"],
    "/\\ holds' = [holds EXCEPT ![now] = doc]",
    "/\\ holds' = holds",
  ),
  control(
    change,
    "Never go on with a switch that a stop interrupted",
    ["NeverStuck"],
    "/\\ waits /\\ ~read /\\ read' = TRUE",
    "/\\ stops = 0 /\\ waits /\\ ~read /\\ read' = TRUE",
    withoutFairness("SwitchFinishes", "waits ~> ~waits"),
  ),
  control(
    keys,
    "Answer a removal while an earlier step still gives that person the key",
    ["NeverGivenBack"],
    "/\\ news' = news + 1 /\\ step = Nothing\n  /\\ may' = may \\ {p} /\\ asked' = asked \\cup {p}\n  /\\ step' = [op |-> \"take\", who |-> p]\n  /\\ UNCHANGED <<has, other, lost, late>>",
    "/\\ news' = news + 1\n  /\\ may' = may \\ {p} /\\ asked' = asked \\cup {p}\n  /\\ UNCHANGED <<has, step, other, lost, late>>",
    noOtherDevice,
  ),
  control(
    keys,
    "Only give keys, and leave taking them back to the removal itself",
    ["NeverStuck"],
    'ELSE IF p \\in has \\ may THEN [op |-> "take", who |-> p] ELSE Nothing',
    "ELSE Nothing",
    withoutFairness("KeysFollowPeople", "<>[](has = may)"),
  ),
]
