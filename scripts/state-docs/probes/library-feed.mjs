function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique library-feed action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const document = "desktop-workspace-library-feed"

export const probes = [
  {
    document,
    name: "An answer to an older question is taken",
    expectedRules: ["Fresh"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "ELSE UNCHANGED <<buf, loaded, more, loading, heard, menu>>",
        'ELSE buf\' = [buf EXCEPT ![m.g] = Append(@, [id |-> "x", t |-> 9, p |-> 9, asks |-> m.asks])] /\\ UNCHANGED <<loaded, more, loading, heard, menu>>',
      ),
  },
  {
    document,
    name: "A row is drawn while a computer with more has nothing waiting",
    expectedRules: ["Prefix"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "Emit ==\n  /\\ \\A h \\in Gateways : Ready(h)",
        "Emit ==\n  /\\ ((\\A h \\in Gateways : Ready(h)) \\/ (shown = <<>> /\\ ~holding))",
      ),
  },
  {
    document,
    name: "The first waiting row is drawn, not the newest",
    expectedRules: ["Prefix"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "(Key(ask, Head(buf[g])) > Key(ask, Head(buf[h]))\n        \\/ (Key(ask, Head(buf[g])) = Key(ask, Head(buf[h])) /\\ g <= h))",
        "g <= h",
      ),
  },
  {
    document,
    name: "Recents is merged by when each was published, not by its place",
    expectedRules: ["Prefix"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "Newest(g) ==\n  /\\ buf[g] # <<>>\n  /\\ \\A h \\in Gateways : buf[h] # <<>> =>\n       (Key(ask, Head(buf[g])) > Key(ask, Head(buf[h]))\n        \\/ (Key(ask, Head(buf[g])) = Key(ask, Head(buf[h])) /\\ g <= h))",
        "Newest(g) ==\n  /\\ buf[g] # <<>>\n  /\\ \\A h \\in Gateways : buf[h] # <<>> =>\n       (Head(buf[g]).t > Head(buf[h]).t\n        \\/ (Head(buf[g]).t = Head(buf[h]).t /\\ g <= h))",
      ),
  },
  {
    document,
    name: "A new question keeps the rows drawn for the old one",
    expectedRules: ["Fresh"],
    mutate: (spec) =>
      replaceExactlyOnce(spec, "  /\\ shown' = <<>>\n", "  /\\ UNCHANGED shown\n"),
  },
  {
    document,
    name: "The first drawn row is left waiting too",
    expectedRules: ["NoTwice"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "buf' = [buf EXCEPT ![g] = Tail(@)]",
        "buf' = IF shown = <<>> THEN buf ELSE [buf EXCEPT ![g] = Tail(@)]",
      ),
  },
  {
    document,
    name: "The menu offers the kinds of the first computer to answer",
    expectedRules: ["MenuFresh"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "            /\\ menu' = IF Heard(heard') = Pending THEN menu ELSE Heard(heard')",
        "            /\\ menu' = IF m.from = 0 THEN Kinds[m.a][m.g] ELSE menu",
      ),
  },
  {
    document,
    name: "An answer to an older question sets the menu",
    expectedRules: ["MenuFresh"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "ELSE UNCHANGED <<buf, loaded, more, loading, heard, menu>>",
        "ELSE /\\ menu' = IF m.from = 0 THEN MenuFor(m.a) ELSE menu\n            /\\ UNCHANGED <<buf, loaded, more, loading, heard>>",
      ),
  },
  {
    document,
    name: "The held rows are let go at the first pages",
    expectedRules: ["NeverShrinks"],
    mutate: (spec) =>
      replaceExactlyOnce(spec, "\\/ Len(shown) >= Len(held)\n", "\\/ TRUE\n"),
  },
  {
    document,
    name: "A computer that does not answer loses its held rows",
    expectedRules: ["NeverShrinks"],
    mutate: (spec) =>
      replaceExactlyOnce(spec, "IF ~holding THEN <<>>", "IF TRUE THEN <<>>"),
  },
]
