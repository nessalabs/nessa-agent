import { verifyControls } from "../run-lifecycle-controls.mjs"

const controls = [
  [
    "abort in the permission-to-capture gap leaves a granted track live",
    "RetiredTrackStopped",
    "IN s' = StopTrack(retired, s.current)",
    "IN s' = IF s.current \\in s.handoff THEN retired ELSE StopTrack(retired, s.current)",
    [
      /tracks \|-> \{1\}.*handoff \|-> \{1\}.*setup \|-> \{\}/,
      /aborted \|-> \{1\}.*tracks \|-> \{1\}.*handoff \|-> \{1\}/,
    ],
  ],
  [
    "late grant for the old Talk connection stops the newer track",
    ["RetiredTrackStopped", "LiveTrackNotStopped", "OnlyCurrentConnectionPublished"],
    "ELSE s' = StopTrack(granted, id)",
    "ELSE s' = StopTrack(granted, IF s.current \\in s.tracks THEN s.current ELSE id)",
    [
      /current \|-> 2.*pending \|-> \{1\}.*aborted \|-> \{1\}.*tracks \|-> \{2\}/,
      /tracks \|-> \{1\}.*stopped \|-> \{2\}/,
    ],
  ],
  [
    "aborted handoff stops its handle twice",
    "EveryTrackAccountedFor",
    "IF id \\notin state.tracks THEN state",
    "IF id \\notin state.tracks /\\ id \\notin state.stopped THEN state",
    [/aborted \|-> \{1\}.*stopped \|-> \{1\}.*handoff \|-> \{1\}/, /stopAgain \|-> TRUE/],
  ],
  [
    "retired Talk continuation starts peer setup after the newer grant",
    "NoStalePeerSetup",
    "beginSetup == ownsTrack",
    "beginSetup == ownsTrack \\/ (id < s.current /\\ s.current \\in s.tracks)",
    [
      /current \|-> 2.*tracks \|-> \{2\}.*stopped \|-> \{1\}.*handoff \|-> \{1, 2\}/,
      /setup \|-> \{1\}.*staleSetup \|-> TRUE/,
    ],
  ],
  [
    "late connection publishes after Talk reconnects",
    "OnlyCurrentConnectionPublished",
    "IN IF Live(id)\n          THEN s' = [returned EXCEPT",
    "IN IF Live(id) \\/ id < s.current\n          THEN s' = [returned EXCEPT",
    [/current \|-> 2.*aborted \|-> \{1\}.*setup \|-> \{1\}/, /published \|-> 1/],
  ],
]

await verifyControls(new URL("./TalkPermissionHandoff", import.meta.url), controls)
