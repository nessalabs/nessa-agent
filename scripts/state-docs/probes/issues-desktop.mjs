const discussion = "desktop-provider-discussion"
const feed = "desktop-workspace-issues-view"
const moves = "desktop-workspace-issues-board-moves"
const history = "desktop-workspace-issues-store-history"
const children = "desktop-workspace-issues-sub-issues"
const counts = "desktop-workspace-issues-counts"
const viewer = "desktop-workspace-needs-you-viewer"
const answer = "desktop-workspace-issue-decision-answer"
const pages = "desktop-workspace-question-pages"

export const probes = [
  {
    document: feed,
    name: "Apply a page answer without the version check",
    expectedRules: ["NeverBackwards", "LiveIsComplete"],
    mutate: (spec) =>
      spec.replace(
        "/\\ Hold(Newer(page.i, page.s))",
        "/\\ Hold([held EXCEPT ![page.i] = page.s])",
      ),
  },
  {
    document: feed,
    name: "Drop the version check from every write to the copy",
    expectedRules: ["NeverBackwards", "LiveIsComplete"],
    mutate: (spec) =>
      spec.replace(
        "Newer(i, s) == [held EXCEPT ![i] = Max(held[i], s)]",
        "Newer(i, s) == [held EXCEPT ![i] = s]",
      ),
  },
  {
    document: feed,
    name: "Capture the feed head after the snapshot instead of before it",
    expectedRules: ["LiveIsComplete"],
    mutate: (spec) =>
      spec
        .replace(
          "/\\ phase' = \"Loading\" /\\ cursor' = seq /\\ paged' = {}",
          "/\\ phase' = \"Loading\" /\\ cursor' = cursor /\\ paged' = {}",
        )
        .replace(
          "  /\\ synced' = (paged' = Issues)\n  /\\ UNCHANGED <<seq, stamp, cursor, drops, reopens>>",
          "  /\\ synced' = (paged' = Issues)\n  /\\ cursor' = (IF paged' = Issues THEN seq ELSE cursor)\n  /\\ UNCHANGED <<seq, stamp, drops, reopens>>",
        ),
  },
  {
    document: feed,
    name: "Show the board live after its first snapshot page",
    expectedRules: ["LiveIsComplete"],
    mutate: (spec) =>
      spec.replace(
        '/\\ phase\' = IF paged\' = Issues THEN "Live" ELSE "Loading"',
        '/\\ phase\' = "Live"',
      ),
  },
  {
    document: feed,
    name: "Go live on a resumed feed before the snapshot finished",
    expectedRules: ["LiveIsComplete"],
    mutate: (spec) =>
      spec.replace(
        'THEN /\\ phase\' = IF synced THEN "Live" ELSE "Loading"',
        'THEN /\\ phase\' = "Live"',
      ),
  },
  {
    document: feed,
    name: "Send a later change before an earlier one",
    expectedRules: ["LiveIsComplete"],
    mutate: (spec) =>
      spec.replace(
        "       /\\ \\A j \\in Issues: stamp[j] > cursor => stamp[i] <= stamp[j]\n",
        "",
      ),
  },
  {
    document: feed,
    name: "Keep the project's copy when the feed is refused",
    expectedRules: ["EndedHoldsNothing"],
    mutate: (spec) =>
      spec.replace(
        "/\\ phase' = \"Ended\" /\\ held' = Zero /\\ high' = Zero\n",
        '/\\ phase\' = "Ended"\n  /\\ UNCHANGED <<held, high>>\n',
      ),
  },
  {
    document: feed,
    name: "Apply a page answer that lands after the feed was refused",
    expectedRules: ["EndedHoldsNothing"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ phase = "Loading" /\\ page.state = "read"\n  /\\ paged\' = paged \\cup {page.i}\n  /\\ Hold(Newer(page.i, page.s))\n  /\\ page\' = None\n  /\\ phase\' = IF paged\' = Issues THEN "Live" ELSE "Loading"',
        '  /\\ phase \\in {"Loading", "Ended"} /\\ page.state = "read"\n  /\\ paged\' = paged \\cup {page.i}\n  /\\ Hold(Newer(page.i, page.s))\n  /\\ page\' = None\n  /\\ phase\' = IF phase = "Ended" THEN "Ended" ELSE IF paged\' = Issues THEN "Live" ELSE "Loading"',
      ),
  },
  {
    document: feed,
    name: "Open a shared board again without moving its feed number on",
    expectedRules: ["LiveIsComplete"],
    mutate: (spec) =>
      spec.replace(
        "/\\ phase' = \"Idle\" /\\ page' = None /\\ reopens' = reopens + 1\n",
        "/\\ phase' = \"Idle\" /\\ UNCHANGED page /\\ reopens' = reopens + 1\n",
      ),
  },
  {
    document: moves,
    name: "Clear every card's pending move on one answer",
    expectedRules: ["PendingIsShown"],
    mutate: (spec) =>
      spec.replace("/\\ overlay' = overlay \\ {r.i}", "/\\ overlay' = {}"),
  },
  {
    document: moves,
    name: "Let a card with a pending move be dragged again",
    expectedRules: ["PendingIsShown"],
    mutate: (spec) =>
      spec.replace(
        '/\\ phase = "Live" /\\ i \\notin overlay /\\ Cardinality(reqs) < 2',
        '/\\ phase = "Live" /\\ Cardinality(reqs) < 2',
      ),
  },
  {
    document: moves,
    name: "Leave a refused move's card where it was dragged",
    expectedRules: ["OverlayHasRequest"],
    mutate: (spec) =>
      spec.replace(
        "/\\ overlay' = overlay \\ {r.i}",
        '/\\ overlay\' = IF r.st = "ok" THEN overlay \\ {r.i} ELSE overlay',
      ),
  },
  {
    document: moves,
    name: "Keep dragged cards when the connection drops",
    expectedRules: ["OverlayHasRequest"],
    mutate: (spec) =>
      spec.replace(
        "/\\ phase' = \"Down\" /\\ reqs' = {} /\\ overlay' = {}",
        "/\\ phase' = \"Down\" /\\ reqs' = {} /\\ overlay' = overlay",
      ),
  },
  {
    document: moves,
    name: "Write the dragged card into the held copy before the gateway answers",
    expectedRules: ["HeldIsReal", "PeekFollows"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ overlay' = overlay \\cup {i}\n  /\\ UNCHANGED <<ver, phase, held, high, detail, dhigh, dreads>>",
        "  /\\ overlay' = overlay \\cup {i}\n  /\\ held[i] = ver[i]\n  /\\ held' = [held EXCEPT ![i] = held[i] + 1] /\\ high' = [high EXCEPT ![i] = held[i] + 1]\n  /\\ UNCHANGED <<ver, phase, detail, dhigh, dreads>>",
      ),
  },
  {
    document: moves,
    name: "Keep a move's answer even when a newer frame came first",
    expectedRules: ["NeverBackwards"],
    mutate: (spec) =>
      spec.replace("THEN Hold(Newer(r.i, r.v))", "THEN Hold([held EXCEPT ![r.i] = r.v])"),
  },
  {
    document: moves,
    name: "Leave the peek as it was when its card moves on",
    expectedRules: ["PeekFollows"],
    mutate: (spec) =>
      spec.replace("  /\\ dreads' = Ask(h[1], detail, dreads)", "  /\\ dreads' = dreads"),
  },
  {
    document: moves,
    name: "Show a late peek read over a newer one",
    expectedRules: ["PeekNeverBackwards", "PeekFollows"],
    mutate: (spec) =>
      spec.replace(
        "/\\ detail' = Max(detail, s) /\\ dhigh'",
        "/\\ detail' = s /\\ dhigh'",
      ),
  },
  {
    document: history,
    name: "Let a card be dragged while the copy is not live",
    expectedRules: ["NoCrossHistory"],
    mutate: (spec) => spec.replace('  /\\ phase = "Live" /\\ req = 0', "  /\\ req = 0"),
  },
  {
    document: history,
    name: "Resume a feed whose cursor is ahead of a restored store",
    expectedRules: ["LiveIsCurrentHistory", "NoCrossHistory"],
    mutate: (spec) => spec.replace("IF inc = heldInc /\\ ~rewound", "IF inc = heldInc"),
  },
  {
    document: history,
    name: "Resume a feed from another incarnation",
    expectedRules: ["LiveIsCurrentHistory", "NoCrossHistory"],
    mutate: (spec) => spec.replace("IF inc = heldInc /\\ ~rewound", "IF ~rewound"),
  },
  {
    document: history,
    name: "Merge the new history's copy into the old one by version",
    expectedRules: ["HeldIsReal"],
    mutate: (spec) =>
      spec.replace(
        "/\\ held' = staged /\\ staged' = 0",
        "/\\ held' = (IF held > staged THEN held ELSE staged) /\\ staged' = 0",
      ),
  },
  {
    document: history,
    name: "Clear the board and page the new copy into it",
    expectedRules: ["NoEmptyPaint"],
    mutate: (spec) =>
      spec.replace(
        '     ELSE phase\' = "Staging"\n  /\\ UNCHANGED <<ver, epoch, inc, rewound, restores, held, heldInc, heldEpoch, staged, req, cross>>',
        '     ELSE phase\' = "Staging"\n  /\\ held\' = IF phase\' = "Staging" THEN 0 ELSE held\n  /\\ UNCHANGED <<ver, epoch, inc, rewound, restores, heldInc, heldEpoch, staged, req, cross>>',
      ),
  },
  {
    document: children,
    name: "Apply a child page answer from an earlier epoch",
    expectedRules: ["CompleteIsComplete"],
    mutate: (spec) =>
      spec.replace('IF answer.e # epoch \\/ list # "Reading"', 'IF list # "Reading"'),
  },
  {
    document: children,
    name: "Put a card read only by a child page on the board",
    expectedRules: ["NoBoardLeak"],
    mutate: (spec) =>
      spec.replace(
        "/\\ off' = IF held[i] = 0 THEN [off EXCEPT ![i] = TRUE] ELSE off",
        "/\\ off' = off",
      ),
  },
  {
    document: children,
    name: "Write a child page answer without the version check",
    expectedRules: ["ListNeverBackwards"],
    mutate: (spec) =>
      spec.replace(
        "/\\ Kept([held EXCEPT ![i] = Max(held[i], answer.s)])",
        "/\\ Kept([held EXCEPT ![i] = answer.s])",
      ),
  },
  {
    document: children,
    name: "Keep complete rows when the copy reloads",
    expectedRules: ["CompleteIsComplete"],
    mutate: (spec) =>
      spec.replace(
        'IF list = "Closed" THEN UNCHANGED <<list, epoch, lc>>',
        'IF list # "Reading" THEN UNCHANGED <<list, epoch, lc>>',
      ),
  },
  {
    document: children,
    name: "Keep the old parent when a frame moves a child",
    expectedRules: ["MembershipTrue"],
    mutate: (spec) =>
      spec.replace(
        "/\\ heldPar' = IF stamp[i] > held[i] THEN [heldPar EXCEPT ![i] = par[i]]\n                     ELSE heldPar",
        "/\\ heldPar' = heldPar",
      ),
  },
  {
    document: viewer,
    name: "Send while an answer to the same chat is still going",
    expectedRules: ["OneFlightPerChat"],
    mutate: (spec) =>
      spec.replace(
        "/\\ front # None /\\ Shown(listed, decided, front) /\\ ~Busy(front)",
        "/\\ front # None /\\ Shown(listed, decided, front)",
      ),
  },
  {
    document: viewer,
    name: "Keep offering an answered ask until the list drops it",
    expectedRules: ["AnsweredOnce"],
    mutate: (spec) =>
      spec.replace("/\\ decided' = decided \\cup {x.a}", "/\\ decided' = decided"),
  },
  {
    document: viewer,
    name: "Move to the next decision whenever any answer lands",
    expectedRules: ["NoStaleMove"],
    mutate: (spec) =>
      spec.replace(
        "IN /\\ front' = IF onIt THEN Advance(listed, decided', front)",
        "IN /\\ front' = IF x.a \\in decided' THEN Advance(listed, decided', front)",
      ),
  },
  {
    document: viewer,
    name: "Keep the front on a chat the list no longer shows",
    expectedRules: ["FrontShown"],
    mutate: (spec) =>
      spec.replace("IF f # None /\\ Shown(l, d, f) THEN f", "IF f # None THEN f"),
  },
  {
    document: viewer,
    name: "Send again an ask whose answer may have landed",
    expectedRules: ["AnsweredOnce"],
    mutate: (spec) => spec.replace("  /\\ listed[front] \\notin unsure\n", ""),
  },
  {
    document: answer,
    name: "Hold nothing after a sent answer",
    expectedRules: ["AtMostOneAnswer"],
    mutate: (spec) =>
      spec.replace(
        "/\\ held' = (IF listed = x.a THEN held \\cup {x.a} ELSE held)",
        "/\\ held' = held",
      ),
  },
  {
    document: answer,
    name: "Hold a sent answer even when a later read says it waits again",
    expectedRules: ["TimelineIsAView"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ held\' = {a \\in held: rec[a] # "waiting"}',
        "  /\\ held' = held",
      ),
  },
  {
    document: answer,
    name: "Hold an answer the list had already dropped",
    expectedRules: ["TimelineIsAView"],
    mutate: (spec) =>
      spec.replace(
        "/\\ held' = (IF listed = x.a THEN held \\cup {x.a} ELSE held)",
        "/\\ held' = held \\cup {x.a}",
      ),
  },
  {
    document: answer,
    name: "Send from the read record instead of the list",
    expectedRules: ["NoStaleAnswer"],
    mutate: (spec) =>
      spec.replace(
        "Shown(a) == listed = a /\\ a \\notin held",
        'Shown(a) == known[a] = "waiting" /\\ a \\notin held',
      ),
  },
  {
    document: answer,
    name: "Show the read record over the list",
    expectedRules: ["TimelineIsAView"],
    mutate: (spec) =>
      spec.replace(
        '  ELSE IF listed = a THEN "open"\n  ELSE CASE known[a] = "decided" -> "decided"',
        '  ELSE CASE known[a] = "decided" -> "decided"\n         [] listed = a -> "open"',
      ),
  },
  {
    document: answer,
    name: "Send again an answer whose fate is unknown",
    expectedRules: ["AtMostOneAnswer"],
    mutate: (spec) =>
      spec.replace(
        "/\\ ~Busy /\\ Shown(a) /\\ a \\notin unsure",
        "/\\ ~Busy /\\ Shown(a)",
      ),
  },
  {
    document: counts,
    name: "Count every project, not only those the person may read",
    expectedRules: ["NoLeak"],
    mutate: (spec) =>
      spec.replace(
        "Counted == [p \\in Projects |-> IF allowed[p] THEN open[p] ELSE Absent]",
        "Counted == [p \\in Projects |-> open[p]]",
      ),
  },
  {
    document: counts,
    name: "Keep the last list sent across a new subscription",
    expectedRules: ["QuietAgrees"],
    mutate: (spec) =>
      spec.replace(
        "/\\ told' = None /\\ dirty' = TRUE /\\ phase' = \"Opening\"",
        "/\\ told' = told /\\ dirty' = TRUE /\\ phase' = \"Opening\"",
      ),
  },
  {
    document: counts,
    name: "Let the timer run without a pass",
    expectedRules: ["QuietAgrees"],
    mutate: (spec) =>
      spec.replace(
        "/\\ dirty' = TRUE /\\ accessMoved' = FALSE",
        "/\\ dirty' = dirty /\\ accessMoved' = FALSE",
      ),
  },
  {
    document: counts,
    name: "Apply a list after the feed was refused",
    expectedRules: ["EndedShowsNothing"],
    mutate: (spec) => spec.replace('IF phase = "Live" /\\ m.s = mine', "IF m.s = mine"),
  },
  {
    document: counts,
    name: "Drop a list that arrives before its subscription is answered",
    expectedRules: ["QuietAgrees"],
    mutate: (spec) =>
      spec.replace(
        "THEN held' = m.c /\\ UNCHANGED shown",
        "THEN UNCHANGED <<shown, held>>",
      ),
  },
  {
    document: counts,
    name: "Resume the owner-wide feed instead of opening a fresh snapshot",
    expectedRules: ["CardsAgree"],
    mutate: (spec) =>
      spec.replace(
        "/\\ has' = allowed /\\ hidden' = {p \\in Projects : ~allowed[p]}",
        "/\\ has' = has /\\ hidden' = {}",
      ),
  },
  {
    document: counts,
    name: "Keep the feed open when a skipped project is readable again",
    expectedRules: ["CardsAgree"],
    mutate: (spec) =>
      spec.replace("Regranted == \\E p \\in hidden : allowed[p]", "Regranted == FALSE"),
  },
  {
    document: pages,
    name: "Send a question's answer before every page is decided",
    expectedRules: ["WholeAnswer"],
    mutate: (spec) =>
      spec.replace(
        "/\\ Shown /\\ flight = 0 /\\ listed \\notin unsure /\\ Whole(listed)",
        "/\\ Shown /\\ flight = 0 /\\ listed \\notin unsure",
      ),
  },
  {
    document: pages,
    name: "Let Change take a page back while the answer is going",
    expectedRules: ["WholeAnswer"],
    mutate: (spec) =>
      spec.replace(
        "/\\ Shown /\\ flight # listed /\\ <<listed, p>> \\in locks",
        "/\\ Shown /\\ <<listed, p>> \\in locks",
      ),
  },
  {
    document: pages,
    name: "Let go of a going answer's pages when the list moves",
    expectedRules: ["WholeAnswer"],
    mutate: (spec) =>
      spec.replace("l[1] = waiting \\/ l[1] = flight}", "l[1] = waiting}"),
  },
  {
    document: pages,
    name: "Keep offering an answered question",
    expectedRules: ["AnsweredOnce"],
    mutate: (spec) =>
      spec.replace("/\\ decided' = decided \\cup {flight}", "/\\ decided' = decided"),
  },
  {
    document: pages,
    name: "Skip a question after an answer to it may have arrived",
    expectedRules: ["AnsweredOnce"],
    mutate: (spec) =>
      spec.replace(
        "/\\ Shown /\\ flight = 0 /\\ listed \\notin unsure\n  /\\ flight' = listed /\\ skip' = TRUE",
        "/\\ Shown /\\ flight = 0\n  /\\ flight' = listed /\\ skip' = TRUE",
      ),
  },
  {
    document: pages,
    name: "Send again after an unknown outcome",
    expectedRules: ["AnsweredOnce"],
    mutate: (spec) =>
      spec.replace(
        "/\\ Shown /\\ flight = 0 /\\ listed \\notin unsure /\\ Whole(listed)",
        "/\\ Shown /\\ flight = 0 /\\ Whole(listed)",
      ),
  },

  {
    document: discussion,
    name: "Paint any reply for the open issue, not only the latest request's",
    expectedRules: ["AnswerMatchesRequest"],
    mutate: (spec) =>
      spec.replace(
        'Current(m) == m.req = view.req /\\ m.src = source /\\ view.state = "Loading"',
        'Current(m) == m.src = source /\\ view.state = "Loading"',
      ),
  },
  {
    document: discussion,
    name: "Keep the discussion when the project switches source",
    expectedRules: ["ShownIsCurrentSource"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ source' = source + 1\n  /\\ view' = Closed",
        "  /\\ source' = source + 1\n  /\\ view' = view",
      ),
  },
  {
    document: discussion,
    name: "Answer a discussion after access was withdrawn",
    expectedRules: ["ShownWasAuthorized"],
    mutate: (spec) => spec.replace('       /\\ kind = "ok" => access\n', ""),
  },
  {
    document: discussion,
    name: "Keep the old comments while the refreshed read loads",
    expectedRules: ["ContentOnlyWhenShown"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ view' = [state |-> "Loading", req |-> seq + 1, from |-> 0, src |-> source,
              count |-> 0, auth |-> TRUE]`,
        `  /\\ view' = [state |-> "Loading", req |-> seq + 1, from |-> 0, src |-> source,
              count |-> v.count, auth |-> TRUE]`,
      ),
  },
  {
    document: discussion,
    name: "Show an issue with no comments as a discussion",
    expectedRules: ["ShownHasComments"],
    mutate: (spec) =>
      spec.replace(
        'CASE m.kind = "ok" /\\ m.count = 0 -> "Empty"',
        'CASE m.kind = "none" -> "Empty"',
      ),
  },
  {
    document: discussion,
    name: "Keep the discussion painted while the window is hidden",
    expectedRules: ["HiddenHoldsNothing"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ IF view.state \\in {"Loading", "Shown", "Empty"} THEN Ask(view) ELSE UNCHANGED <<seq, view>>\n',
        "  /\\ UNCHANGED <<seq, view>>\n",
      ),
  },
  {
    document: "desktop-provider-slot",
    name: "Send a slot page's write to the issue the page names",
    expectedRules: ["SentToItsOwnIssue"],
    mutate: (spec) =>
      spec.replace(
        "target |-> a.issue, src |-> a.src",
        "target |-> a.target, src |-> a.src",
      ),
  },
  {
    document: "desktop-provider-slot",
    name: "Let a slot page call any provider tool",
    expectedRules: ["SentOnlyWrites"],
    mutate: (spec) => spec.replace("Admit(a) == a.tool \\in Writes /\\ ", "Admit(a) == "),
  },
  {
    document: "desktop-provider-slot",
    name: "Admit a call from a page that was closed, replaced, or opened under an ended source or grant",
    expectedRules: ["SentFromLivePage", "SentToItsOwnIssue", "SentWithinGrant"],
    mutate: (spec) =>
      spec.replace('/\\ slot.state = "Shown" /\\ a.page = slot.page', "/\\ TRUE"),
  },
  {
    document: "desktop-provider-slot",
    name: "Keep showing the version the page opened with after the issue changed",
    expectedRules: ["ShownIsCurrent"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ slot\' = IF slot.state = "Shown" THEN [slot EXCEPT !.ver = version + 1] ELSE slot\n  /\\ UNCHANGED <<source, access, pages, asks, sent>>',
        "  /\\ UNCHANGED <<slot, source, access, pages, asks, sent>>",
      ),
  },
  {
    document: "desktop-provider-slot",
    name: "Keep a slot page open after access ended",
    expectedRules: ["ShownOnlyWithAccess"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ access /\\ access' = FALSE\n  /\\ slot' = Closed\n  /\\ UNCHANGED <<version, source, pages, asks, sent>>",
        "  /\\ access /\\ access' = FALSE\n  /\\ UNCHANGED <<version, source, pages, slot, asks, sent>>",
      ),
  },
  {
    document: "desktop-provider-slot-view",
    name: "Paint any answer for the slot, not only the newest request's",
    expectedRules: ["PaintedIsTold"],
    mutate: (spec) => spec.replace("/\\ m.req = slot.req /\\ m.fence", "/\\ m.fence"),
  },
  {
    document: "desktop-provider-slot-view",
    name: "Paint an answer from past a fence the window was not told of",
    expectedRules: ["PaintedIsTold"],
    mutate: (spec) => spec.replace(" /\\ m.fence = slot.fence\n", "\n"),
  },
  {
    document: "desktop-provider-slot-view",
    name: "Keep the painted page when a newer issue version is told",
    expectedRules: ["PaintedIsTold"],
    mutate: (spec) =>
      spec.replace(
        "ELSE IF Now.ver > slot.ver",
        "ELSE IF FALSE",
      ),
  },
  {
    document: "desktop-provider-slot-view",
    name: "Keep the slot open past a source switch or lost access",
    expectedRules: ["PaintedIsTold"],
    mutate: (spec) =>
      spec.replace(
        "THEN slot' = Closed /\\ UNCHANGED <<seq, reads>>",
        "THEN UNCHANGED <<slot, seq, reads>>",
      ),
  },
  {
    document: "desktop-provider-slot-view",
    name: "Show a page whatever the answer said",
    expectedRules: ["PaintedMatchesOffer"],
    mutate: (spec) =>
      spec.replace('state |-> IF m.page = "none" THEN "Plain" ELSE "Shown"', 'state |-> "Shown"'),
  },
]
