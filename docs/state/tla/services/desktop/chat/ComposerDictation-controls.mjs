import { verifyControls } from "../run-lifecycle-controls.mjs"

const controls = [
  [
    "final before Stop",
    "OnlyLiveStoppedFinal",
    "live == current /\\ ready",
    'live == current /\\ (ready \\/ s.phase = "Recording")',
    [
      /phase \|-> "Asking"/,
      /phase \|-> "Recording"/,
      /issued \|-> \{\}.*fault \|-> "WrongFinal"/,
    ],
  ],
  [
    "final after Cancel",
    "OnlyLiveStoppedFinal",
    "live == current /\\ ready",
    'live == current /\\ (ready \\/ (s.reason = "Cancel" /\\ id \\in s.issued))',
    [
      /phase \|-> "Finalizing".*issued \|-> \{1\}/,
      /phase \|-> "Idle".*reason \|-> "Cancel"/,
      /fault \|-> "WrongFinal"/,
    ],
  ],
  [
    "final after Stop then Cancel then Released",
    "OnlyLiveStoppedFinal",
    "live == current /\\ ready",
    "live == current /\\ (ready \\/ (id \\in s.revoked /\\ s.owed = 0))",
    [
      /phase \|-> "Finalizing".*phase \|-> "Releasing"/,
      /phase \|-> "Idle".*reason \|-> "Cancel".*owed \|-> 1.*revoked \|-> \{1\}/,
      /lease \|-> \[id \|-> 0.*owed \|-> 0.*revoked \|-> \{1\}/,
      /fault \|-> "WrongFinal"/,
    ],
  ],
  [
    "late release issues finalization for the cancelled result",
    "NoRevokedFinalization",
    's.phase = "Finalizing" /\\ id = s.run THEN @ \\cup {id}',
    '(s.phase = "Finalizing" \\/ id \\in s.revoked) /\\ id = s.run THEN @ \\cup {id}',
    [
      /phase \|-> "Finalizing".*phase \|-> "Releasing"/,
      /phase \|-> "Idle".*reason \|-> "Cancel".*owed \|-> 1/,
      /issued \|-> \{1\}.*owed \|-> 0.*revoked \|-> \{1\}/,
    ],
  ],
  [
    "Cancel frees the lease before physical release",
    "ReleaseRemainsOwed",
    '[Retire(s) EXCEPT !.reason = "Cancel"]',
    '[Retire(s) EXCEPT !.reason = "Cancel", !.lease = IF s.phase = "Finalizing" /\\ s.owed # 0 THEN NoLease ELSE @]',
    [
      /phase \|-> "Finalizing".*phase \|-> "Releasing"/,
      /phase \|-> "Idle".*lease \|-> \[id \|-> 0.*reason \|-> "Cancel".*owed \|-> 1/,
    ],
  ],
  [
    "Cancel erases the lease and bookkeeping while the old track is still owed",
    "ReleaseRemainsOwed",
    '[Retire(s) EXCEPT !.reason = "Cancel"]',
    '[Retire(s) EXCEPT !.reason = "Cancel", !.lease = IF s.phase = "Finalizing" /\\ s.owed # 0 THEN NoLease ELSE @, !.owed = IF s.phase = "Finalizing" THEN 0 ELSE @]',
    [
      /phase \|-> "Finalizing".*phase \|-> "Releasing".*owed \|-> 1/,
      /phase \|-> "Idle".*lease \|-> \[id \|-> 0.*reason \|-> "Cancel".*owed \|-> 0.*granted \|-> \{1\}.*acknowledged \|-> \{\}/,
    ],
  ],
  [
    "final after navigation",
    "OnlyLiveStoppedFinal",
    "[Retire(s) EXCEPT !.view = @ + 1]",
    '[(IF s.phase = "Finalizing" THEN s ELSE Retire(s)) EXCEPT !.view = @ + 1]',
    [
      /phase \|-> "Finalizing".*view \|-> 0/,
      /view \|-> 1.*origin \|-> 0/,
      /issued \|-> \{1\}.*fault \|-> "WrongFinal"/,
    ],
  ],
  [
    "duplicate final after commit",
    "OnlyLiveStoppedFinal",
    "live == current /\\ ready",
    'live == current /\\ (ready \\/ s.reason = "Committed")',
    [
      /phase \|-> "Finalizing".*issued \|-> \{1\}/,
      /phase \|-> "Idle".*reason \|-> "Committed"/,
      /"speech", "speech".*fault \|-> "WrongFinal"/,
    ],
  ],
  [
    "retired final after restart",
    "OnlyLiveStoppedFinal",
    "live == current /\\ ready",
    "live == ready",
    [
      /phase \|-> "Recording".*run \|-> 1/,
      /phase \|-> "Asking".*run \|-> 2/,
      /phase \|-> "Finalizing".*run \|-> 2.*issued \|-> \{(?:1, )?2\}.*closingIds \|-> \{1, 2\}/,
      /fault \|-> "WrongFinal"/,
    ],
  ],
  [
    "stale draft snapshot",
    "PreserveLiveDraft",
    'write == [s.drafts EXCEPT ![key] = Append(@, "speech")]',
    'write == [s.drafts EXCEPT ![key] = Append(Drafts[key], "speech")]',
    [
      /drafts \|-> \[A \|-> (<<"edited">>|<<>>)/,
      /drafts \|-> .*"a", "speech".*fault \|-> "LostEdit"/,
    ],
  ],
  [
    "partial replaces draft",
    "OnlyFinalEditsDraft",
    "LET write == s.drafts",
    'LET write == IF s.scope = "Draft" /\\ s.phase = "Recording" THEN [s.drafts EXCEPT ![Target(s.origin)] = Append(@, "partial")] ELSE s.drafts',
    [/phase \|-> "Recording"/, /drafts \|-> .*"partial".*fault \|-> "SavedPartial"/],
  ],
  [
    "retired partial writes during replacement",
    "OnlyFinalEditsDraft",
    "LET write == s.drafts",
    'LET write == IF id # s.run /\\ s.phase = "Asking" THEN [s.drafts EXCEPT ![Target(s.origin)] = Append(@, "partial")] ELSE s.drafts',
    [
      /phase \|-> "Recording".*run \|-> 1/,
      /phase \|-> "Asking".*run \|-> 2.*closingIds \|-> \{1\}/,
      /phase \|-> "Asking".*drafts \|-> .*"partial".*fault \|-> "SavedPartial"/,
    ],
  ],
  [
    "automatic Send",
    "NeverAutoSend",
    "!.drafts = write, !.submission = @,",
    '!.drafts = write, !.submission = "Dictation",',
    [/phase \|-> "Finalizing".*issued \|-> \{1\}/, /submission \|-> "Dictation"/],
  ],
  [
    "late grant while Talk owns capture",
    "DisposeLateGrant",
    "dispose == ~live",
    'dispose == ~live /\\ s.lease # [id |-> Talk, phase |-> "Owned"]',
    [
      /phase \|-> "Asking".*pending \|-> \{1\}/,
      /pending \|-> \{1\}.*lease \|-> \[id \|-> 3, phase \|-> "Owned"\]/,
      /pending \|-> \{\}.*lease \|-> \[id \|-> 3, phase \|-> "Owned"\].*stray \|-> 1/,
    ],
  ],
  [
    "Talk before release confirmation",
    ["ExclusiveMic", "ReleaseRemainsOwed"],
    '/\\ s.scope = "Mic" /\\ ~s.talkAsked /\\ s.lease = NoLease',
    '/\\ s.scope = "Mic" /\\ ~s.talkAsked /\\ (s.lease = NoLease \\/ s.lease.phase = "Releasing")',
    [
      /phase \|-> "Recording".*lease \|-> \[id \|-> 1, phase \|-> "Owned"\]/,
      /phase \|-> "Releasing"/,
      /fault \|-> "LeaseStolen"/,
    ],
  ],
  [
    "dictation before Talk release confirmation",
    ["ExclusiveMic", "ReleaseRemainsOwed"],
    '/\\ s.phase = "Idle" /\\ s.lease = NoLease',
    '/\\ s.phase = "Idle" /\\ (s.lease = NoLease \\/ s.lease = [id |-> Talk, phase |-> "Releasing"])',
    [
      /id \|-> 3, phase \|-> "Owned"/,
      /id \|-> 3, phase \|-> "Releasing"/,
      /phase \|-> "Asking".*fault \|-> "LeaseStolen"/,
    ],
  ],
  [
    "finalize before release confirmation",
    ["ReleasedBeforeFinalization", "NoRevokedFinalization"],
    '[Close(s) EXCEPT !.phase = "Finalizing"]',
    '[Close(s) EXCEPT !.phase = "Finalizing", !.issued = @ \\cup {s.run}]',
    [
      /phase \|-> "Recording"/,
      /phase \|-> "Finalizing".*issued \|-> \{1\}.*phase \|-> "Releasing"/,
    ],
  ],
  [
    "late Talk grant while dictation owns capture",
    "DisposeLateGrant",
    "dispose == ~live",
    'dispose == ~live /\\ ~(id = Talk /\\ s.lease.phase = "Owned")',
    [
      /pending \|-> \{3\}.*id \|-> 3, phase \|-> "Reserved"/,
      /phase \|-> "Recording".*pending \|-> \{3\}/,
      /phase \|-> "Recording".*stray \|-> 3/,
    ],
  ],
  [
    "old release clears newer release",
    ["OnlyMatchingRelease", "ReleaseRemainsOwed"],
    "apply == matches",
    'apply == s.lease.phase = "Releasing"',
    [
      /closingIds \|-> \{[123]\}.*phase \|-> "Releasing"/,
      /closingIds \|-> \{[12], [23]\}.*phase \|-> "Releasing"/,
      /fault \|-> "WrongRelease"/,
    ],
  ],
  [
    "old capture failure retires replacement before any finalize",
    "OnlyLiveRetires",
    "apply == live",
    'apply == live \\/ (id # s.run /\\ id \\notin s.issued /\\ s.phase # "Idle")',
    [
      /phase \|-> "Recording".*run \|-> 1/,
      /phase \|-> "Asking".*run \|-> 2.*issued \|-> \{\}.*closingIds \|-> \{1\}/,
      /phase \|-> "Idle".*run \|-> 2.*fault \|-> "WrongRetirement"/,
    ],
  ],
  [
    "old empty final retires replacement",
    "OnlyLiveRetires",
    "consume == live",
    'consume == s.phase = "Finalizing"',
    [
      /phase \|-> "Finalizing".*run \|-> 1.*issued \|-> \{1\}/,
      /phase \|-> "Finalizing".*run \|-> 2.*issued \|-> \{1\}/,
      /phase \|-> "Idle".*run \|-> 2.*fault \|-> "WrongRetirement"/,
    ],
  ],
  [
    "refused Send retires the dictation",
    "OnlyLiveRetires",
    "LET after == s",
    "LET after == Retire(s)",
    [
      /phase \|-> "Finalizing"/,
      /phase \|-> "Idle".*reason \|-> "RefusedSend".*fault \|-> "WrongRetirement"/,
    ],
  ],
  [
    "stale Deny(1) retires live request 2",
    "OnlyLiveRetires",
    "applyDenial == live",
    'applyDenial == s.lease.phase = "Reserved" /\\ s.lease.id # Talk',
    [
      /phase \|-> "Asking".*pending \|-> \{1\}/,
      /phase \|-> "Asking".*run \|-> 2.*pending \|-> \{1, 2\}/,
      /phase \|-> "Idle".*run \|-> 2.*pending \|-> \{2\}.*fault \|-> "WrongRetirement"/,
    ],
  ],
  [
    "Talk Send erases a final already inserted",
    "OnlySelectedDraftIsConsumed",
    "write == IF useDraft THEN <<>> ELSE s.drafts.A",
    'write == IF useDraft \\/ (origin = "Talk" /\\ s.reason = "Committed") THEN <<>> ELSE s.drafts.A',
    [
      /drafts \|-> \[A \|-> <<"a", "speech">>.*reason \|-> "Committed"/,
      /drafts \|-> \[A \|-> <<>>.*submission \|-> "Talk".*fault \|-> "TalkConsumesDraft"/,
    ],
  ],
  [
    "Talk Send loses a final that has not arrived",
    "OnlySelectedDraftIsConsumed",
    "after == IF useDraft THEN Retire(s) ELSE s",
    'after == IF useDraft \\/ (origin = "Talk" /\\ s.phase = "Finalizing" /\\ s.run \\in s.issued) THEN Retire(s) ELSE s',
    [
      /phase \|-> "Finalizing".*issued \|-> \{1\}/,
      /phase \|-> "Idle".*submission \|-> "Talk".*fault \|-> "TalkConsumesDraft"/,
    ],
  ],
  [
    "rendered selection ignores a newer typed edit",
    "OnlySelectedDraftIsConsumed",
    'useDraft == origin = "Composer" /\\ selectedNow',
    'useDraft == origin = "Composer" /\\ (selectedNow \\/ s.drafts.A = <<"edited">>)',
    [
      /selected \|-> \[version \|-> 1, identity \|-> 0, text \|-> <<"a">>\]/,
      /drafts \|-> \[A \|-> <<"edited">>/,
      /submission \|-> "Composer".*fault \|-> "StaleSelection"/,
    ],
  ],
  [
    "rendered selection erases a later final insert",
    "OnlySelectedDraftIsConsumed",
    'useDraft == origin = "Composer" /\\ selectedNow',
    'useDraft == origin = "Composer" /\\ (selectedNow \\/ s.reason = "Committed")',
    [
      /selected \|-> \[version \|-> 1, identity \|-> 0, text \|-> <<"a">>\]/,
      /drafts \|-> \[A \|-> <<"a", "speech">>/,
      /submission \|-> "Composer".*fault \|-> "StaleSelection"/,
    ],
  ],
  [
    "same text and version do not make the replacement the selected draft",
    "OnlySelectedDraftIsConsumed",
    'useDraft == origin = "Composer" /\\ selectedNow',
    'useDraft == origin = "Composer" /\\ s.selected.version = s.version /\\ s.selected.text = s.drafts.A',
    [
      /selected \|-> \[version \|-> 1, identity \|-> 0, text \|-> <<"a">>\]/,
      /draftId \|-> 1.*reason \|-> "Replacement".*version \|-> 1/,
      /submission \|-> "Composer".*fault \|-> "StaleSelection"/,
    ],
  ],
  [
    "exact post-final selection sends obsolete pre-final text",
    "OnlySelectedDraftIsConsumed",
    'payload == IF origin = "Talk" THEN <<"talk">> ELSE s.selected.text',
    'payload == IF origin = "Talk" THEN <<"talk">> ELSE IF Len(s.selected.text) = 2 THEN <<"a">> ELSE s.selected.text',
    [
      /reason \|-> "Committed".*selected \|-> \[version \|-> 2, identity \|-> 0, text \|-> <<"a", "speech">>\]/,
      /submission \|-> "Composer".*fault \|-> "WrongSendPayload".*submitted \|-> <<"a">>/,
    ],
  ],
  [
    "final enters the replacement after exact Send consumed the selected draft",
    "OnlyLiveStoppedFinal",
    "live == current /\\ ready",
    'live == current /\\ (ready \\/ (s.submission = "Composer" /\\ id \\in s.issued))',
    [
      /phase \|-> "Finalizing".*issued \|-> \{1\}/,
      /phase \|-> "Idle".*drafts \|-> \[A \|-> <<>>.*submission \|-> "Composer"/,
      /drafts \|-> \[A \|-> <<"speech">>.*fault \|-> "WrongFinal"/,
    ],
  ],
]

await verifyControls(new URL("./ComposerDictation", import.meta.url), controls)
