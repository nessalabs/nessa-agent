const builders = "gateway-page-builders"
const draft = "gateway-page-draft"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique page-builders text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const probe = (document, name, expectedRules, ...edits) => ({
  document,
  name,
  expectedRules,
  mutate: (spec) =>
    edits.reduce((text, [before, after]) => replaceOnce(text, before, after), spec),
})

export const probes = [
  probe(
    builders,
    "Publish whenever the change number is right, whatever the version has in it",
    ["NobodyOverwritten"],
    ["/\\ Has(Newest, page.live) /\\ ~WasLive", "/\\ ~WasLive"],
  ),
  probe(
    builders,
    "Switch without looking at the change number",
    ["NobodyOverwritten"],
    ["SwitchTakes == op.n = page.rev", "SwitchTakes == TRUE"],
  ),
  probe(
    builders,
    "Count what a version had in it before the live version replaced it",
    ["HasIsTrue"],
    ["Floor(v) == \\E r \\in taken : vers[v] = Content(r)", "Floor(v) == FALSE"],
  ),
  probe(
    builders,
    "Take the live version in unasked over any version",
    ["NothingHidden"],
    [
      "WasLive == \\E r \\in known \\cap page.was : vers[Newest] = Content(r)",
      "WasLive == TRUE",
    ],
  ),
  probe(
    builders,
    "Take a release that was made and never went live for a published one",
    ["NothingHidden"],
    ["\\E r \\in known \\cap page.was", "\\E r \\in known"],
  ),
  probe(
    builders,
    "Add the live version over one written while it was on its way",
    ["NothingHidden"],
    ["TakesOver == op.v = Newest", "TakesOver == TRUE"],
  ),
  probe(
    builders,
    "Write a release down only after it went live",
    ["MineIsKnown"],
    ["     /\\ known' = known \\cup {r}\n", "     /\\ UNCHANGED known\n"],
  ),
  probe(
    builders,
    "Forget the version that waits to be merged when another live version comes in",
    ["NothingHidden"],
    ["Carried == Waiting", "Carried == 0"],
  ),
  probe(
    draft,
    "Put a draft live that was closed or replaced",
    ["NothingLost"],
    ["MayGo(r) == page.draft = r /\\ HasLive", "MayGo(r) == page.draft = r => HasLive"],
    ["Len(made) < MaxMade", "Len(made) < 1"],
  ),
  probe(
    draft,
    "Replace whatever draft is there",
    ["DraftSeen"],
    ["Replaces(b) == op[b].saw = page.draft", "Replaces(b) == TRUE"],
  ),
  probe(
    draft,
    "Close whatever draft is there",
    ["DraftSeen"],
    ["Closes(b) == op[b].r = page.draft", "Closes(b) == TRUE"],
  ),
  probe(
    draft,
    "Put a draft live without asking which live version it has in it",
    ["NothingLost"],
    ["HasLive == page.over = page.live", "HasLive == TRUE"],
  ),
  probe(
    draft,
    "Put a draft live although someone published after the check",
    ["NothingLost"],
    ["Unmoved(b) == op[b].at = page.live", "Unmoved(b) == TRUE"],
  ),
  probe(
    draft,
    "Put a draft live that was closed or replaced after the check",
    ["OnlyTheDraft"],
    ["StillDraft(b) == op[b].r = page.draft", "StillDraft(b) == TRUE"],
  ),
  probe(
    draft,
    "Save the live version of the moment with the draft",
    ["OverIsTrue"],
    ["!.over = op[b].at]", "!.over = page.live]"],
  ),
]
