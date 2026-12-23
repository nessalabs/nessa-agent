const turnOff = (name, guard, expectedRules) => ({
  document: "connection-work",
  name,
  expectedRules,
  mutate: (spec) =>
    spec.split(`\n${guard} == TRUE`).length === 2
      ? spec.replace(`\n${guard} == TRUE`, `\n${guard} == FALSE`)
      : spec,
})

export const probes = [
  turnOff("Give a new connection the id of an old one", "IdsAreNew", ["OnlyItsOwn"]),
  turnOff("Keep a connection's work after it ended", "EndLetsGo", ["NothingLeftBehind"]),
  turnOff("Keep what the last handler held", "LastHoldEnds", [
    "NothingLeftBehind",
  ]),
  turnOff("End a connection under a running handler", "EndSparesHolders", [
    "HoldersKeepIt",
  ]),
  turnOff("Let the first handler that ends take the rest's work", "FinishSparesHolders", [
    "HoldersKeepIt",
  ]),
  turnOff("Take an event the socket has no room for", "RoomIsAsked", ["Bounded"]),
  turnOff("Keep every event the area can't tell yet", "AreaHasLimit", ["Bounded"]),
  turnOff("Drop an event when the socket has no room", "TellWaits", ["NoneLostUnknown"]),
  turnOff("Tell several events at once", "OneAtATime", ["InOrder"]),
  turnOff("Tell a connection that ended", "EndedTakesNothing", ["NothingAfterTheEnd"]),
  turnOff("Skip an event without noting it", "OverflowIsKept", ["NoneLostUnknown"]),
]
