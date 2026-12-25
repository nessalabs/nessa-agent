const publish = "gateway-page-publish"
const asking = (spec, reqs) =>
  spec.replace('Reqs == Firsts \\cup {"u"}', `Reqs == ${reqs}`)
const SMALL = '{"a", "u"}'

export const probes = [
  {
    document: publish,
    name: "Decide a repeated request again instead of sending the switch it saved",
    expectedRules: ["PublishedOnce", "TrueAnswers", "DecidedOnWhatWasSeen"],
    mutate: (spec) =>
      asking(spec, '{"a"}')
        .replace('\\/ /\\ rec[r].is = "switch"', "\\/ /\\ FALSE")
        .replace(
          '\\/ /\\ rec[r].is = None /\\ slot.is = "page"',
          '\\/ /\\ slot.is = "page"',
        )
        .replace("(r \\in Firsts /\\ p.ever # {})", "FALSE"),
  },
  {
    document: publish,
    name: "Send the switch before saving it",
    expectedRules: ["PublishedOnce", "TrueAnswers", "DecidedOnWhatWasSeen"],
    mutate: (spec) =>
      asking(spec, '{"a"}')
        .replace(
          '/\\ rec\' = [rec EXCEPT ![r] = [is |-> "switch", call |-> call]]',
          "/\\ rec' = rec",
        )
        .replace("Call == rec[run.r].call", "Call == run.call")
        .replace(
          '/\\ run\' = [run EXCEPT !.at = "switching"]',
          '/\\ run\' = [r |-> r, at |-> "switching", call |-> call]',
        )
        .replace("(r \\in Firsts /\\ p.ever # {})", "FALSE"),
  },
  {
    document: publish,
    name: "Make a page for every first publish",
    expectedRules: ["OnePage"],
    mutate: (spec) =>
      asking(spec, "Firsts").replace('IF slot.is = "making" THEN slot.id ELSE r', "r"),
  },
  {
    document: publish,
    name: "Forget the page being made when a repeated call is refused",
    expectedRules: ["OnePage"],
    mutate: (spec) =>
      asking(spec, "Firsts")
        .replace(
          'run.at = "creating" /\\ Tell(run.r, "refused")',
          'run.at = "creating" /\\ Tell(run.r, "refused")\n  /\\ slot\' = [is |-> None, id |-> None]',
        )
        .replace(
          "UNCHANGED <<page, went, net, slot, rec, saw, tries, elsewhere, wrong>>\n\n\\* The files are there",
          "UNCHANGED <<page, went, net, rec, saw, tries, elsewhere, wrong>>\n\n\\* The files are there",
        ),
  },
  {
    document: publish,
    name: "Take 'the page changed' as proof that this publish did not happen",
    expectedRules: ["TrueAnswers"],
    mutate: (spec) =>
      asking(spec, SMALL).replace("IF Call.rel \\in page[Call.page].ever", "IF FALSE"),
  },
  {
    document: publish,
    name: "Take a version that is no longer listed as one that never went live",
    expectedRules: ["TrueAnswers"],
    mutate: (spec) =>
      asking(spec, SMALL).replace(
        'THEN Tell(run.r, "unknown") /\\ UNCHANGED rec',
        'THEN Tell(run.r, "refused") /\\ UNCHANGED rec',
      ),
  },
  {
    document: publish,
    name: "Tell the person it failed when no answer came",
    expectedRules: ["TrueAnswers"],
    mutate: (spec) =>
      asking(spec, SMALL).replace('Tell(run.r, "unknown")', 'Tell(run.r, "refused")'),
  },
  {
    document: publish,
    name: "Decide an update on the page as it is, not as the person saw it",
    expectedRules: ["DecidedOnWhatWasSeen"],
    mutate: (spec) =>
      asking(spec, SMALL)
        .replace('IF r = "u" THEN saw[r] ELSE p.rev', "p.rev")
        .replace(' \\/ (r = "u" /\\ p.rev # saw[r])', ""),
  },
  {
    document: "gateway-page-access",
    name: "Count a pending move at any later revision",
    expectedRules: ["OpenOnlyByChoice"],
    mutate: (spec) =>
      spec
        .replace("rev = move.at + 1", "rev > move.at")
        .replace("MaxElsewhere == 1", "MaxElsewhere == 2"),
  },
  {
    document: "gateway-page-access",
    name: "Go by the cloud's word",
    expectedRules: ["OpenOnlyByChoice"],
    mutate: (spec) =>
      spec.replace(
        "Known == IF Made(moving) THEN moving.to ELSE record",
        "Known == mode",
      ),
  },
  {
    document: "gateway-page-access",
    name: "Count a closing only once it is confirmed",
    expectedRules: ["OpenOnlyByChoice"],
    mutate: (spec) =>
      spec.replace(
        'record\' = IF move.to = "public" THEN record ELSE "private"',
        "UNCHANGED record",
      ),
  },
  {
    document: "gateway-page-access",
    name: "Send an old opening again after a newer closing",
    expectedRules: ["OpenOnlyByChoice"],
    mutate: (spec) =>
      spec.replace("  /\\ asked[r].to \\in Openings => moving = asked[r]\n", ""),
  },
  {
    document: "gateway-page-access",
    name: "Keep an opening pending after the person chose private",
    expectedRules: ["OpenOnlyByChoice"],
    mutate: (spec) =>
      spec.replace(
        "record' = mode /\\ moving' = None",
        "record' = mode /\\ UNCHANGED moving",
      ),
  },
  {
    document: "gateway-page-access",
    name: "Send a first publish again after the person chose private",
    expectedRules: ["OpenOnlyByChoice"],
    mutate: (spec) => spec.replace('  /\\ aims # {} => chooser = "first"\n', ""),
  },
  {
    document: "gateway-page-access",
    name: "Take in somebody else's page as public because the cloud says so",
    expectedRules: ["OpenOnlyByChoice"],
    mutate: (spec) => spec.replace('IF shown = mode THEN mode ELSE "private"', "mode"),
  },
  {
    document: "gateway-page-access",
    name: "Lock files with the link's key while the last choice was private",
    expectedRules: ["OpenOnlyByChoice"],
    mutate: (spec) =>
      spec.replace(
        "run = Idle /\\ Known = mode /\\ Settle",
        'run = Idle /\\ (Known = mode \\/ mode = "link") /\\ Settle',
      ),
  },
]
