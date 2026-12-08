function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique fault-proxy text was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const probe = (name, expectedRules, before, after) => ({
  document: "tooling-fault-proxy",
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

export const probes = [
  probe(
    "Bytes are forwarded while stalled",
    ["NothingWhileStalled"],
    '  /\\ mode = "open"\n  /\\ held # <<>>',
    '  /\\ mode # "dropped"\n  /\\ held # <<>>',
  ),
  probe(
    "Drop leaves the connection open",
    ["DroppedRefusesConnections"],
    '  /\\ conn\' = IF conn = "open" THEN "closed" ELSE conn',
    "  /\\ conn' = conn",
  ),
  probe(
    "A connection is accepted while dropped",
    ["DroppedRefusesConnections"],
    '  /\\ mode # "dropped"\n  /\\ conn\' = "open"',
    '  /\\ conn\' = "open"',
  ),
  probe(
    "Heal throws away what was held",
    ["InOrderNoLossNoDuplicate"],
    "  /\\ mode' = \"open\"\n  /\\ UNCHANGED <<conn, conns, sent, held, delivered>>",
    "  /\\ mode' = \"open\"\n  /\\ held' = <<>>\n  /\\ UNCHANGED <<conn, conns, sent, delivered>>",
  ),
  probe(
    "Forwarding takes the newest held byte first",
    ["InOrderNoLossNoDuplicate"],
    "  /\\ held' = Tail(held)\n  /\\ delivered' = Append(delivered, Head(held))",
    "  /\\ held' = SubSeq(held, 1, Len(held) - 1)\n  /\\ delivered' = Append(delivered, held[Len(held)])",
  ),
  {
    document: "tooling-fault-proxy",
    name: "A dropped connection keeps delivering what it held",
    expectedRules: ["NothingAfterDrop"],
    mutate: (spec) =>
      replaceExactlyOnce(
        replaceExactlyOnce(
          spec,
          '  /\\ conn = "open"\n  /\\ mode = "open"\n  /\\ held # <<>>',
          '  /\\ conn # "none"\n  /\\ mode = "open"\n  /\\ held # <<>>',
        ),
        "  /\\ held' = <<>>\n  /\\ UNCHANGED <<conns, sent, delivered>>",
        "  /\\ UNCHANGED <<conns, sent, held, delivered>>",
      ),
  },
  probe(
    "The last held byte is never forwarded",
    ["HealedBytesFlow"],
    '  /\\ mode = "open"\n  /\\ held # <<>>',
    '  /\\ mode = "open"\n  /\\ Len(held) > 1',
  ),
]
