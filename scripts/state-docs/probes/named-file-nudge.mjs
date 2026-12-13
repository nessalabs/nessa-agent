const nudge = "gateway-named-file-nudge"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique named-file-nudge text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

export const probes = [
  {
    document: nudge,
    name: "Nudge a chain whose input is itself a nudge",
    expectedRules: ["NoNudgeForANudge", "OnlyOwnerStartedTurns"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "InScope == OwnerStarted /\\ NotANudge /\\ EndedCompleted /\\ NoQuestion",
        'InScope == origin \\in {"person", "nudge"} /\\ EndedCompleted /\\ NoQuestion',
      ),
  },
  {
    document: nudge,
    name: "Nudge a shared person's turn",
    expectedRules: ["OnlyOwnerStartedTurns"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        'OwnerStarted == origin = "person"',
        'OwnerStarted == origin \\in {"person", "grant"}',
      ),
  },
  {
    document: nudge,
    name: "Nudge a turn an agent or a thread report started",
    expectedRules: ["OnlyOwnerStartedTurns"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        'OwnerStarted == origin = "person"',
        'OwnerStarted == origin \\in {"person", "agent"}',
      ),
  },
  {
    document: nudge,
    name: "Nudge a turn an internal input started",
    expectedRules: ["OnlyOwnerStartedTurns"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        'OwnerStarted == origin = "person"',
        'OwnerStarted == origin \\in {"person", "internal"}',
      ),
  },
  {
    document: nudge,
    name: "Nudge after Stop",
    expectedRules: ["OnlyCompleted"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        'EndedCompleted == outcome = "Completed"',
        'EndedCompleted == outcome # "Failed"',
      ),
  },
  {
    document: nudge,
    name: "Nudge after a failed turn",
    expectedRules: ["OnlyCompleted"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        'EndedCompleted == outcome = "Completed"',
        'EndedCompleted == outcome # "Stopped"',
      ),
  },
  {
    document: nudge,
    name: "Nudge while a question waits",
    expectedRules: ["NotWhileQuestionWaits"],
    mutate: (spec) => replaceOnce(spec, "NoQuestion == ~question", "NoQuestion == TRUE"),
  },
  {
    document: nudge,
    name: "Name a path FolderFiles resolves outside the chat's folder",
    expectedRules: ["NamesOnlyUnpublishedInFolder"],
    mutate: (spec) =>
      replaceOnce(spec, 'InFolder == kind = "inside"', "InFolder == TRUE"),
  },
  {
    document: nudge,
    name: "Name a file in a chat with no folder on this gateway",
    expectedRules: ["NamesOnlyUnpublishedInFolder"],
    mutate: (spec) =>
      replaceOnce(spec, 'InFolder == kind = "inside"', 'InFolder == kind # "outside"'),
  },
  {
    document: nudge,
    name: "Nudge without reading the chain's own publishes",
    expectedRules: ["NamesOnlyUnpublishedInFolder"],
    mutate: (spec) =>
      replaceOnce(spec, "PublishedByChain == pub", "PublishedByChain == FALSE"),
  },
  {
    document: nudge,
    name: "Compare the named file with the chain's artifact names instead of resolved paths",
    expectedRules: ["NamesOnlyUnpublishedInFolder", "NudgesEveryNamedFile"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "PublishedByChain == pub",
        'PublishedByChain == (pub /\\ pubName = "path") \\/ otherSame',
      ),
  },
  {
    document: nudge,
    name: "Ask about a file whose bytes the conversation already shows",
    expectedRules: ["NotAlreadyShown"],
    mutate: (spec) =>
      replaceOnce(spec, "QueueNotShown == ~shown", "QueueNotShown == TRUE"),
  },
  {
    document: nudge,
    name: "Decide the person input only at the check, not under the submission lock",
    expectedRules: ["NotAfterPerson"],
    mutate: (spec) =>
      replaceOnce(spec, "QueueNoPerson == ~person", "QueueNoPerson == TRUE"),
  },
  {
    document: nudge,
    name: "Decide the lease only at the check, not under the submission lock",
    expectedRules: ["NotAfterLeaseChange"],
    mutate: (spec) =>
      replaceOnce(spec, "QueueSameLease == ~lease", "QueueSameLease == TRUE"),
  },
  {
    document: nudge,
    name: "Queue the nudge under a fresh id each time, so a repeated settle queues a second one",
    expectedRules: ["OneNudgePerChain"],
    mutate: (spec) => replaceOnce(spec, "Held == queued", "Held == FALSE"),
  },
  {
    document: nudge,
    name: "Take the invocation hook as the settle instead of the settled-turn observer",
    expectedRules: ["ReadsTheFinalReply"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        'ObserverSettled == phase = "settled"',
        "ObserverSettled == TRUE",
      ),
  },
  {
    document: nudge,
    name: "Ask about every file the chain wrote, edited ones included",
    expectedRules: ["OnlyCandidates"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        'Candidate == found = "named" \\/ (found = "created" /\\ doc)',
        'Candidate == found = "named" \\/ (found \\in {"created", "edited"} /\\ doc)',
      ),
  },
  {
    document: nudge,
    name: "Ask about a created file whatever its kind",
    expectedRules: ["OnlyCandidates"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        'Candidate == found = "named" \\/ (found = "created" /\\ doc)',
        'Candidate == found \\in {"named", "created"}',
      ),
  },
  {
    document: nudge,
    name: "Ask only about named files, so a written document nobody named stays unshown",
    expectedRules: ["NudgesEveryNamedFile"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        'Candidate == found = "named" \\/ (found = "created" /\\ doc)',
        'Candidate == found = "named"',
      ),
  },
]
