const store = "gateway-artifact-store"
const sweep = "gateway-artifact-sweep"
const links = "gateway-artifact-links"
const owner = "gateway-artifact-owner"
const restore = "gateway-artifact-restore"
const requests = "gateway-artifact-link-requests"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique artifact-store text was not found: ${before}`)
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
    store,
    "Record the version before its bytes are on disk",
    ["VersionHasBytes"],
    ["  /\\ files' = files \\cup {Blob(r)}\n", "  /\\ UNCHANGED files\n"],
  ),
  probe(
    store,
    "Name the file by the request, so a retry reuses a name being removed",
    ["VersionHasBytes"],
    ["Blob(r) == <<r, w[r].t>>", "Blob(r) == <<r, 0>>"],
  ),
  probe(
    store,
    "Add a version without looking for the request's receipt",
    ["OneVersionPerRequest"],
    ["Answered(r) == receipt[r] # 0", "Answered(r) == FALSE"],
  ),
  probe(
    store,
    "Take a version built on one that is no longer the newest",
    ["NoneOverwritten"],
    ["w[r].base = Len(rows)", "TRUE"],
  ),
  probe(
    store,
    "Write to an artifact without reading that it was deleted",
    ["DeletedStaysDeleted"],
    ["Gone == removed", "Gone == FALSE"],
  ),
  probe(
    store,
    "Leave the file of a refused write where it is",
    ["NoStrayBytes"],
    ["  /\\ files' = files \\ {Blob(r)}\n", "  /\\ UNCHANGED files\n"],
  ),
  probe(
    store,
    "Delete the rows and forget the files they named",
    ["NoStrayBytes"],
    ["dead' = dead \\cup Named", "dead' = dead"],
  ),
  probe(
    store,
    "Forget the files of a deleted artifact when the gateway stops",
    ["NoStrayBytes"],
    [
      "UNCHANGED <<files, rows, removed, receipt, dead>>",
      "dead' = {} /\\ UNCHANGED <<files, rows, removed, receipt>>",
    ],
  ),
  probe(
    store,
    "Remove the file when the transaction's outcome is unknown",
    ["VersionHasBytes"],
    ["/\\ files' = files\n", "/\\ files' = files \\ {Blob(r)}\n"],
  ),
  probe(
    sweep,
    "Unpin a file when the transaction's outcome is unknown",
    ["VersionHasBytes"],
    ["PinsWhenUnsure(p) == pins[p]", "PinsWhenUnsure(p) == {}"],
  ),
  probe(
    links,
    "Read who else has the artifact without keeping other writes out",
    ["GoneOnlyWhenAsked"],
    ["Waits == tx.c # Nobody", "Waits == FALSE"],
  ),
  probe(
    sweep,
    "Pin nothing while a file is written",
    ["VersionHasBytes"],
    ["Pinned(p) == {File(p)}", "Pinned(p) == {}"],
  ),
  probe(
    sweep,
    "Read what is being written after the names",
    ["VersionHasBytes"],
    ["!.held = pins[sw.p]]", "!.held = named]"],
    ["(@ \\ sw.held) \\ named]", "(@ \\ sw.held) \\ pins[sw.p]]"],
  ),
  probe(
    sweep,
    "Let a gateway that lost the store finish its sweep",
    ["VersionHasBytes"],
    ["RefusesSweep(p) == p # cur", "RefusesSweep(p) == FALSE"],
  ),
  probe(
    sweep,
    "Pass over a file no version ever named",
    ["SweepRemovesLeftovers"],
    ["files' = files \\ sw.seen", 'files\' = files \\ (sw.seen \\ {"old"})'],
  ),
  probe(
    links,
    "Delete a chat's artifacts whatever the person chose",
    ["GoneOnlyWhenAsked"],
    ["Choice(c) == del[c]", 'Choice(c) == "drop"'],
  ),
  probe(
    links,
    "Forget the choice when the deletion is carried on",
    ["AskedIsDone"],
    ["Choice(c) == del[c]", 'Choice(c) == "keep"'],
  ),
  probe(
    links,
    "Delete an artifact another chat still has",
    ["GoneOnlyWhenAsked"],
    ["Alone(c) == links = {c}", "Alone(c) == TRUE"],
  ),
  probe(
    links,
    "Take a write that checked its chat before the chat was deleted",
    ["GoneChatHoldsNothing"],
    ["Refuses(c) == c \\in tomb", "Refuses(c) == FALSE"],
  ),
  probe(
    links,
    "Delete the artifact and leave its comments",
    ["NothingAfterGone"],
    ["links' = {} /\\ notes' = 0", "links' = {} /\\ notes' = notes"],
  ),
  probe(
    owner,
    "Let a transfer pass between reading the chat's owner and the write",
    ["OwnerFollowsChat"],
    ['MoverWaits == w # "none" \\/ d # "none"', 'MoverWaits == d # "none"'],
  ),
  probe(
    owner,
    "Write by name without giving the chat's owner what was made in it",
    ["OneDocument"],
    ["WriteSettles(o) == Follow(arts, o)", "WriteSettles(o) == arts"],
  ),
  probe(
    owner,
    "Delete the chat without giving its owner what was made in it",
    ["AskedToGoGoes"],
    ["DeletionSettles(o) == Follow(arts, o)", "DeletionSettles(o) == arts"],
  ),
  probe(
    owner,
    "Let a person delete by the artifact's own id before its chat's owner has it",
    ["OnlyItsOwner"],
    [
      "DirectSettles(o) == IF gone THEN arts ELSE Follow(arts, o)",
      "DirectSettles(o) == arts",
    ],
  ),
  probe(
    owner,
    "Settle nothing once the chat's deletion is recorded",
    ["OnlyItsOwner"],
    ["DirectSettles(o) == IF gone THEN", 'DirectSettles(o) == IF del # "none" THEN'],
  ),
  probe(
    owner,
    "Let a transfer pass between letting a person in and their change",
    ["OnlyItsOwner"],
    ['MoverWaits == w # "none" \\/ d # "none"', 'MoverWaits == w # "none"'],
  ),
  probe(
    requests,
    "Carry out a link or unlink request again when it is sent again",
    ["LatestStands", "OneAnswer"],
    ["Known(r) == kept[r] # 0", "Known(r) == FALSE"],
  ),
  probe(
    restore,
    "Repeat the deletions in any order",
    ["SameAsBefore"],
    ["Next1(i) == \\A j \\in left : i <= j", "Next1(i) == TRUE"],
  ),
]
