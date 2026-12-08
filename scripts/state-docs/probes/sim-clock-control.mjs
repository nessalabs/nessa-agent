function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique sim-clock-control text was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const probe = (name, expectedRules, before, after) => ({
  document: "tooling-sim-clock-control",
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

export const probes = [
  probe(
    "A participant acknowledges a line before it applies it",
    ["WarpReturnsAfterApplied"],
    "  /\\ acked[p] # seen[p]\n  /\\ acked' = [acked EXCEPT ![p] = seen[p]]",
    "  /\\ \\E v \\in pend[p] : v.mono > acked[p] /\\ acked' = [acked EXCEPT ![p] = v.mono]",
  ),
  probe(
    "The world returns once any acknowledgement exists",
    ["WarpReturnsAfterApplied"],
    "  /\\ \\A p \\in Ackers : up[p] /\\ acked[p] >= t",
    "  /\\ \\A p \\in Ackers : acked[p] >= 0",
  ),
  probe(
    "A late line replaces the monotonic offset",
    ["MonoNeverBack"],
    "/\\ seen' = [seen EXCEPT ![p] = Max(seen[p], v.mono)]",
    "/\\ seen' = [seen EXCEPT ![p] = v.mono]",
  ),
  probe(
    "A late line replaces the wall offset",
    ["WallNeverBack"],
    "/\\ seenWall' = [seenWall EXCEPT ![p] = Max(seenWall[p], v.wall)]",
    "/\\ seenWall' = [seenWall EXCEPT ![p] = v.wall]",
  ),
  probe(
    "A monotonic warp moves the wall clock",
    ["MonotonicLeavesWall"],
    '/\\ wall\' = IF kind = "wall" THEN wall + k ELSE wall',
    "/\\ wall' = wall + k",
  ),
  probe(
    "A wall warp moves only the wall clock",
    ["WallWarpMovesBoth"],
    "  /\\ mono' = mono + k",
    '  /\\ mono\' = IF kind = "wall" THEN mono ELSE mono + k',
  ),
  probe(
    "A restarted participant counts as up before it applies the warps so far",
    ["ReadyHasApplied"],
    "  /\\ p \\in Ackers => acked[p] >= mono\n",
    "",
  ),
  probe(
    "A restart keeps the old acknowledgement",
    ["ReadyHasApplied"],
    "  /\\ acked' = [acked EXCEPT ![p] = -1]\n",
    "  /\\ acked' = acked\n",
  ),
]
