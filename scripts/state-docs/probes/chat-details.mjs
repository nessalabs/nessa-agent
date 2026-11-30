const card = "desktop-workspace-chat-details-card"

export const probes = [
  {
    document: card,
    name: "Pause the keys without emptying own",
    expectedRules: ["NoShortcutInView", "CardClosedInView"],
    mutate: (spec) =>
      spec.replace(
        'Own == IF views = {} THEN {"toggleChatDetails"} ELSE {}',
        'Own == {"toggleChatDetails"}',
      ),
  },
  {
    document: card,
    name: "Leave the card open when a view opens",
    expectedRules: ["CardClosedInView"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ card\' = [q \\in Panes |-> "closed"]\n  /\\ ResetView\n  /\\ UNCHANGED <<alive, focus, ranInView>>',
        "  /\\ ResetView\n  /\\ UNCHANGED <<alive, focus, card, ranInView>>",
      ),
  },
  {
    document: card,
    name: "Open a view from the side chat beside the open one",
    expectedRules: ["OneView"],
    mutate: (spec) =>
      spec.replace(
        '/\\ views\' = {[kind |-> "decisions", session |-> v.session]}',
        '/\\ views\' = views \\cup {[kind |-> "decisions", session |-> v.session]}',
      ),
  },
  {
    document: card,
    name: "Keep the view when its session leaves",
    expectedRules: ["ViewHasSession"],
    mutate: (spec) =>
      spec.replace("/\\ views' = {v \\in views : v.session # p}", "/\\ views' = views"),
  },
  {
    document: card,
    name: "Open a card without closing the other",
    expectedRules: ["OneCard"],
    mutate: (spec) =>
      spec.replace(
        'ELSE [CloseOthers(p) EXCEPT ![p] = "opening"]',
        'ELSE [card EXCEPT ![p] = "opening"]',
      ),
  },
  {
    document: card,
    name: "Open Diff with the sidebar as it was",
    expectedRules: ["FirstDiffHidden"],
    mutate: (spec) =>
      spec.replace(
        'THEN IF chosen = "unset" THEN TRUE ELSE chosen = "hidden"',
        'THEN IF chosen = "unset" THEN hidden ELSE chosen = "hidden"',
      ),
  },
  {
    document: card,
    name: "Hide the sidebar on every switch to Diff",
    expectedRules: ["ChoiceKept"],
    mutate: (spec) =>
      spec.replace(
        'THEN IF chosen = "unset" THEN TRUE ELSE chosen = "hidden"',
        "THEN TRUE",
      ),
  },
]

const versions = "desktop-workspace-change-versions"
const marks = "desktop-workspace-change-review-marks"
const guideCheck = "gateway-change-guide-check"

probes.push(
  {
    document: versions,
    name: "Apply listing answers in arrival order",
    expectedRules: ["NeverOlder"],
    mutate: (spec) => spec.replace("/\\ IF a.seq = issued", "/\\ IF a.seq > 0"),
  },
  {
    document: versions,
    name: "Keep a file's sides across a listing change",
    expectedRules: ["DiffIsShownVersion"],
    mutate: (spec) =>
      spec.replace(
        "/\\ file' = IF a.ver = shown.ver THEN file ELSE NoFile",
        "/\\ file' = file",
      ),
  },
  {
    document: versions,
    name: "Apply a file answer for another version",
    expectedRules: ["DiffIsShownVersion"],
    mutate: (spec) => spec.replace("/\\ IF a.ver # shown.ver", "/\\ IF FALSE"),
  },
  {
    document: versions,
    name: "Answer changes.file without hashing what was read",
    expectedRules: ["DiffIsShownVersion"],
    mutate: (spec) =>
      spec.replace("/\\ fileAns' = {IF disk = shown.ver", "/\\ fileAns' = {IF TRUE"),
  },
  {
    document: versions,
    name: "Decide whether the guide is current only when it arrives",
    expectedRules: ["GuideCurrentIsReal"],
    mutate: (spec) =>
      spec.replace("/\\ current' = (guideVer = a.ver)", "/\\ current' = current"),
  },
  {
    document: marks,
    name: "Count marks by path alone",
    expectedRules: ["MarkIsForItsBlob"],
    mutate: (spec) =>
      spec.replace(
        "Key(v) == [root |-> v.root, blob |-> v.blob]",
        "Key(v) == [root |-> v.root, blob |-> 0]",
      ),
  },
  {
    document: marks,
    name: "Key marks without the repository",
    expectedRules: ["MarkIsForItsBlob"],
    mutate: (spec) =>
      spec.replace(
        "Key(v) == [root |-> v.root, blob |-> v.blob]",
        "Key(v) == [root |-> First, blob |-> v.blob]",
      ),
  },
  {
    document: guideCheck,
    name: "Join a listing that started before the guide arrived",
    expectedRules: ["NeverOlderThanArrival"],
    mutate: (spec) =>
      spec.replace(
        '/\\ request\' = [state |-> "waiting", v |-> v, arrival |-> disk]',
        '/\\ request\' = [state |-> IF run.active THEN "joined" ELSE "waiting", v |-> v, arrival |-> disk]',
      ),
  },
)
