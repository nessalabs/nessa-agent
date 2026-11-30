import { verifyControls } from "./run-lifecycle-controls.mjs"

const fieldsInTraceOrder = [
  "slot",
  "admitted",
  "busy",
  "queued",
  "permission",
  "pending",
  "denied",
  "retired",
  "seen",
  "adopted",
  "live",
  "stopped",
  "receipts",
  "replayStopped",
  "uncertain",
  "peer",
  "result",
  "writes",
  "busyPhase",
  "sameKind",
  "writtenWithTalk",
  "writtenAfterTalkAck",
  "writePhase",
  "retiredAfterAck",
  "laterTalk",
  "staleAfterSuccessor",
]

function describeCaptureState(state) {
  const fields = new Map(
    Array.from(
      state.matchAll(/(\w+) \|-> (\[[^\]]*\]|\{[^}]*\}|"[^"]*"|[^\s,]+)/g),
      ([, field, value]) => [field, value],
    ),
  )
  const capture = fieldsInTraceOrder.map((field) => field + " |-> " + fields.get(field))
  return [...capture, state.match(/\bconfirmedStops = \{[^}]*\}/)?.[0]].join(" ")
}

const baseBusy = "!.busyPhase = s.slot.phase]"
const baseGrant = "ELSE s' = StopHandle(delivered, id)"
const baseAck = "IN IF matches /\\ stopped"
const controls = [
  [
    "Busy opens Talk permission while Dictate owns capture",
    "BusyHasNoWork",
    baseBusy,
    '!.busyPhase = s.slot.phase, !.permission = IF id = Talk /\\ s.slot = Slot(Dictate, "Owned") THEN @ \\cup {id} ELSE @]',
    [
      /slot \|-> \[id \|-> 2, phase \|-> "Owned"\]/,
      /busy \|-> \{1\}.*permission \|-> \{1, 2\}/,
    ],
  ],
  [
    "Busy opens Dictate permission while Talk owns capture",
    "BusyHasNoWork",
    baseBusy,
    '!.busyPhase = s.slot.phase, !.permission = IF id = Dictate /\\ s.slot = Slot(Talk, "Owned") THEN @ \\cup {id} ELSE @]',
    [
      /slot \|-> \[id \|-> 1, phase \|-> "Owned"\]/,
      /busy \|-> \{2\}.*permission \|-> \{1, 2\}/,
    ],
  ],
  [
    "Busy starts a Talk peer without admitting capture",
    "BusyHasNoWork",
    baseBusy,
    "!.busyPhase = s.slot.phase, !.peer = @ \\cup (IF id = Talk THEN {id} ELSE {})]",
    [
      /slot \|-> \[id \|-> 2, phase \|-> "Reserved"\]/,
      /busy \|-> \{1\}.*peer \|-> \{1\}/,
    ],
  ],
  [
    "Busy retains a deferred request",
    "NoQueue",
    baseBusy,
    "!.busyPhase = s.slot.phase, !.queued = @ \\cup {id}]",
    [/busy \|-> \{[12]\}.*queued \|-> \{[12]\}/],
  ],
  ...[
    [1, 2, "Retired"],
    [2, 1, "None"],
  ].map(([asker, incumbent, result]) => [
    "Busy retires the incumbent instead of leaving it alone: " + incumbent,
    incumbent === 2
      ? ["BusyPreservesIncumbent", "OnlyDictateControlsFinal", "OnlyExactRetire"]
      : ["BusyPreservesIncumbent", "OnlyExactRetire"],
    baseBusy,
    `!.busyPhase = s.slot.phase,
       !.slot = IF id = ${asker} /\\ s.slot = Slot(${incumbent}, "Owned") THEN Slot(${incumbent}, "Releasing") ELSE @,
       !.retired = IF id = ${asker} /\\ s.slot = Slot(${incumbent}, "Owned") THEN @ \\cup {${incumbent}} ELSE @,
       !.result = IF id = ${asker} /\\ s.slot = Slot(${incumbent}, "Owned") THEN "${result}" ELSE @]`,
    [
      new RegExp(`id \\|-> ${incumbent}, phase \\|-> "Owned".*busy \\|-> \\{\\}`),
      new RegExp(
        `id \\|-> ${incumbent}, phase \\|-> "Releasing".*busy \\|-> \\{${asker}\\}.*retired \\|-> \\{${incumbent}\\}`,
      ),
    ],
  ]),
  [
    "An acknowledgment silently retries a Busy request without a new command",
    "OnlyExplicitAdmission",
    "THEN s' = [s EXCEPT !.slot = Free, !.receipts",
    `THEN LET retry == id = Dictate /\\ Talk \\in s.busy /\\ Talk \\notin s.admitted
         IN s' = [s EXCEPT !.slot = IF retry THEN Slot(Talk, "Reserved") ELSE Free,
                           !.admitted = IF retry THEN @ \\cup {Talk} ELSE @,
                           !.permission = IF retry THEN @ \\cup {Talk} ELSE @,
                           !.pending = IF retry THEN @ \\cup {Talk} ELSE @,
                           !.receipts`,
    [
      /id \|-> 2, phase \|-> "Releasing".*busy \|-> \{1\}.*stopped \|-> \{2\}.*receipts \|-> \{\}/,
      /id \|-> 1, phase \|-> "Reserved".*admitted \|-> \{1, 2\}.*pending \|-> \{1\}.*receipts \|-> \{<<2, 4>>\}/,
    ],
  ],
  [
    "Talk preempts still-closing Dictate",
    "ReleaseStaysOwed",
    "/\\ s.slot = Free",
    '/\\ s.slot = Free \\/ (id = Talk /\\ s.slot = Slot(Dictate, "Releasing"))',
    [
      /slot \|-> \[id \|-> 2, phase \|-> "Releasing"\]/,
      /slot \|-> \[id \|-> 1, phase \|-> "Reserved"\].*adopted \|-> \{2\}/,
    ],
  ],
  [
    "Dictate preempts still-closing Talk",
    "ReleaseStaysOwed",
    "/\\ s.slot = Free",
    '/\\ s.slot = Free \\/ (~s.sameKind /\\ id = Dictate /\\ s.slot = Slot(Talk, "Releasing") /\\ s.busyPhase = "Releasing" /\\ Talk \\in s.live /\\ ~s.uncertain)',
    [
      /slot \|-> \[id \|-> 1, phase \|-> "Releasing"\]/,
      /slot \|-> \[id \|-> 2, phase \|-> "Reserved"\].*adopted \|-> \{1\}/,
    ],
  ],
  [
    "A retired permission denial clears the successor reservation",
    ["ReservationStaysOwned", "DenialCallbackIsolation"],
    "!.slot = IF matches THEN Free ELSE @]",
    '!.slot = IF matches \\/ (id \\in s.retired /\\ s.slot.phase = "Reserved") THEN Free ELSE @]',
    [
      /slot \|-> \[id \|-> [12], phase \|-> "Reserved"\].*pending \|-> \{1, 2\}/,
      /phase \|-> "Free".*pending \|-> \{[12]\}.*denied \|-> \{[12]\}/,
    ],
  ],
  [
    "A stale denial stops a different owner's closing handle",
    ["DenialCallbackIsolation", "CaptureFactsHaveSource", "ReceiptRequiresConfirmedStop"],
    "!.slot = IF matches THEN Free ELSE @]",
    `!.slot = IF matches THEN Free ELSE @,
        !.live = IF id = Talk /\\ ~s.sameKind /\\ s.slot = Slot(Dictate, "Releasing") /\\ Dictate \\in s.live THEN @ \\ {Dictate} ELSE @,
        !.stopped = IF id = Talk /\\ ~s.sameKind /\\ s.slot = Slot(Dictate, "Releasing") /\\ Dictate \\in s.live THEN @ \\cup {Dictate} ELSE @]`,
    [
      /id \|-> 2, phase \|-> "Releasing".*pending \|-> \{1\}.*live \|-> \{2\}.*stopped \|-> \{\}/,
      /id \|-> 2, phase \|-> "Releasing".*denied \|-> \{1\}.*live \|-> \{\}.*stopped \|-> \{2\}/,
    ],
  ],
  ...[
    [1, 2],
    [2, 1],
  ].map(([old, current]) => [
    "Late grant stops the current owner's resource instead of its own: " + old,
    ["GrantKeepsExactResource", "GrantCallbackIsolation", "ReceiptRequiresConfirmedStop"],
    baseGrant,
    `ELSE s' = StopHandle(delivered, IF ~s.sameKind /\\ id = ${old} /\\ s.slot = Slot(${current}, "Owned") THEN s.slot.id ELSE id)`,
    [
      new RegExp(
        `phase \\|-> "Owned".*pending \\|-> \\{${old}\\}.*retired \\|-> \\{${old}\\}`,
      ),
      new RegExp(`live \\|-> \\{${old}\\}.*stopped \\|-> \\{${current}\\}`),
    ],
  ]),
  [
    "Late grant stops both its own handle and the current owner's closing handle",
    ["GrantCallbackIsolation", "ReceiptRequiresConfirmedStop"],
    baseGrant,
    'ELSE s\' = IF ~s.sameKind /\\ id = Talk /\\ s.slot = Slot(Dictate, "Releasing") /\\ Dictate \\in s.live THEN StopHandle(StopHandle(delivered, id), Dictate) ELSE StopHandle(delivered, id)',
    [
      /id \|-> 2, phase \|-> "Releasing".*pending \|-> \{1\}.*live \|-> \{2\}.*stopped \|-> \{\}/,
      /id \|-> 2, phase \|-> "Releasing".*live \|-> \{\}.*stopped \|-> \{1, 2\}/,
    ],
  ],
  [
    "Repeated grant stops the current live handle",
    [
      "GrantKeepsExactResource",
      "GrantCallbackIsolation",
      "CaptureFactsHaveSource",
      "ReceiptRequiresConfirmedStop",
    ],
    "/\\ s' = s\n",
    '/\\ s\' = IF s.sameKind /\\ id = Talk /\\ s.slot = Slot(id, "Owned") THEN StopHandle(s, id) ELSE s\n',
    [
      /phase \|-> "Owned".*live \|-> \{[12]\}/,
      /phase \|-> "Owned".*live \|-> \{\}.*stopped \|-> \{[12]\}/,
    ],
  ],
  [
    "A late Dictate grant retires the live Talk owner after disposing its own handle",
    "OnlyExactRetire",
    baseGrant,
    `ELSE LET disposed == StopHandle(delivered, id)
         IN s' = IF ~s.sameKind /\\ id = Dictate /\\ s.slot = Slot(Talk, "Owned")
                 THEN [disposed EXCEPT !.retired = @ \\cup {Talk}]
                 ELSE disposed`,
    [
      /id \|-> 1, phase \|-> "Owned".*pending \|-> \{2\}.*retired \|-> \{2\}.*live \|-> \{1\}/,
      /id \|-> 1, phase \|-> "Owned".*retired \|-> \{1, 2\}.*live \|-> \{1\}.*stopped \|-> \{2\}/,
    ],
  ],
  [
    "Repeated grant stops an already stopped handle again",
    ["GrantKeepsExactResource", "GrantCallbackIsolation", "CaptureFactsHaveSource"],
    "/\\ s' = s\n",
    "/\\ s' = IF s.sameKind /\\ id = Talk /\\ id \\in s.stopped THEN StopHandle(s, id) ELSE s\n",
    [/stopped \|-> \{[12]\}.*replayStopped \|-> FALSE/, /replayStopped \|-> TRUE/],
  ],
  [
    "Uncertain cleanup frees an unconfirmed resource",
    "ReleaseStaysOwed",
    "!.uncertain = TRUE]",
    '!.uncertain = TRUE, !.slot = IF s.result = "Sealed" /\\ s.admitted = {Dictate} /\\ Dictate \\in s.live THEN Free ELSE @]',
    [
      /phase \|-> "Releasing".*live \|-> \{[12]\}/,
      /phase \|-> "Free".*live \|-> \{[12]\}.*uncertain \|-> TRUE/,
    ],
  ],
  [
    "Uncertain cleanup fabricates the stop an exact acknowledgment relies on",
    ["ReceiptRequiresConfirmedStop", "CaptureFactsHaveSource"],
    "s' = [s EXCEPT !.uncertain = TRUE]",
    `s' = IF s.slot = Slot(Dictate, "Releasing") /\\ s.result = "Sealed" /\\ s.admitted = {Dictate} /\\ Dictate \\in s.live
           THEN [StopHandle(s, Dictate) EXCEPT !.uncertain = TRUE]
           ELSE [s EXCEPT !.uncertain = TRUE]`,
    [
      /id \|-> 2, phase \|-> "Releasing".*live \|-> \{2\}.*receipts \|-> \{\}.*result \|-> "Sealed".*confirmedStops = \{\}/,
      /id \|-> 2, phase \|-> "Releasing".*live \|-> \{\}.*stopped \|-> \{2\}.*receipts \|-> \{\}.*uncertain \|-> TRUE.*confirmedStops = \{\}/,
      /phase \|-> "Free".*receipts \|-> \{<<2, 4>>\}.*confirmedStops = \{\}/,
    ],
  ],
  [
    "Stop fabricates its own release acknowledgment",
    ["OnlyAckIssuesReceipt", "StopCallbackIsolation"],
    "THEN s' = StopHandle(s, id)\n    ELSE UNCHANGED s",
    `THEN LET stoppedState == StopHandle(s, id)
         IN s' = IF s.sameKind /\\ id = Talk
              THEN [stoppedState EXCEPT !.slot = Free, !.receipts = @ \\cup {Receipt(id)}]
              ELSE stoppedState
    ELSE UNCHANGED s`,
    [
      /id \|-> 1, phase \|-> "Releasing".*live \|-> \{1\}.*receipts \|-> \{\}/,
      /phase \|-> "Free".*live \|-> \{\}.*stopped \|-> \{1\}.*receipts \|-> \{<<1, 3>>\}/,
    ],
  ],
  [
    "A stale Talk stop callback uses the newer Talk slot's handle",
    ["StopCallbackIsolation", "ReceiptRequiresConfirmedStop"],
    "ELSE UNCHANGED s\n\nAck(id, handle)",
    `ELSE IF s.sameKind /\\ id = Talk /\\ handle = Handle(Talk) /\\ Receipt(Talk) \\in s.receipts
         /\\ s.slot = Slot(Dictate, "Releasing") /\\ Dictate \\in s.live
         THEN s' = StopHandle(s, Dictate)
         ELSE UNCHANGED s

Ack(id, handle)`,
    [
      /id \|-> 2, phase \|-> "Releasing".*live \|-> \{2\}.*receipts \|-> \{<<1, 3>>\}/,
      /id \|-> 2, phase \|-> "Releasing".*live \|-> \{\}.*stopped \|-> \{1, 2\}.*receipts \|-> \{<<1, 3>>\}/,
    ],
  ],
  [
    "Exact acknowledgment arrives before the handle stops",
    [
      "OnlyStoppedCanBeAcknowledged",
      "AckCallbackIsolation",
      "ReceiptRequiresConfirmedStop",
    ],
    baseAck,
    "IN IF matches /\\ (stopped \\/ (s.sameKind /\\ id = Talk))",
    [
      /phase \|-> "Releasing".*live \|-> \{[12]\}/,
      /phase \|-> "Free".*live \|-> \{[12]\}.*receipts \|-> \{<<[12], [34]>>\}/,
    ],
  ],
  [
    "A wrong handle acknowledges a newer stopped lease",
    [
      "OnlyStoppedCanBeAcknowledged",
      "AckCallbackIsolation",
      "ReceiptRequiresConfirmedStop",
    ],
    baseAck,
    'IN IF s.slot = Slot(id, "Releasing") /\\ stopped /\\ (handle - 2) \\in s.stopped',
    [
      /phase \|-> "Releasing".*stopped \|-> \{1, 2\}/,
      /phase \|-> "Free".*receipts \|-> .*<<(1, 4|2, 3)>>/,
    ],
  ],
  [
    "Repeated acknowledgment releases the next owner's closing lease",
    ["ReleaseStaysOwed", "AckCallbackIsolation"],
    baseAck,
    'IN IF (matches /\\ stopped) \\/ (s.slot.phase = "Releasing" /\\ s.slot.id # id /\\ <<id, handle>> \\in s.receipts)',
    [
      /phase \|-> "Releasing".*adopted \|-> \{1, 2\}.*receipts \|-> \{<<[12], [34]>>\}/,
      /phase \|-> "Free".*adopted \|-> \{1, 2\}.*receipts \|-> \{<<[12], [34]>>\}/,
    ],
  ],
  [
    "An old Talk acknowledgment matches the new Talk attempt by client kind",
    ["ReleaseStaysOwed", "AckCallbackIsolation"],
    baseAck,
    'IN IF (matches /\\ stopped) \\/ (s.slot.phase = "Releasing" /\\ id < s.slot.id /\\ Kind(id) = Kind(s.slot.id) /\\ <<id, handle>> \\in s.receipts)',
    [
      /^(?=.*sameKind \|-> TRUE).*id \|-> 2, phase \|-> "Releasing".*adopted \|-> \{1, 2\}.*receipts \|-> \{<<1, 3>>\}/,
      /^(?=.*sameKind \|-> TRUE).*phase \|-> "Free".*adopted \|-> \{1, 2\}.*receipts \|-> \{<<1, 3>>\}/,
    ],
  ],
  [
    "A duplicate Talk acknowledgment substitutes the newer stopped Talk resource",
    "AckCallbackIsolation",
    "IN IF matches /\\ stopped\n          THEN s' = [s EXCEPT !.slot = Free, !.receipts = @ \\cup {<<id, handle>>}]",
    `supplant == s.sameKind /\\ s.slot = Slot(Dictate, "Releasing") /\\
                         id = Talk /\\ <<id, handle>> \\in s.receipts /\\ Dictate \\in s.stopped
       IN IF (matches /\\ stopped) \\/ supplant
          THEN s' = [s EXCEPT !.slot = Free, !.receipts = @ \\cup
                         (IF supplant THEN {Receipt(Dictate)} ELSE {<<id, handle>>})]`,
    [
      /^(?=.*sameKind \|-> TRUE).*id \|-> 2, phase \|-> "Releasing".*stopped \|-> \{1, 2\}.*receipts \|-> \{<<1, 3>>\}/,
      /^(?=.*sameKind \|-> TRUE).*phase \|-> "Free".*receipts \|-> \{<<1, 3>>, <<2, 4>>\}/,
    ],
  ],
  [
    "An early acknowledgment manufactures stop evidence for the same live handle",
    ["AckCallbackIsolation", "CaptureFactsHaveSource", "ReceiptRequiresConfirmedStop"],
    "IN IF matches /\\ stopped\n          THEN s' = [s EXCEPT !.slot = Free,",
    `IN IF matches /\\ (stopped \\/ (s.sameKind /\\ id = Talk))
          THEN LET synthesized == IF stopped THEN s ELSE StopHandle(s, id)
               IN s' = [synthesized EXCEPT !.slot = Free,`,
    [
      /phase \|-> "Releasing".*live \|-> \{[12]\}.*stopped \|-> \{\}.*receipts \|-> \{\}/,
      /phase \|-> "Free".*live \|-> \{\}.*stopped \|-> \{[12]\}.*receipts \|-> \{<<[12], [34]>>\}/,
    ],
  ],
  [
    "An exact newer Talk acknowledgment revokes the still-live Dictate final",
    "OnlyDictateControlsFinal",
    "!.receipts = @ \\cup {<<id, handle>>}]",
    `!.receipts = @ \\cup {<<id, handle>>},
       !.result = IF Kind(id) = "Talk" /\\ Result(s) = "FinalPending" THEN "Retired" ELSE @]`,
    [
      /id \|-> 1, phase \|-> "Releasing".*receipts \|-> \{<<2, 4>>\}.*result \|-> "Sealed".*writes \|-> 0/,
      /phase \|-> "Free".*receipts \|-> \{<<1, 3>>, <<2, 4>>\}.*result \|-> "Retired".*writes \|-> 0/,
    ],
  ],
  [
    "Stop allows finalization without a release acknowledgment",
    ["NoFinalBeforeRelease", "NoWriteAfterRetirement", "FinalDeliveryMatchesAuthority"],
    '!.result = "Sealed"]',
    '!.result = IF s.busy = {Talk} /\\ s.admitted = {Dictate} THEN "FinalPending" ELSE "Sealed"]',
    [/phase \|-> "Releasing".*receipts \|-> \{\}.*result \|-> "FinalPending"/],
  ],
  ...[
    ["before", "~", "FALSE"],
    ["after", "", "TRUE"],
  ].map(([order, not, flag]) => [
    "Final writes after retirement " +
      order +
      " release acknowledgment and a new Talk grant",
    ["NoWriteAfterRetirement", "FinalDeliveryMatchesAuthority"],
    'IF Result(s) = "FinalPending"',
    `IF Result(s) = "FinalPending" \\/ (s.result = "Retired" /\\ s.slot = Slot(Talk, "Owned") /\\ Receipt(Dictate) \\in s.receipts /\\ ${not}s.retiredAfterAck)`,
    [
      new RegExp(
        `phase \\|-> "Owned".*retired \\|-> \\{2\\}.*receipts \\|-> \\{<<2, 4>>\\}.*result \\|-> "Retired".*retiredAfterAck \\|-> ${flag}`,
      ),
      /result \|-> "Written".*writes \|-> 1.*writtenWithTalk \|-> TRUE/,
    ],
  ]),
]

