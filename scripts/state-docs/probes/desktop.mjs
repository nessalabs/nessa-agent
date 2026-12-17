// Finite negative controls for desktop owners and the two local attachment UI owners.
// Each mutation removes one load-bearing identity, admission, publication or evidence rule.
// Expected invariant names come from pinned TLC counterexamples; the harness checks them again.
import { uncertainStop } from "./desktop-capture.mjs"

export const probes = [
  {
    document: uncertainStop.document,
    name: uncertainStop.name,
    expectedRules: uncertainStop.expectedRules,
    mutate: (spec) => spec.replace(uncertainStop.before, uncertainStop.after),
  },
  {
    document: "desktop-workspace-start-a-workspace-session-send-and-retry",
    name: "Admit a second row with the first row's ID",
    expectedRules: ["UniqueLiveRows", "ExactReceiptSettlement"],
    mutate: (spec) =>
      spec.replace("~Held(id) /\\ matched /\\ hasPayload", "matched /\\ hasPayload"),
  },
  {
    document: "desktop-workspace-start-a-workspace-session-send-and-retry",
    name: "Leave selected whitespace behind when attachments are sent",
    expectedRules: ["ConsumeSelectedInput"],
    mutate: (spec) =>
      spec.replace("!.draft = 0, !.attached", "!.draft = s.draft, !.attached"),
  },
  {
    document: "desktop-workspace-start-a-workspace-session-send-and-retry",
    name: "Admit a stale whitespace selection",
    expectedRules: ["EligibleSelectionOnly"],
    mutate: (spec) =>
      spec.replace("~Held(id) /\\ matched /\\ hasPayload", "~Held(id) /\\ hasPayload"),
  },
  {
    document: "desktop-workspace-start-a-workspace-session-send-and-retry",
    name: "Admit whitespace without attachments",
    expectedRules: ["EligibleSelectionOnly"],
    mutate: (spec) =>
      spec.replace("~Held(id) /\\ matched /\\ hasPayload", "~Held(id) /\\ matched"),
  },
  {
    document: "desktop-workspace-start-a-workspace-session-send-and-retry",
    name: "Consume the selected input even though its message ID is refused",
    expectedRules: ["RefusalKeepsInput"],
    mutate: (spec) =>
      spec.replace(
        '!.decision = "NotAsked", !.offered = Input',
        '!.decision = "NotAsked", !.offered = Input, !.draft = IF Held(id) THEN 0 ELSE @, !.attached = IF Held(id) THEN FALSE ELSE @',
      ),
  },
  {
    document: "desktop-gateway-entry",
    name: "Show an older mount's connection that opened again on its own",
    expectedRules: ["ShowsNewest"],
    mutate: (spec) =>
      spec.replace(
        "IF Current(mounts[m]) THEN Apply(a, m = Len(mounts)) ELSE UNCHANGED vars",
        "Apply(a, m = Len(mounts))",
      ),
  },
  {
    document: "desktop-gateway-entry",
    name: "Make a new mount without a new version",
    expectedRules: ["ShowsNewest"],
    mutate: (spec) =>
      spec.replace(
        "Remount == /\\ gen < MaxGen /\\ gen' = gen + 1 /\\ phase' = \"Connecting\"\n           /\\ mounts' = Append(mounts, gen + 1)",
        "Remount == /\\ Len(mounts) <= MaxGen /\\ gen' = gen /\\ phase' = \"Connecting\"\n           /\\ mounts' = Append(mounts, gen)",
      ),
  },
  {
    document: "desktop-gateway-entry",
    name: "Let a late open move a refused entry",
    expectedRules: ["RefusalHolds"],
    mutate: (spec) =>
      spec.replace(
        'CASE a = "connected" /\\ phase \\in Trying ->',
        'CASE a = "connected" /\\ phase \\in Trying \\cup {"Refused", "WrongGateway"} ->',
      ),
  },
  {
    document: "desktop-gateway-entry",
    name: "Offer Reconnect on refused credentials",
    expectedRules: ["RefusalHolds"],
    mutate: (spec) =>
      spec.replace('/\\ phase \\notin {"Refused", "Busy"}', '/\\ phase # "Busy"'),
  },
  {
    document: "desktop-gateway-entry",
    name: "Keep the mount after a failed stop whose connection dropped",
    expectedRules: ["ShowsNewest"],
    mutate: (spec) =>
      spec.replace('\\/ linked /\\ phase\' = "Connected"', '\\/ phase\' = "Connected"'),
  },
  {
    document: "desktop-gateway-entry",
    name: "Retry credentials refused while a wake or sleep was carried out",
    expectedRules: ["RefusalHolds"],
    mutate: (spec) =>
      spec.replace('IF refusal = "auth"\n     THEN', "IF FALSE\n     THEN"),
  },
  {
    document: "desktop-gateway-entry-cloud-box",
    name: "Apply a lookup that went out before a wake or sleep started",
    expectedRules: ["AsleepMeansAsleep"],
    mutate: (spec) =>
      spec.replace("IF ~j.stale THEN Apply(j.ans", "IF TRUE THEN Apply(j.ans"),
  },
  {
    document: "desktop-gateway-entry-cloud-box",
    name: "Wake a box that never answers without a limit",
    expectedRules: ["AutoWakesBounded"],
    mutate: (spec) => spec.replace("IF autoWakes < AutoWakes", "IF TRUE"),
  },
  {
    document: "desktop-gateway-entry-cloud-box",
    name: "Offer Sleep while a wake is carried out",
    expectedRules: ["OneEffect"],
    mutate: (spec) =>
      spec.replace(
        "PressSleep ==\n  /\\ phase \\in Trying",
        'PressSleep ==\n  /\\ phase \\in Trying \\cup {"Waking"}',
      ),
  },
  {
    document: "desktop-gateway-entry-cloud-box",
    name: "Offer Wake while a sleep is carried out",
    expectedRules: ["OneEffect"],
    mutate: (spec) =>
      spec.replace(
        'PressWake ==\n  /\\ phase \\in Phases \\ {"Waking", "Stopping"}',
        'PressWake ==\n  /\\ phase \\in Phases \\ {"Waking"}',
      ),
  },
  {
    document: "desktop-gateway-entry-cloud-box",
    name: "Offer Reconnect while a wake is carried out",
    expectedRules: ["AsleepMeansAsleep"],
    // Pairing again plays no part in this break; it is left out only to
    // keep the broken model inside the checker's state limit.
    mutate: (spec) =>
      spec
        .replace(
          'PressReconnect ==\n  /\\ phase \\notin {"Waking", "Stopping"}',
          'PressReconnect ==\n  /\\ phase # "Stopping"',
        )
        .replace("\\/ PressReconnect \\/ PressRepair", "\\/ PressReconnect"),
  },
  {
    document: "desktop-gateway-entry-cloud-box",
    name: "Pair the gateway again while a wake or sleep is carried out",
    expectedRules: ["OneEffect"],
    mutate: (spec) =>
      spec.replace(
        'PressRepair ==\n  /\\ phase \\notin {"Waking", "Stopping"}\n',
        "PressRepair ==\n",
      ),
  },
  {
    document: "desktop-gateway-entry-cloud-box",
    name: "Send a second lookup while one is out",
    expectedRules: ["TwoAtMost"],
    mutate: (spec) =>
      spec.replace(
        'IF \\E j \\in js: j.kind = "lookup" THEN js ELSE',
        "IF FALSE THEN js ELSE",
      ),
  },
  {
    document: "desktop-terminal-views",
    name: "Let a view other than the owner resize the terminal",
    expectedRules: ["OnlyOwnerResizes", "SizeFollowsOwner"],
    mutate: (spec) =>
      spec.replace(
        "ELSE UNCHANGED <<seq, sizeAt, queue, size, resizedByOwner>>",
        "ELSE /\\ Publish(f) /\\ size' = f /\\ resizedByOwner' = FALSE",
      ),
  },
  {
    document: "desktop-terminal-views",
    name: "Keep size ownership when its view closes",
    expectedRules: ["OwnerAttached"],
    mutate: (spec) => spec.replace("IF owner = v THEN None ELSE owner", "owner"),
  },
  {
    document: "desktop-terminal-views",
    name: "Queue an old checkpoint after delivering the latest terminal frame",
    expectedRules: ["QueueAhead"],
    mutate: (spec) =>
      spec.replace(
        "Tail(queue[v])",
        [
          "IF Head(queue[v]).seq = MaxSeq /\\ v = owner /\\ attached = Views",
          "   /\\ shown[v].seq = MaxSeq - 1",
          "   /\\ (\\A w \\in Views \\ {v} : shown[w].seq = MaxSeq)",
          "   /\\ (\\A w \\in Views : fit[w] = StartFit)",
          "   /\\ (\\A n \\in 0..MaxSeq : sizeAt[n] = StartFit)",
          "THEN <<Frame(0)>> ELSE Tail(queue[v])",
        ].join("\n                     "),
      ),
  },
  {
    document: "desktop-mcp-app-view",
    name: "AppMount safety weakening",
    expectedRules: ["InlineCannotTeardown"],
    mutate: (spec) => spec.replace('place # "inline"', "TRUE"),
  },
  {
    document: "desktop-create-channel",
    name: "ChannelOpening safety weakening",
    expectedRules: ["NavigationOwner"],
    mutate: (spec) =>
      spec.replace("IF owner = opening THEN owner ELSE navigated", "owner"),
  },
  {
    document: "desktop-workspace-fold-reveal-and-resize-side-columns",
    name: "ColumnChoice safety weakening",
    expectedRules: ["FitPreservesChoice"],
    mutate: (spec) => spec.replace("UNCHANGED wanted", "wanted' = TRUE"),
  },
  {
    document: "desktop-chat-compose-and-send-the-first-message",
    name: "ComposerObservation safety weakening",
    expectedRules: ["StaleCallbackPreservesReplacement"],
    mutate: (spec) => spec.replace("IF reply = observation THEN 0 ELSE observation", "0"),
  },
  {
    document: "desktop-workspace-open-dismiss-and-reopen-the-desktop-window",
    name: "DesktopWindowOrdering safety weakening",
    expectedRules: ["DockBeforeShow"],
    mutate: (spec) => spec.replace("dock' = TRUE", "dock' = FALSE"),
  },
  {
    document: "desktop-workspace-open-dismiss-and-reopen-the-desktop-window",
    name: "Hide on send without renderer delivery",
    expectedRules: ["HideNeedsLiveAck"],
    mutate: (spec) =>
      spec.replace(
        '!.phase = "Waiting", !.id = @ + 1',
        '!.phase = "Hidden", !.id = @ + 1, !.hideIssued = TRUE',
      ),
  },
  {
    document: "desktop-workspace-open-dismiss-and-reopen-the-desktop-window",
    name: "Hide after the deadline without an acknowledgment",
    expectedRules: ["HideNeedsLiveAck"],
    mutate: (spec) =>
      spec.replace(
        '!.phase = "Failed", !.pending = NoToken, !.conflict = reason',
        '!.phase = "Failed", !.pending = NoToken, !.conflict = reason, !.hideIssued = (reason = "Timeout")',
      ),
  },
  {
    document: "desktop-workspace-open-dismiss-and-reopen-the-desktop-window",
    name: "Use an older close acknowledgment for a new flight",
    expectedRules: ["HideNeedsLiveAck"],
    mutate: (spec) => spec.replace("reply.id = r.pending.id", "TRUE"),
  },
  {
    document: "desktop-workspace-open-dismiss-and-reopen-the-desktop-window",
    name: "Use an acknowledgment from before reopen",
    expectedRules: ["HideNeedsLiveAck"],
    mutate: (spec) => spec.replace("reply.scope.opened = r.scope.opened", "TRUE"),
  },
  {
    document: "desktop-workspace-open-dismiss-and-reopen-the-desktop-window",
    name: "Use an acknowledgment from the document replaced on reload",
    expectedRules: ["HideNeedsLiveAck"],
    mutate: (spec) => spec.replace("reply.scope.doc = r.scope.doc", "TRUE"),
  },
  {
    document: "desktop-workspace-open-dismiss-and-reopen-the-desktop-window",
    name: "Accept an exact current payload from the retired native sender",
    expectedRules: ["HideNeedsNativeSender"],
    mutate: (spec) => spec.replace("sender = r.scope.doc", "TRUE"),
  },
  {
    document: "desktop-workspace-open-dismiss-and-reopen-the-desktop-window",
    name: "Consume an acknowledgment but defer the native hide attempt",
    expectedRules: ["NoDeferredHide"],
    mutate: (spec) =>
      spec.replace(
        "!.acceptedSender = sender, !.hideIssued = TRUE",
        "!.acceptedSender = sender, !.hideIssued = FALSE",
      ),
  },
  {
    document: "desktop-workspace-open-dismiss-and-reopen-the-desktop-window",
    name: "A canceled permission request counts as confirmed quiescence",
    expectedRules: ["AckNeedsPhysicalClear"],
    mutate: (spec) =>
      spec.replace(
        'r.prepared # NoToken /\\ r.retired /\\ r.physical = "Clear"',
        'r.prepared # NoToken /\\ r.retired /\\ r.physical \\in {"Clear", "Canceled"}',
      ),
  },
  {
    document: "desktop-workspace-open-dismiss-and-reopen-the-desktop-window",
    name: "Treat an expired Close as terminal permission cleanup",
    expectedRules: ["PermissionClearRequiresProof"],
    mutate: (spec) =>
      spec.replace(
        '!.phase = "Failed", !.pending = NoToken, !.conflict = reason',
        '!.phase = "Failed", !.pending = NoToken, !.conflict = reason, !.physical = "Clear"',
      ),
  },
  {
    document: "desktop-workspace-open-dismiss-and-reopen-the-desktop-window",
    name: "Grant the replacement document while old permission is unresolved",
    expectedRules: ["ReplacementGrantRequiresClear"],
    mutate: (spec) =>
      spec.replace(
        'r.renderer # r.scope /\\ r.physical = "Clear"',
        "r.renderer # r.scope",
      ),
  },
  {
    document: "desktop-workspace-open-dismiss-and-reopen-the-desktop-window",
    name: "Grant the newer open without retiring its predecessor's eligible final",
    expectedRules: ["NoPriorFinalAfterOpenGrant"],
    mutate: (spec) =>
      spec.replace(
        "!.renderer = r.scope, !.retired = FALSE, !.result = FALSE",
        "!.renderer = r.scope, !.retired = FALSE",
      ),
  },
  {
    document: "desktop-workspace-open-dismiss-and-reopen-the-desktop-window",
    name: "Apply a final dispatched after renderer retirement",
    expectedRules: ["NoRetiredWrite"],
    mutate: (spec) =>
      spec.replace(
        'IF r.retired THEN "Discarded"',
        'IF r.retired THEN "AfterRetirement"',
      ),
  },
  {
    document: "desktop-workspace-open-dismiss-and-reopen-the-desktop-window",
    name: "Admit a new attempt after retirement without a verified open",
    expectedRules: ["NoEarlyReadmission"],
    mutate: (spec) =>
      spec.replace(
        "admitted == ~r.retired /\\ r.renderer = r.scope",
        "admitted == r.renderer = r.scope",
      ),
  },
  {
    document: "desktop-linked-devices",
    name: "DeviceApprovalDisplay safety weakening",
    expectedRules: ["ExactKeyApproval"],
    mutate: (spec) => spec.replace("fingerprint /\\ ~pending", "TRUE /\\ ~pending"),
  },
  {
    document: "desktop-devices-dashboard",
    name: "DevicesMount safety weakening",
    expectedRules: ["NoRetiredPublication"],
    mutate: (spec) => spec.replace("live /\\ pending", "TRUE /\\ pending"),
  },
  {
    document: "desktop-workspace-follow-focus-and-route-keyboard-actions",
    name: "FocusLanding safety weakening",
    expectedRules: ["TargetRechecked"],
    mutate: (spec) =>
      spec.replace(
        "captured = requested /\\ requested = marked",
        "TRUE /\\ requested = marked",
      ),
  },
  {
    document: "desktop-workspace-personalize-the-home-header-and-composer",
    name: "HeaderImageOwnership safety weakening",
    expectedRules: ["ChoiceOutranksInitialRead"],
    mutate: (spec) => spec.replace("IF touched THEN memory ELSE 0", "0"),
  },
  {
    document: "desktop-chat-rename-a-tab-and-inspect-conversation-details",
    name: "LocalTabTitle safety weakening",
    expectedRules: ["EditedTitleRetained"],
    mutate: (spec) =>
      spec.replace('IF tab \\in edited \\/ gw[tab] = "none"', 'IF gw[tab] = "none"'),
  },
  {
    document: "desktop-chat-rename-a-tab-and-inspect-conversation-details",
    name: "A later message titles the conversation again",
    expectedRules: ["MessageKeepsTitle"],
    mutate: (spec) => spec.replace('IF @ = "none" THEN "first" ELSE @', '"first"'),
  },
  {
    document: "desktop-chat-rename-a-tab-and-inspect-conversation-details",
    name: "The panel's rename renames the gateway conversation",
    expectedRules: ["LocalRenameStaysLocal"],
    mutate: (spec) =>
      spec.replace(
        '/\\ edited\' = edited \\cup {tab}\n  /\\ UNCHANGED <<gw, listed>>',
        '/\\ edited\' = edited \\cup {tab}\n  /\\ gw\' = [gw EXCEPT ![tab] = "renamed"]\n  /\\ UNCHANGED listed',
      ),
  },
  {
    document: "desktop-chat-rename-a-tab-and-inspect-conversation-details",
    name: "An unedited tab keeps its first title after a rename elsewhere",
    expectedRules: ["DerivedFollowsGateway"],
    mutate: (spec) => spec.replace("ELSE gw[tab]]", 'ELSE "first"]'),
  },
  {
    document: "desktop-mcp-integration-management",
    name: "McpSettingsRequest safety weakening",
    expectedRules: ["NoFuturePublication"],
    mutate: (spec) => spec.replace("reply = pending", "TRUE"),
  },
  {
    document: "gateway-attachments-open-a-link-without-replacing-the-app",
    name: "NativeLinkHandoff safety weakening",
    expectedRules: ["OnlyWebToOpener"],
    mutate: (spec) => spec.replace('kind = "web" /\\ stage', "TRUE /\\ stage"),
  },
  {
    document: "desktop-workspace-open-split-resize-and-close-panes",
    name: "PaneAdmission safety weakening",
    expectedRules: ["UniqueItems"],
    mutate: (spec) =>
      spec.replace(
        "item \\notin Range(panes) /\\ Len(panes) < 2",
        "TRUE /\\ Len(panes) < 2",
      ),
  },
  {
    document: "desktop-workspace-resize-and-refit-the-panel-across-displays",
    name: "PanelSizePublication safety weakening",
    expectedRules: ["RetiredNoPublication"],
    mutate: (spec) =>
      spec.replace(
        "pending /\\ live /\\ pending' = FALSE",
        "pending /\\ TRUE /\\ pending' = FALSE",
      ),
  },
  {
    document: "desktop-workspace-summon-or-dismiss-the-floating-panel",
    name: "PanelToggle safety weakening",
    expectedRules: ["OnePressedEdge"],
    mutate: (spec) =>
      spec
        .replace(
          "UNCHANGED <<shown,pressed,toggles,reported>>",
          "toggles' = toggles + 1 /\\ UNCHANGED <<shown,pressed,reported>>",
        )
        .replace("Repeat == /\\ pressed", "Repeat == /\\ pressed /\\ toggles < 2"),
  },
  {
    document: "desktop-provider-sign-in",
    name: "ProviderRecovery safety weakening",
    expectedRules: ["RecoveryCausality"],
    mutate: (spec) => spec.replace("published \\notin observed", "TRUE"),
  },
  {
    document: "desktop-question-flights",
    name: "QuestionFlights safety weakening",
    expectedRules: ["NoConflictingJoin"],
    mutate: (spec) => spec.replace("stamp = slot /\\ joined", "TRUE /\\ joined"),
  },
  {
    document: "gateway-attachments-read-rich-text-code-math-and-diagrams-in-a-message",
    name: "RichTextRendering safety weakening",
    expectedRules: ["PublicationIdentity"],
    mutate: (spec) =>
      spec.replace(
        "published' = (IF Wanted(active) THEN active ELSE 0)",
        "published' = active",
      ),
  },
  {
    document: "desktop-permission-rule-revocation",
    name: "RuleRevocation safety weakening",
    expectedRules: ["RereadMeaning"],
    mutate: (spec) => spec.replace('IF actual THEN "retained" ELSE "absent"', '"absent"'),
  },
  {
    document: "desktop-settings-action-owners",
    name: "SettingsActionOwners safety weakening",
    expectedRules: ["GrantReplay"],
    mutate: (spec) =>
      spec.replace(
        'noticeOwner = binding /\\ notice\' = "Granted"',
        'TRUE /\\ notice\' = "Granted"',
      ),
  },
  {
    document: "desktop-conversation-sharing",
    name: "SharingDialog safety weakening",
    expectedRules: ["PendingHoldsForm"],
    mutate: (spec) => spec.replace("~changing /\\ needsRead", "TRUE /\\ needsRead"),
  },
  {
    document: "desktop-window-preferences",
    name: "StoredPreference safety weakening",
    expectedRules: ["LocalWriteFailureStillApplies"],
    mutate: (spec) => spec.replace("local' = value", "local' = stored"),
  },
  {
    document: "desktop-chat-recover-a-refused-or-unconfirmed-send",
    name: "SubmissionRecovery safety weakening",
    expectedRules: ["StableRetry"],
    mutate: (spec) =>
      spec.replace("retryIdentity' = identity", 'retryIdentity\' = "input-B"'),
  },
  {
    document: "desktop-workspace-switch-the-floating-panel-s-surface",
    name: "SurfaceSubscription safety weakening",
    expectedRules: ["NoRetiredInvocation"],
    mutate: (spec) =>
      spec.replace(
        "event' = \"late\" /\\ invoked' = FALSE",
        "event' = \"late\" /\\ invoked' = TRUE",
      ),
  },
  {
    document: "desktop-chat-close-switch-reopen-and-restore-tabs",
    name: "TabLifetimes safety weakening",
    expectedRules: ["FreshLocalLifetime"],
    mutate: (spec) => spec.replace("live' = {counter + 1}", "live' = live"),
  },
  {
    document: "desktop-voice-call",
    name: "VoiceGeneration safety weakening",
    expectedRules: ["CurrentConnection"],
    mutate: (spec) =>
      spec.replace("IF call = current THEN {call} ELSE connected", "{call}"),
  },
  {
    document: "desktop-workspace-open-resize-expand-and-restore-the-right-panel",
    name: "WidgetPanel safety weakening",
    expectedRules: ["PerChatOwnership"],
    mutate: (spec) => spec.replace("tabs' = byChat[next]", "tabs' = tabs"),
  },
  {
    document: "desktop-workspace-load-browse-and-resynchronize-the-workspace",
    name: "WorkspaceRevision safety weakening",
    expectedRules: ["RemovalFence"],
    mutate: (spec) => spec.replace("revision > removed", "TRUE"),
  },
  {
    document: "client-native-submissions",
    name: "Reverse the waiting handoff order",
    expectedRules: ["BodiesStayInArrivalOrder"],
    mutate: (spec) =>
      spec.replace(
        "selected' = Head(queue) /\\ queue' = Tail(queue)",
        "selected' = queue[Len(queue)] /\\ queue' = SubSeq(queue,1,Len(queue)-1)",
      ),
  },
  ...[
    [
      "Throw away the text cut from the view's first turn when nothing of it was held",
      "NothingUnshown",
      "       /\\ held' = [p \\in P |-> Cut(p, Known(p), l, v)]",
      "       /\\ held' = [p \\in P |-> IF p = First(l) /\\ held[p] = {} THEN {} ELSE Cut(p, Known(p), l, v)]",
    ],
    [
      "Join a head page wherever its turn's text starts now",
      "OneCopy",
      "Fits == ~flight.head \\/ (Known(flight.place) # {} /\\ flight.end = MinOf(Known(flight.place)))",
      "Fits == TRUE",
    ],
    [
      "Drop turns between two the view lists",
      "ReadFills",
      "  ELSE IF Final(bytes) THEN bytes ELSE {}",
      "  ELSE IF p > First(l) THEN {} ELSE IF Final(bytes) THEN bytes ELSE {}",
    ],
    [
      "Hold the cut of the view's first turn where its shown text never reached the new start",
      "Contiguous",
      "(IF Reaches(bytes, v) THEN {b \\in bytes : b < v} ELSE {})",
      "{b \\in bytes : b < v}",
    ],
    [
      "Keep a turn that left the view while it was still running",
      "HeldFinal",
      "  ELSE IF Final(bytes) THEN bytes ELSE {}",
      "  ELSE bytes",
    ],
    [
      "Keep the old history's turns when another incarnation arrives",
      "OneHistory",
      "  /\\ inc' = 1 /\\ gen' = gen + 1\n  /\\ held' = [p \\in P |-> {}]",
      "  /\\ inc' = 1 /\\ gen' = gen + 1\n  /\\ held' = held",
    ],
    [
      "Join a page asked of a history since let go",
      "OneHistory",
      "         joins == flight.gen = gen /\\ Fits",
      "         joins == Fits",
    ],
  ].map(([name, rule, from, to]) => ({
    document: "desktop-transcript-turn-text",
    name,
    expectedRules: [rule],
    mutate: (spec) => {
      if (!spec.includes(from)) throw new Error(`control text not found: ${from}`)
      return spec.replace(from, to)
    },
  })),
  ...[
    [
      "Leave the screen where it was when turns join above it",
      "PlaceHeld",
      'Resolve(a) == (IF a.edge = "bottom" THEN Pos(a.row) + Hgt(a.row) ELSE Pos(a.row)) - a.off',
      "Resolve(a) == top",
    ],
    [
      "Hold the partial turn by its top while its head is read",
      "PlaceHeld",
      '              THEN [row |-> 3, edge |-> "bottom", off |-> Pos(3) + Hgt(3) - top]',
      '              THEN [row |-> 3, edge |-> "top", off |-> Pos(3) - top]',
    ],
    [
      "Join a page asked of a history since let go",
      "StaleDropped",
      "       /\\ IF flight.gen = gen",
      "       /\\ IF TRUE",
    ],
    [
      "Hold the place even while following the end",
      "EndFollowed",
      "(IF pinned THEN Max ELSE Clamp(top))",
      "(IF FALSE THEN Max ELSE Clamp(top))",
    ],
    [
      "Show every turn held, even one older than a turn not read yet",
      "NoGapShown",
      "Shown(k) == k = 3 \\/ k > Edge",
      "Shown(k) == k = 3 \\/ read[k]",
    ],
    [
      "Ask only for a reader who is not at the end",
      "TopAsks",
      "Wants(t) == t < V",
      "Wants(t) == t < V /\\ t # Max",
    ],
  ].map(([name, rule, from, to]) => ({
    document: "desktop-transcript-paging",
    name,
    expectedRules: [rule],
    mutate: (spec) => {
      if (!spec.includes(from)) throw new Error(`control text not found: ${from}`)
      return spec.replace(from, to)
    },
  })),
  ...[
    [
      "Hold the first item by its top while a read is under way",
      "PlaceHeld",
      'edge |-> IF TopItem(t) = first /\\ r THEN "bottom" ELSE "top"',
      'edge |-> "top"',
    ],
    [
      "Leave the scroll where it was after a page or a measure",
      "PlaceHeld",
      "t2 == IF pinned /\\ ~held THEN Max ELSE Clamp(EdgePos(anchor) - anchor.off)",
      "t2 == IF pinned /\\ ~held THEN Max ELSE top",
    ],
    [
      "Keep the anchor from before a settle instead of taking it again",
      "PlaceHeld",
      "/\\ anchor' = IF dirty' THEN anchor ELSE Capture(top, reading)",
      "/\\ anchor' = anchor",
    ],
    [
      "Take the anchor before the read flag is set",
      "PlaceHeld",
      "anchor' = Capture(top, TRUE)",
      "anchor' = Capture(top, FALSE)",
    ],
    [
      "Hold the place even while following the end",
      "EndFollowed",
      "t2 == IF pinned /\\ ~held THEN Max ELSE",
      "t2 == IF FALSE THEN Max ELSE",
    ],
    [
      "A held end keeps the screen still instead of holding the place",
      "PlaceHeld",
      "t2 == IF pinned /\\ ~held THEN Max ELSE",
      "t2 == IF pinned THEN (IF held THEN top ELSE Max) ELSE",
    ],
    [
      "A hold follows the end anyway",
      "PlaceHeld",
      "t2 == IF pinned /\\ ~held THEN Max ELSE",
      "t2 == IF pinned THEN Max ELSE",
    ],
    [
      "Draw only what is on screen, dropping the focused item",
      "FocusDrawn",
      "/\\ mounted' = Visible(t2) \\cup Kept",
      "/\\ mounted' = Visible(t2)",
    ],
    [
      "Keep the size measured before, not what is drawn now",
      "MeasuredDrawn",
      "LET k2 == [k \\in Ks |-> IF k \\in mounted THEN size[k] ELSE known[k]]",
      "LET k2 == known",
    ],
    [
      "Never let a drawn item go",
      "OnlyNeeded",
      "/\\ mounted' = Visible(t2) \\cup Kept",
      "/\\ mounted' = mounted \\cup Visible(t2) \\cup Kept",
    ],
    [
      "Draw nothing new, only keep what was drawn",
      "ScreenDrawn",
      "/\\ mounted' = Visible(t2) \\cup Kept",
      "/\\ mounted' = (Visible(t2) \\cap mounted) \\cup Kept",
    ],
  ].map(([name, rule, from, to]) => ({
    document: "desktop-transcript-scroll",
    name,
    expectedRules: [rule],
    mutate: (spec) => spec.replace(from, to),
  })),
  {
    document: "desktop-terminal-helper",
    name: "Leave the link a late launch opened after the server left",
    expectedRules: ["LeftLinkClosed"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ link = "opening"\n  /\\ link\' = "none"\n',
        '  /\\ link = "opening"\n  /\\ link\' = "open"\n',
      ),
  },
  {
    document: "desktop-terminal-helper",
    name: "Adopt with an unresolved clear and allow restoration",
    expectedRules: ["AdoptionFencesFailedClear"],
    mutate: (spec) =>
      spec.replace("!.fenced = (resume.pending > resume.committed)", "!.fenced = FALSE"),
  },
  {
    document: "desktop-terminal-helper",
    name: "Let a new save overtake an unacknowledged clear",
    expectedRules: ["CommittedClearHasNoFile"],
    mutate: (spec) =>
      spec.replace(
        "THEN resume' = [resume EXCEPT !.staged = TRUE]",
        "THEN resume' = [resume EXCEPT !.disk = TRUE]",
      ),
  },
  {
    document: "desktop-terminal-helper",
    name: "Release a queued save on an older acknowledgement",
    expectedRules: ["LaterSaveWaitsForAck"],
    mutate: (spec) =>
      spec.replace(
        "/\\ resume.pending = resume.committed\n  /\\ resume' = [resume EXCEPT !.pending = 0, !.released = resume.staged, !.staged = FALSE]",
        "/\\ resume' = [resume EXCEPT !.released = resume.staged, !.staged = FALSE]",
      ),
  },
  {
    document: "desktop-terminal-helper",
    name: "Apply an old link's clear after the current one was acknowledged",
    expectedRules: ["AckedSaveStays"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ resume.committed # 0\n  /\\ UNCHANGED resume\n",
        "  /\\ resume.committed # 0\n  /\\ resume' = [resume EXCEPT !.disk = FALSE]\n",
      ),
  },
  {
    document: "desktop-terminal-helper",
    name: "Hand the next helper the shell Guardian still owns",
    expectedRules: ["ShellOwned"],
    mutate: (spec) =>
      spec.replace(
        'helper\' = "restarting"\n  /\\ UNCHANGED <<gateway, session, shell, owed, viewTold, model, reply, epoch, kept>>',
        'helper\' = "restarting"\n  /\\ shell\' = "live"\n  /\\ UNCHANGED <<gateway, session, owed, viewTold, model, reply, epoch, kept>>',
      ),
  },
  {
    document: "desktop-terminal-helper",
    name: "Leave the Ghostty model behind after the helper crashes",
    expectedRules: ["ModelInHelper"],
    mutate: (spec) =>
      spec.replace(
        "/\\ shell' = \"none\"\n  /\\ model' = 0\n  /\\ reply' = \"none\"\n  /\\ kept' = FALSE",
        "/\\ shell' = \"none\"\n  /\\ kept' = FALSE\n  /\\ UNCHANGED <<model, reply>>",
      ),
  },
  {
    document: "desktop-terminal-helper",
    name: "End a crashed session without telling its view",
    expectedRules: ["ViewToldBeforeReady"],
    mutate: (spec) =>
      spec.replace(
        '/\\ viewTold\' = IF gateway = "up" /\\ session \\in {"starting", "running"} THEN TRUE ELSE viewTold',
        "/\\ UNCHANGED viewTold",
      ),
  },
  {
    document: "desktop-terminal-helper",
    name: "A server exit ends the shell the helper still owns",
    expectedRules: ["KeptMeansAlive"],
    mutate: (spec) =>
      spec.replace(
        '/\\ helper\' = "detached"\n  /\\ UNCHANGED <<session, shell, owed, viewTold, model, reply, epoch, kept>>',
        '/\\ helper\' = "detached"\n  /\\ shell\' = "none"\n  /\\ model\' = 0\n  /\\ UNCHANGED <<session, owed, viewTold, reply, epoch, kept>>',
      ),
  },
  {
    document: "desktop-terminal-record",
    name: "Apply an exit before the inventory binds the row",
    expectedRules: ["NoDroppedExit"],
    mutate: (spec) =>
      spec.replace(
        '/\\ step = 2\n  /\\ noted = "queued"\n  /\\ bound\n  /\\ noted\' = "applied"\n  /\\ life\' = "ended"',
        '/\\ step = 1\n  /\\ noted = "queued"\n  /\\ noted\' = "applied"\n  /\\ life\' = life',
      ),
  },
  {
    document: "desktop-terminal-record",
    name: "Audit a person's close as the helper",
    expectedRules: ["PersonSettled"],
    mutate: (spec) => spec.replace('/\\ audit\' = "person"', '/\\ audit\' = "helper"'),
  },
  {
    document: "desktop-terminal-record",
    name: "Replace a person's close audit when the exit lands",
    expectedRules: ["PersonAuditHeld"],
    mutate: (spec) =>
      spec.replace(
        '/\\ audit\' = IF title = "owed" THEN audit ELSE IF pending = "person" THEN "person" ELSE "helper"',
        '/\\ audit\' = IF title = "owed" THEN audit ELSE "helper"',
      ),
  },
  {
    document: "desktop-terminal-record",
    name: "Replace a close intent with a title",
    expectedRules: ["CloseDominates"],
    mutate: (spec) =>
      spec.replace(
        '/\\ pending = "none"\n  /\\ title = "same"',
        '/\\ pending \\in {"none", "person"}\n  /\\ title = "same"',
      ),
  },
  {
    document: "desktop-terminal-record",
    name: "Show an unsaved title before the helper accepts",
    expectedRules: ["LiveTitleAfterAccept"],
    mutate: (spec) =>
      spec.replace(
        "/\\ asked' = TRUE\n  /\\ UNCHANGED <<step, bound, life, pending, audit, noted, title, person, file, stop, shown, accepted>>",
        "/\\ asked' = TRUE\n  /\\ shown' = \"new\"\n  /\\ UNCHANGED <<step, bound, life, pending, audit, noted, title, person, file, stop, accepted>>",
      ),
  },
  {
    document: "desktop-terminal-record",
    name: "A resume clear discharges a pending close",
    expectedRules: ["CloseDischargedOnlyByTermination"],
    mutate: (spec) =>
      spec.replace(
        '/\\ file\' = "absent"\n  /\\ UNCHANGED <<step, bound, life, pending, audit, noted, title, person, stop, shown, asked, accepted>>',
        '/\\ file\' = "absent"\n  /\\ pending\' = "none"\n  /\\ UNCHANGED <<step, bound, life, audit, noted, title, person, stop, shown, asked, accepted>>',
      ),
  },
  ...["ResumeOff", "ForgetSaved"].map((action) => ({
    document: "desktop-terminal-record",
    name: action + " discharges a pending close",
    expectedRules: ["CloseDischargedOnlyByTermination"],
    mutate: (spec) =>
      spec.replace(
        new RegExp(
          `(${action} ==[\\s\\S]*?pending' = )IF pending = "person" THEN "person" ELSE "none"`,
        ),
        '$1"none"',
      ),
  })),
  {
    document: "desktop-terminal-record",
    name: "An accepted rename leaves a save made during the ask at its old title",
    expectedRules: ["AcceptedTitleIsSaved"],
    mutate: (spec) =>
      spec.replace(
        '/\\ savedTitle\' = IF file = "kept" THEN "new" ELSE "absent"',
        "/\\ UNCHANGED savedTitle",
      ),
  },
  {
    document: "desktop-terminal-record",
    name: "Owe a title without the person's audit",
    expectedRules: ["TitleIntent"],
    mutate: (spec) =>
      spec.replace(
        '/\\ title = "same"\n  /\\ title\' = "owed"\n  /\\ audit\' = "person"',
        '/\\ title = "same"\n  /\\ title\' = "owed"\n  /\\ audit\' = "helper"',
      ),
  },
  {
    document: "desktop-terminal-helper",
    name: "Adopting the helper rebuilds its Ghostty model",
    expectedRules: ["KeptMeansAlive"],
    mutate: (spec) =>
      spec.replace(
        '/\\ helper\' = "ready"\n  /\\ UNCHANGED <<session, shell, owed, viewTold, model, reply, epoch, kept>>',
        '/\\ helper\' = "ready"\n  /\\ shell\' = "none"\n  /\\ model\' = 0\n  /\\ reply\' = "none"\n  /\\ UNCHANGED <<session, owed, viewTold, epoch, kept>>',
      ),
  },
  ...[
    [
      "Nothing holds the scroller's reach between passes",
      "FollowUntilReader",
      "Hold(e) == IF e > floor THEN e ELSE floor",
      "Hold(e) == e",
    ],
    [
      "No change of the position is the reader's move",
      "ReaderStays",
      "moved == top # settled",
      "moved == FALSE",
    ],
    [
      "The reader's move is measured from an end that grew since",
      "FollowUntilReader",
      "seen == Min(end, floor)",
      "seen == end",
    ],
    [
      "A reader moved at the end they saw is not shown an end that grew since",
      "EndFollowed",
      "shown == p2 /\\ (~moved \\/ end > floor)",
      "shown == p2 /\\ ~moved",
    ],
    [
      "Following leaves the position where it is",
      "EndFollowed",
      "t2 == IF shown THEN end ELSE Min(top, end)",
      "t2 == Min(top, end)",
    ],
    [
      "The pass leaves the floor where it was",
      "FloorAtEnd",
      "/\\ floor' = end /\\ place'",
      "/\\ floor' = floor /\\ place'",
    ],
  ].map(([name, rule, from, to]) => ({
    document: "desktop-transcript-follow",
    name,
    expectedRules: [rule],
    mutate: (spec) => spec.replace(from, to),
  })),
]
