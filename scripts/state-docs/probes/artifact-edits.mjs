const edits = "gateway-artifact-edits"

export const probes = [
  {
    document: edits,
    name: "Take a base equal to the newest as proof the caller holds the newest: no replace, no audit",
    expectedRules: ["NewestKeepsAcceptedEdits", "ReplacementAudited"],
    mutate: (spec) =>
      spec
        .replace('       ELSE IF ~q.replace THEN "replace_required"\n', "")
        .replace(
          "<<>>, Guarded(q), Overridden(q))}",
          "<<>>, q.replace, IF q.replace THEN Overridden(q) ELSE {})}",
        ),
  },
  {
    document: edits,
    name: "Decide the rules from the new record's media type, not the name's newest",
    expectedRules: ["NewestKeepsAcceptedEdits", "ReplacementAudited"],
    mutate: (spec) =>
      spec.replace("Guarded(q) == Doc(Newest)", "Guarded(q) == q.type \\in DocTypes"),
  },
  {
    document: edits,
    name: "Audit only the blocks written after the caller's base",
    expectedRules: ["ReplacementAudited"],
    mutate: (spec) =>
      spec.replace(
        "Overridden(q) == IF Guarded(q) THEN Diff(C(Newest), q.c) ELSE {}",
        "Overridden(q) == IF Guarded(q) THEN Diff(C(q.base), C(Newest)) ELSE {}",
      ),
  },
  {
    document: edits,
    name: "Take the first match of an edit's old text instead of refusing an ambiguous one",
    expectedRules: ["PatchFindsItsText"],
    mutate: (spec) =>
      spec.replace(
        "IN IF Cardinality(m) # 1 THEN [ok |-> FALSE, t |-> s.t]",
        "IN IF m = {} THEN [ok |-> FALSE, t |-> s.t]",
      ),
  },
  {
    document: edits,
    name: "Find every edit's old text in the newest as it was, not as the earlier edits left it",
    expectedRules: ["PatchFindsItsText"],
    mutate: (spec) =>
      spec
        .replace("Step(s, e) ==", "Step(s, e, t0) ==")
        .replace("LET m == Found(s.t, e.old)", "LET m == Found(t0, e.old)")
        .replace(
          "RECURSIVE Run(_, _)\nRun(s, es) == IF es = <<>> THEN s ELSE Run(Step(s, Head(es)), Tail(es))",
          "RECURSIVE Run(_, _)\nRun(s, es) == IF es = <<>> THEN s ELSE Run(Step(s, Head(es), C(Newest)), Tail(es))",
        ),
  },
  {
    document: edits,
    name: "Apply an edit whose new text is empty as no change, so a deletion does not stick",
    expectedRules: ["PatchFindsItsText"],
    mutate: (spec) =>
      spec.replace(
        "ELSE [ok |-> TRUE, t |-> [s.t EXCEPT ![CHOOSE b \\in m : TRUE] = e.new]]",
        "ELSE [ok |-> TRUE, t |-> IF e.new = Del THEN s.t ELSE [s.t EXCEPT ![CHOOSE b \\in m : TRUE] = e.new]]",
      ),
  },
]