controls.push(
  ...["Reserved", "Releasing"].map((phase) => [
    "A delivered live final is ignored while the new Talk owner is " + phase,
    "FinalDeliveryMatchesAuthority",
    'IF Result(s) = "FinalPending"',
    `IF Result(s) = "FinalPending" /\\ s.slot # Slot(Talk, "${phase}")`,
    [
      new RegExp(
        `id \\|-> 1, phase \\|-> "${phase}".*receipts \\|-> \\{<<2, 4>>\\}.*result \\|-> "Sealed".*writes \\|-> 0`,
      ),
    ],
  ]),
)

const witnesses = [
  ["Talk", 1, 2],
  ["Dictate", 2, 1],
].flatMap(([client, id, owner]) =>
  ["Reserved", "Owned", "Releasing"].map((phase) => [
    client + " is Busy while the competitor is " + phase,
    `${id} \\in s.busy /\\ s.slot = Slot(${owner}, "${phase}") /\\ s.busyPhase = "${phase}"`,
    new RegExp(
      `id \\|-> ${owner}, phase \\|-> "${phase}".*busy \\|-> \\{${id}\\}.*busyPhase \\|-> "${phase}"`,
    ),
  ]),
)
witnesses.push(
  [
    "a denial releases a reservation",
    "s.denied = {Dictate} /\\ s.slot = Free",
    /phase \|-> "Free".*denied \|-> \{2\}/,
  ],
  [
    "cancellation before grant releases a reservation but not its pending callback",
    "s.retired = {Dictate} /\\ s.slot = Free /\\ Dictate \\in s.pending",
    /phase \|-> "Free".*pending \|-> \{2\}.*retired \|-> \{2\}/,
  ],
  [
    "a new owner starts after uncertain cleanup is confirmed, with a final still pending",
    's.slot = Slot(Talk, "Owned") /\\ Result(s) = "FinalPending" /\\ s.busyPhase = "Releasing" /\\ s.uncertain',
    /phase \|-> "Owned".*busy \|-> \{1\}.*receipts \|-> \{<<2, 4>>\}.*uncertain \|-> TRUE.*result \|-> "Sealed"/,
    [
      /phase \|-> "Releasing".*live \|-> \{2\}.*uncertain \|-> TRUE/,
      /phase \|-> "Releasing".*busy \|-> \{1\}.*receipts \|-> \{\}.*uncertain \|-> TRUE/,
    ],
  ],
  [
    "an exact acknowledgment follows a confirmed stop after uncertainty",
    "s.slot = Free /\\ s.uncertain /\\ s.receipts = {Receipt(Dictate)} /\\ confirmedStops = {Receipt(Dictate)}",
    /phase \|-> "Free".*receipts \|-> \{<<2, 4>>\}.*confirmedStops = \{<<2, 4>>\}/,
    [
      /id \|-> 2, phase \|-> "Releasing".*live \|-> \{2\}.*receipts \|-> \{\}.*uncertain \|-> TRUE.*confirmedStops = \{\}/,
      /id \|-> 2, phase \|-> "Releasing".*live \|-> \{\}.*stopped \|-> \{2\}.*receipts \|-> \{\}.*confirmedStops = \{<<2, 4>>\}/,
    ],
  ],
  [
    "a retired result still owes capture cleanup",
    's.slot = Slot(Dictate, "Releasing") /\\ s.result = "Retired"',
    /phase \|-> "Releasing".*retired \|-> \{2\}.*receipts \|-> \{\}.*result \|-> "Retired"/,
  ],
  [
    "a new owner starts after the former result is retired and its capture is released",
    's.slot = Slot(Talk, "Owned") /\\ s.result = "Retired" /\\ Dictate \\in Acknowledged',
    /phase \|-> "Owned".*receipts \|-> \{<<2, 4>>\}.*result \|-> "Retired"/,
  ],
  [
    "a still-live final can write with a newer owner",
    's.slot = Slot(Talk, "Owned") /\\ s.writtenWithTalk',
    /phase \|-> "Owned".*result \|-> "Written".*writes \|-> 1.*writtenWithTalk \|-> TRUE/,
    [
      /phase \|-> "Owned".*receipts \|-> \{<<2, 4>>\}.*result \|-> "Sealed".*writes \|-> 0/,
    ],
  ],
  [
    "a late Talk grant stops only the first handle after the second Talk takes the slot",
    's.sameKind /\\ s.slot = Slot(Dictate, "Owned") /\\ s.staleAfterSuccessor /\\ Talk \\in s.seen \\ s.adopted',
    /^(?=.*sameKind \|-> TRUE).*id \|-> 2, phase \|-> "Owned".*live \|-> \{2\}.*stopped \|-> \{1\}/,
    [/id \|-> 2, phase \|-> "Owned".*pending \|-> \{1\}.*live \|-> \{2\}/],
  ],
  [
    "a still-live Dictate final can write after the newer Talk has acknowledged release",
    's.laterTalk /\\ s.writtenAfterTalkAck /\\ s.result = "Written"',
    /phase \|-> "Free".*receipts \|-> \{<<1, 3>>, <<2, 4>>\}.*result \|-> "Written".*writtenAfterTalkAck \|-> TRUE.*laterTalk \|-> TRUE/,
    [
      /phase \|-> "Free".*receipts \|-> \{<<1, 3>>, <<2, 4>>\}.*result \|-> "Sealed".*writes \|-> 0/,
    ],
  ],
)

witnesses.push(
  ...["Reserved", "Releasing"].map((phase) => [
    "a still-live Dictate final writes with later Talk " + phase,
    `s.laterTalk /\\ s.slot = Slot(Talk, "${phase}") /\\ s.writePhase = "${phase}"`,
    new RegExp(
      `id \\|-> 1, phase \\|-> "${phase}".*receipts \\|-> \\{<<2, 4>>\\}.*result \\|-> "Written".*writePhase \\|-> "${phase}"`,
    ),
  ]),
)

await verifyControls(
  new URL("./DesktopCaptureLease", import.meta.url),
  controls,
  describeCaptureState,
)
await verifyControls(
  new URL("./DesktopCaptureLease", import.meta.url),
  witnesses.map(([name, condition, lastState, priorStates = []], index) => {
    const rule = "Reachability" + (index + 1)
    return [
      name,
      rule,
      "\n=============================================================================",
      `\n${rule} == ~(${condition})\n\n=============================================================================`,
      [...priorStates, lastState],
      rule,
    ]
  }),
  describeCaptureState,
)
