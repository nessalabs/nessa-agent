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
    name: "Keep the before hook while a view is open",
    expectedRules: ["NoShortcutInView"],
    mutate: (spec) =>
      spec.replace(
        'Before == IF views = {} THEN "dockPanel" ELSE "none"',
        'Before == "dockPanel"',
      ),
  },
  {
    document: card,
    name: "Leave the card open when a view opens",
    expectedRules: ["CardClosedInView"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ card\' = [q \\in Panes |-> "closed"]\n  /\\ OpenedView(kind)\n  /\\ UNCHANGED <<alive, focus, ranInView>>',
        "  /\\ OpenedView(kind)\n  /\\ UNCHANGED <<alive, focus, card, ranInView>>",
      ),
  },
  {
    document: card,
    name: "Open a view from the side chat beside the open one",
    expectedRules: ["OneView"],
    mutate: (spec) =>
      spec.replace(
        "/\\ views' = {[kind |-> kind, session |-> v.session]}",
        "/\\ views' = views \\cup {[kind |-> kind, session |-> v.session]}",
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
    name: "Close a view whose chat the window does not hold",
    expectedRules: ["ViewOpensWithoutChat"],
    mutate: (spec) =>
      spec.replace('IF after = "gone" /\\ late # "gone"', 'IF after # "listed"'),
  },
  {
    document: card,
    name: "Keep the view when a chat opened from the Library leaves",
    expectedRules: ["ViewLeavesWithChat"],
    mutate: (spec) => spec.replace('IF after = "gone" /\\ late # "gone"', "IF FALSE"),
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
const guideView = "desktop-workspace-change-guide-view"
const marks = "desktop-workspace-change-review-marks"
const guideCheck = "gateway-change-guide-check"

probes.push(
  {
    document: versions,
    name: "Apply listing answers in arrival order",
    expectedRules: ["NeverOlder"],
    mutate: (spec) =>
      spec
        .replace("/\\ IF a.seq = issued", "/\\ IF a.seq > 0")
        .replace("/\\ edits < MaxEdits", "/\\ edits < 0"),
  },
  {
    document: versions,
    name: "Keep a file's sides across a listing change",
    expectedRules: ["DiffIsShownVersion"],
    mutate: (spec) =>
      spec.replace(
        '/\\ file\' = IF a.ver = shown.ver /\\ file.st \\notin {"stale", "error"}\n                       THEN file ELSE NoFile',
        "/\\ file' = file",
      ),
  },
  {
    document: versions,
    name: "Keep a stale file when the listing comes back with the same version",
    expectedRules: ["NoStuckLoading"],
    mutate: (spec) =>
      spec.replace('file.st \\notin {"stale", "error"}', 'file.st \\notin {"error"}'),
  },
  {
    document: versions,
    name: "Keep a file stale when the latest read fails",
    expectedRules: ["NoStuckLoading"],
    mutate: (spec) =>
      spec.replace(
        '/\\ file\' = IF file.st = "stale" THEN [file EXCEPT !.st = "error"] ELSE file',
        "/\\ file' = file",
      ),
  },
  {
    document: versions,
    name: "Keep a file loading when its answer is lost",
    expectedRules: ["NoStuckLoading"],
    mutate: (spec) =>
      spec.replace(
        '/\\ file\' = IF file.st = "loading" THEN [file EXCEPT !.st = "error"] ELSE file',
        "/\\ file' = file",
      ),
  },
  {
    document: versions,
    name: "Read again after moved without a bound",
    expectedRules: ["MovesBounded"],
    mutate: (spec) =>
      spec
        .replace(
          "/\\ IF moves < MaxMoves /\\ issued < MaxReads",
          "/\\ IF issued < MaxReads",
        )
        .replace(
          "THEN IF moves < MaxMoves /\\ issued < MaxReads",
          "THEN IF issued < MaxReads",
        )
        .replace(
          '/\\ a.kind = "moved" /\\ moves < MaxMoves /\\ issued < MaxReads',
          '/\\ a.kind = "moved" /\\ issued < MaxReads',
        ),
  },
  {
    document: versions,
    name: "Reset the moved count when the re-read listing arrives",
    expectedRules: ["MovesBounded"],
    mutate: (spec) =>
      spec.replace(
        "/\\ UNCHANGED <<disk, edits, issued, fileAns, moves, chain>>",
        "/\\ moves' = IF a.seq = issued THEN 0 ELSE moves\n    /\\ UNCHANGED <<disk, edits, issued, fileAns, chain>>",
      ),
  },
  {
    document: versions,
    name: "Keep a file loading when its answer is moved",
    expectedRules: ["NoStuckLoading"],
    mutate: (spec) =>
      spec.replace(
        'ELSE IF a.kind = "moved"\n            THEN IF moves < MaxMoves /\\ issued < MaxReads\n                 THEN /\\ file\' = [file EXCEPT !.st = "stale"]\n                      /\\ Issue\n                      /\\ UNCHANGED retry',
        'ELSE IF a.kind = "moved"\n            THEN IF moves < MaxMoves /\\ issued < MaxReads\n                 THEN /\\ file\' = file\n                      /\\ UNCHANGED <<issued, lists, listErr, retry>>',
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
    name: "Answer changes.readFile without hashing what was read",
    expectedRules: ["DiffIsShownVersion"],
    mutate: (spec) =>
      spec.replace("fileAns' = {IF disk # shown.ver", "fileAns' = {IF FALSE"),
  },
  {
    document: versions,
    name: "Answer changed when the old side's blob is missing",
    expectedRules: ["NoRetryLoop"],
    mutate: (spec) =>
      spec.replace(
        'ELSE [kind |-> "missing", ver |-> shown.ver, content |-> None]}',
        'ELSE [kind |-> "changed", ver |-> shown.ver, content |-> None]}',
      ),
  },
  {
    document: guideView,
    name: "Apply guide answers in arrival order",
    expectedRules: ["GuideNeverOlder"],
    mutate: (spec) =>
      spec.replace(
        "/\\ IF a.seq = gissued\n       THEN /\\ kept' = a",
        "/\\ IF TRUE\n       THEN /\\ kept' = a",
      ),
  },
  {
    document: guideView,
    name: "Show a guide answer for another repository",
    expectedRules: ["GuideForShownRoot"],
    mutate: (spec) =>
      spec.replace(
        "guide' = IF k.root = s.root THEN [root |-> k.root, ver |-> k.ver] ELSE NoShown",
        "guide' = [root |-> k.root, ver |-> k.ver]",
      ),
  },
  {
    document: guideView,
    name: "Keep the guide when the listing moves to another repository",
    expectedRules: ["GuideForShownRoot"],
    mutate: (spec) => spec.replace("/\\ ShowFrom(kept, shown')", "/\\ guide' = guide"),
  },
  {
    document: guideView,
    name: "Drop a guide answer that comes before its listing",
    expectedRules: ["GuideIsLatestAnswer"],
    mutate: (spec) =>
      spec.replace(
        "/\\ IF a.seq = gissued\n       THEN /\\ kept' = a",
        "/\\ IF a.seq = gissued /\\ a.root = shown.root\n       THEN /\\ kept' = a",
      ),
  },
  {
    document: marks,
    name: "Count marks by path alone",
    expectedRules: ["MarkIsForItsDiff"],
    mutate: (spec) =>
      spec.replace(
        "Key(v) == [root |-> v.root, old |-> v.old, new |-> v.new]",
        "Key(v) == [root |-> v.root, old |-> 0, new |-> 0]",
      ),
  },
  {
    document: marks,
    name: "Key marks by the working-tree side alone",
    expectedRules: ["MarkIsForItsDiff"],
    mutate: (spec) =>
      spec.replace(
        "Key(v) == [root |-> v.root, old |-> v.old, new |-> v.new]",
        "Key(v) == [root |-> v.root, old |-> 0, new |-> v.new]",
      ),
  },
  {
    document: marks,
    name: "Key marks without the repository",
    expectedRules: ["MarkIsForItsDiff"],
    mutate: (spec) =>
      spec.replace(
        "Key(v) == [root |-> v.root, old |-> v.old, new |-> v.new]",
        "Key(v) == [root |-> First, old |-> v.old, new |-> v.new]",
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
