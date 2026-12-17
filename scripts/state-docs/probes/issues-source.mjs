export const probes = [
  {
    document: "gateway-issue-source-sync",
    name: "Keep no unique index on mirrors in the store",
    expectedRules: ["OneMirrorEach"],
    mutate: (spec) => spec.replace("Free(o) == mirrors[o] = 0", "Free(o) == TRUE"),
  },
  {
    document: "gateway-issue-source-sync",
    name: "Take a run's writes after the source changed",
    expectedRules: ["NoCrossRepoWrite"],
    mutate: (spec) => spec.replace("Fresh == srcVer = readVer", "Fresh == TRUE"),
  },
  {
    document: "gateway-issue-source-sync",
    name: "Fence a run on the repository name, not the source version",
    expectedRules: ["MarkMatchesRead"],
    mutate: (spec) =>
      spec.replace("Fresh == srcVer = readVer", "Fresh == source = readRepo"),
  },
  {
    document: "gateway-issue-source-sync",
    name: "Check the source before the create's own transaction",
    expectedRules: ["NoOwnTopLevelInTrackedProject"],
    mutate: (spec) =>
      spec.replace('Admits == source = "nessa"', 'Admits == saw = "nessa"'),
  },
  {
    document: "gateway-issue-source-sync",
    name: "Store the new project's source armed, not pending",
    expectedRules: ["NoWriteWithoutProject"],
    mutate: (spec) =>
      spec
        .replace(
          `    /\\ row' = "pending" /\\ source' = "A" /\\ srcVer' = srcVer + 1
    /\\ listedCurrent' = FALSE
    /\\ UNCHANGED <<chan, mirrors, Runner, synced, person, saw, events, Flags>>`,
          `    /\\ row' = "armed" /\\ source' = "A" /\\ srcVer' = srcVer + 1
    /\\ listedCurrent' = FALSE /\\ Wake
    /\\ UNCHANGED <<chan, mirrors, readVer, readRepo, listed, work, synced, person, saw,
                   events, Flags>>`,
        )
        .replace(
          `    /\\ chan = "none" /\\ row = "pending"
    /\\ chan'`,
          `    /\\ chan = "none" /\\ row \\in {"pending", "armed"}
    /\\ chan'`,
        )
        .replace(
          `    /\\ chan = "refused" /\\ row = "pending"`,
          `    /\\ chan = "refused" /\\ row \\in {"pending", "armed"}`,
        ),
  },
  {
    document: "gateway-issue-source-sync",
    name: "Make the channel before storing its source",
    expectedRules: ["VisibleHasSource"],
    mutate: (spec) =>
      spec.replace(
        `    /\\ chan = "none" /\\ row = "pending"
    /\\ chan'`,
        `    /\\ chan = "none"
    /\\ chan'`,
      ),
  },
  {
    document: "gateway-issue-source-sync",
    name: "Drop a trigger that arrives while a run applies its read",
    expectedRules: ["NoLostTrigger"],
    mutate: (spec) =>
      spec.replace(
        "ELSE again' = TRUE /\\ UNCHANGED run",
        "ELSE UNCHANGED <<run, again>>",
      ),
  },
  {
    document: "gateway-issue-mirror-follow",
    name: "Reopen a listed issue whose mirror is closed, changed on GitHub or not",
    expectedRules: ["NoUndoNessaMove"],
    mutate: (spec) =>
      spec.replace(
        'reopen == Transition /\\ snap = "open" /\\ mstatus = "closed"',
        'reopen == snap = "open" /\\ mstatus = "closed"',
      ),
  },
  {
    document: "gateway-issue-mirror-follow",
    name: "Sweep closes a mirror GitHub shows closed",
    expectedRules: ["NoUndoNessaMove"],
    mutate: (spec) => spec.replace('Gone == ans = "missing"', 'Gone == ans # "open"'),
  },
  {
    document: "gateway-issue-mirror-follow",
    name: "Take a missing issue as gone without reading the repository after it",
    expectedRules: ["NoWrongClose"],
    mutate: (spec) => spec.replace("RepoReadable == repoAfter", "RepoReadable == TRUE"),
  },
  {
    document: "gateway-issue-mirror-follow",
    name: "Close an open mirror the read did not list, without its own answer",
    expectedRules: ["NoWrongClose"],
    mutate: (spec) => spec.replace('Gone == ans = "missing"', 'Gone == snap # "open"'),
  },
  {
    document: "gateway-issue-mirror-follow",
    name: "Key links by the repository's name",
    expectedRules: ["OneMirrorEach"],
    mutate: (spec) => spec.replace('KeyOf(n) == "id"', "KeyOf(n) == n"),
  },
  {
    document: "gateway-issue-mirror-follow",
    name: "Move the cursor to now, not to the listed change",
    expectedRules: ["CursorHonest"],
    mutate: (spec) =>
      spec.replace("    /\\ cursor' = snapVer\n", "    /\\ cursor' = ghVer\n"),
  },
  {
    document: "gateway-provider-mirror-sync",
    name: "Commit a change page without the scope epoch or cursor fence",
    expectedRules: ["RemovalOnlyFromEvidence"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ p.epoch = epoch[p.scope]\n  /\\ IF p.kind = "change" THEN ~scanning[p.scope] /\\ p.base = cursor[p.scope]',
        '  /\\ IF p.kind = "change" THEN ~scanning[p.scope]',
      ),
  },

  {
    document: "gateway-provider-mirror-sync",
    name: "Mint a new issue for every shareable put of a handle",
    expectedRules: ["IdsAreStable", "KnownKeepsItsId"],
    mutate: (spec) =>
      spec.replace(
        "IF h \\in DOMAIN puts /\\ ~puts[h] /\\ ~links[h].known",
        "IF h \\in DOMAIN puts /\\ ~puts[h] /\\ mints[h] < 2",
      ),
  },

  {
    document: "gateway-provider-mirror-sync",
    name: "Close saved mirrors when the cursor expires, before the scan finishes",
    expectedRules: ["RemovalOnlyFromEvidence"],
    mutate: (spec) =>
      spec.replace(
        "    /\\ bumps' = bumps + 1\n    /\\ UNCHANGED <<upstream, local, logs, cursor, links, mints, inflight, following, owed, gone>>",
        "    /\\ bumps' = bumps + 1\n    /\\ links' = [h \\in Handles |-> [links[h] EXCEPT !.shared = FALSE]]\n    /\\ UNCHANGED <<upstream, local, logs, cursor, mints, inflight, following, owed, gone>>",
      ),
  },
  {
    document: "gateway-provider-mirror-sync",
    name: "Keep a mirror open when its item turns local-only",
    expectedRules: ["CaughtUpMatchesUpstream"],
    mutate: (spec) =>
      spec.replace(
        "THEN [known |-> links[h].known \\/ ~puts[h], at |-> s, shared |-> ~puts[h]]",
        "THEN [known |-> links[h].known \\/ ~puts[h], at |-> s, shared |-> ~puts[h] \\/ links[h].shared]",
      ),
  },
  {
    document: "gateway-provider-mirror-sync",
    name: "Serve nothing for a revoked scope but keep its saved mirrors",
    expectedRules: ["RevokedKeepsNothing"],
    mutate: (spec) =>
      spec.replace(
        "                   IF links[h].shared /\\ links[h].at = s\n                     THEN [links[h] EXCEPT !.shared = FALSE] ELSE links[h]]",
        "                   links[h]]",
      ),
  },
  {
    document: "gateway-provider-mirror-sync",
    name: "Withdraw a revoked scope's mirrors but let its page in flight commit",
    expectedRules: ["RevokedKeepsNothing"],
    mutate: (spec) =>
      spec.replace(
        "    /\\ lost' = [h \\in Handles |-> lost[h] \\/ (links[h].shared /\\ links[h].at = s)]\n    /\\ epoch' = [epoch EXCEPT ![s] = @ + 1]\n    /\\ scanning' = [scanning EXCEPT ![s] = TRUE]\n    /\\ UNCHANGED <<upstream, local, logs, cursor, mints, inflight,",
        "    /\\ lost' = [h \\in Handles |-> lost[h] \\/ (links[h].shared /\\ links[h].at = s)]\n    /\\ UNCHANGED <<epoch, scanning>>\n    /\\ UNCHANGED <<upstream, local, logs, cursor, mints, inflight,",
      ),
  },
  {
    document: "gateway-provider-scopes",
    name: "Keep the other handle's mirror open when a put takes its address",
    expectedRules: ["ActiveAddressesUnique"],
    mutate: (spec) =>
      spec.replace(
        "     ELSE IF DOMAIN puts # {} /\\ links[h].at = s THEN [links[h] EXCEPT !.shared = FALSE]\n",
        "",
      ),
  },
  {
    document: "gateway-provider-scopes",
    name: "Move a mirror to its new scope without rescanning the scope it left",
    expectedRules: ["CaughtUpMatchesUpstream"],
    mutate: (spec) =>
      spec.replace(
        "  {links[h].at : h \\in {x \\in DOMAIN puts: links[x].at # None /\\ links[x].at # s}}",
        "  {}",
      ),
  },
  {
    document: "gateway-provider-scopes",
    name: "Close a mirror on a removal or scan of a scope it no longer sits in",
    expectedRules: ["CaughtUpMatchesUpstream"],
    mutate: (spec) =>
      spec.replace(
        "  IN Apply(p, puts, {h \\in Handles: h \\notin listed /\\ links[h].at = p.scope}, p.base)",
        "  IN Apply(p, puts, {h \\in Handles: h \\notin listed /\\ links[h].known}, p.base)",
      ),
  },

  {
    document: "gateway-provider-writes",
    name: "Retry a comment after its reply was lost",
    expectedRules: ["CommentPostedAtMostOnce", "AppliedIsTrue", "DeniedSentNothing"],
    mutate: (spec) =>
      spec.replace(`  /\\ receipt' = "unknown"\n`, `  /\\ receipt' = "intended"\n`),
  },
  {
    document: "gateway-provider-writes",
    name: "Resend a dispatched comment after a restart",
    expectedRules: ["CommentPostedAtMostOnce", "AppliedIsTrue", "DeniedSentNothing"],
    mutate: (spec) =>
      spec.replace(
        `receipt' = IF receipt = "dispatched" THEN "unknown" ELSE receipt`,
        `receipt' = IF receipt = "dispatched" THEN "intended" ELSE receipt`,
      ),
  },
  {
    document: "gateway-provider-writes",
    name: "Post a comment for an intent the provider has already seen",
    expectedRules: ["CommentPostedAtMostOnce", "AppliedIsTrue"],
    mutate: (spec) => spec.replace(`  /\\ IF ledger = "none"\n`, `  /\\ IF ~posting\n`),
  },
  {
    document: "gateway-provider-writes",
    name: "Say applied before the provider answered",
    expectedRules: ["AppliedIsTrue"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ reply /\\ receipt = "dispatched"`,
        `  /\\ receipt = "dispatched"`,
      ),
  },
  {
    document: "gateway-provider-writes",
    name: "Send a denied comment anyway",
    expectedRules: ["DeniedSentNothing"],
    mutate: (spec) =>
      spec.replace(
        `ELSE /\\ receipt' = "denied"\n            /\\ UNCHANGED sent`,
        `ELSE /\\ receipt' = "denied"\n            /\\ sent' = sent + 1`,
      ),
  },
  {
    document: "gateway-provider-reactions",
    name: "Send a newer reaction while an older one is in flight",
    expectedRules: ["OneWriteAtATime"],
    mutate: (spec) =>
      spec.replace(
        "/\\ known /\\ owed /\\ flight = {} /\\ sends <= MaxToggles\n  /\\ flight' = {[on |-> desired, landed |-> FALSE]}",
        "/\\ known /\\ owed /\\ Cardinality(flight) < 2 /\\ sends <= MaxToggles\n  /\\ flight' = flight \\cup {[on |-> desired, landed |-> FALSE]}",
      ),
  },
  {
    document: "gateway-provider-reactions",
    name: "Trust the reaction state from before a restart",
    expectedRules: ["KnownIsTrue"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ effects' = Orphaned\n  /\\ known' = FALSE\n  /\\ UNCHANGED <<desired, shown, actual, owed, toggles, sends>>",
        "  /\\ effects' = Orphaned\n  /\\ UNCHANGED <<desired, shown, actual, known, owed, toggles, sends>>",
      ),
  },
  {
    document: "gateway-provider-reactions",
    name: "Resend a reaction by itself after its reply was lost",
    expectedRules: ["NoAutoResend"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ known' = FALSE\n  /\\ UNCHANGED <<desired, shown, actual, owed, toggles, sends, restarts>>",
        "  /\\ known' = FALSE\n  /\\ owed' = TRUE\n  /\\ UNCHANGED <<desired, shown, actual, toggles, sends, restarts>>",
      ),
  },
  {
    document: "gateway-provider-reactions",
    name: "Ignore a late effect of a request whose reply was lost",
    expectedRules: ["KnownIsTrue"],
    mutate: (spec) =>
      spec.replace(
        "    /\\ known' = IF e.orphan THEN FALSE ELSE known\n    /\\ UNCHANGED <<desired, shown, owed, toggles, sends, restarts>>",
        "    /\\ UNCHANGED <<desired, shown, known, owed, toggles, sends, restarts>>",
      ),
  },
  {
    document: "gateway-provider-sign-in",
    name: "Save a device-flow sign-in whatever happened since it started",
    expectedRules: ["NoStaleSave"],
    mutate: (spec) => spec.replace("  /\\ IF store.gen = t.start\n", "  /\\ IF TRUE\n"),
  },
  {
    document: "gateway-provider-sign-in",
    name: "Forget the generation when signing out",
    expectedRules: ["NoStaleSave"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ store' = [gen |-> store.gen + 1, who |-> None, tok |-> 0]",
        "  /\\ store' = [gen |-> 0, who |-> None, tok |-> 0]",
      ),
  },
  {
    document: "gateway-provider-sign-in",
    name: "Send a request with whatever sign-in is stored now",
    expectedRules: ["WrittenAsInitiator"],
    mutate: (spec) =>
      spec.replace("  /\\ IF store.gen = op.auth /\\ store.who # None\n", "  /\\ IF store.who # None\n"),
  },
  {
    document: "gateway-provider-sign-in",
    name: "Refresh a token without checking the generation",
    expectedRules: ["NoStaleSave"],
    mutate: (spec) =>
      spec.replace("  /\\ IF store.gen = op.auth\n       THEN LET", "  /\\ IF store.who # None\n       THEN LET"),
  },
]
