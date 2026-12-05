import { verifyControls } from "../run-lifecycle-controls.mjs"

const witnesses = [
  ["idle close", "NoIdleHideWitness", [/phase \|-> "Waiting"/, /hidden \|-> TRUE/]],
  [
    "capture stops before hide",
    "NoCaptureHideWitness",
    [
      /physical \|-> "Live"/,
      /physical \|-> "Draining"/,
      /physical \|-> "Clear"/,
      /hidden \|-> TRUE/,
    ],
  ],
  [
    "late permission grant stops before hide",
    "NoLateGrantHideWitness",
    [
      /physical \|-> "Pending"/,
      /physical \|-> "Canceled"/,
      /physical \|-> "Draining"/,
      /physical \|-> "Clear"/,
      /hidden \|-> TRUE/,
    ],
  ],
  [
    "native click precedes a final that wins renderer dispatch",
    "NoClickBeforeFinalWitness",
    [/phase \|-> "Waiting"/, /write \|-> "AfterClick"/, /hidden \|-> TRUE/],
  ],
  [
    "delivered preparation precedes a discarded final",
    "NoDiscardedFinalWitness",
    [/retired \|-> TRUE/, /write \|-> "Discarded"/, /hidden \|-> TRUE/],
  ],
  [
    "late preparation may retire after timeout without hiding",
    "NoTimeoutRetirementWitness",
    [/conflict \|-> "Timeout"/, /retired \|-> TRUE/],
  ],
  [
    "a fresh close works after reopen",
    "NoReopenWitness",
    [/conflict \|-> "Reopen"/, /hidden \|-> TRUE/],
  ],
  [
    "a fresh close works after reload",
    "NoReloadWitness",
    [/conflict \|-> "Reload"/, /hidden \|-> TRUE/],
  ],
  [
    "verified open allows fresh admission",
    "NoReadmissionWitness",
    [/retired \|-> TRUE/, /admission \|-> "Fresh"/],
  ],
  [
    "close times out while canceled permission remains outstanding",
    "NoTimeoutPendingWitness",
    [/physical \|-> "Pending"/, /physical \|-> "Canceled"/, /phase \|-> "Failed"/],
  ],
  [
    "reload refuses admission while the outgoing permission is unconfirmed",
    "NoReloadPendingWitness",
    [
      /physical \|-> "Canceled"/,
      /conflict \|-> "Reload"/,
      /admission \|-> "Refused"/,
      /captureProved \|-> TRUE/,
    ],
  ],
  [
    "reopen refuses admission while outgoing permission is unconfirmed",
    "NoReopenPendingWitness",
    [
      /physical \|-> "Canceled"/,
      /conflict \|-> "Reopen"/,
      /admission \|-> "Refused"/,
      /captureProved \|-> TRUE/,
    ],
  ],
  [
    "new OpenGrant retires the old eligible final even without Prepare",
    "NoGrantRetiresFinalWitness",
    [/phase \|-> "Waiting"/, /conflict \|-> "Reopen"/, /grantRetiredFinal \|-> TRUE/],
  ],
  [
    "retired sender with current payload is refused before current sender hides",
    "NoCurrentPayloadFromOldSenderWitness",
    [/conflict \|-> "Reload"/, /refusedOldSender \|-> TRUE/, /hideIssued \|-> TRUE/],
  ],
  [
    "synchronous native hide failure consumes the flight without hiding",
    "NoHideFailureWitness",
    [/phase \|-> "Waiting"/, /phase \|-> "Failed".*hideIssued \|-> TRUE/],
  ],
]

await verifyControls(
  new URL("./open-dismiss-and-reopen-the-desktop-window", import.meta.url),
  [],
  { witnesses },
)
