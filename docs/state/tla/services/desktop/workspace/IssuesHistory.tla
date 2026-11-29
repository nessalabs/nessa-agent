---- MODULE IssuesHistory ----
\* The store's history under the window's copy. While the window is away the
\* store may be recreated (a new incarnation) or restored from a backup (the
\* same incarnation, numbers gone back, so the window's cursor is ahead).
\* Either way the feed answers resumed: false, and the window pages a new copy
\* beside the old one and swaps it in when complete. Cards cannot be dragged
\* while the copy is not live, so no move is based on another history.
EXTENDS Naturals

CONSTANTS MaxVer

\* epoch is the store's history (ghost), moved on by every recreate or
\* restore. inc is the incarnation the store reports. rewound: the store's
\* numbers went back under the window's cursor.
VARIABLES ver, epoch, inc, rewound, restores, phase, held, heldInc,
          heldEpoch, staged, req, cross
vars == <<ver, epoch, inc, rewound, restores, phase, held, heldInc,
          heldEpoch, staged, req, cross>>

Init ==
  /\ ver = 1 /\ epoch = 1 /\ inc = 1 /\ rewound = FALSE /\ restores = 0
  /\ phase = "Live" /\ held = 1 /\ heldInc = 1 /\ heldEpoch = 1
  /\ staged = 0 /\ req = 0 /\ cross = FALSE

Change ==
  /\ ver < MaxVer /\ ver' = ver + 1
  /\ UNCHANGED <<epoch, inc, rewound, restores, phase, held, heldInc, heldEpoch, staged, req, cross>>

Frame ==
  /\ phase = "Live" /\ held < ver /\ held' = ver
  /\ UNCHANGED <<ver, epoch, inc, rewound, restores, phase, heldInc, heldEpoch, staged, req, cross>>

\* A drag sends the version the card was drawn at (req = base; 0: none).
Move ==
  /\ phase = "Live" /\ req = 0
  /\ req' = held
  /\ UNCHANGED <<ver, epoch, inc, rewound, restores, phase, held, heldInc, heldEpoch, staged, cross>>

\* The gateway compares versions only; it cannot tell another history.
Serve ==
  /\ req # 0 /\ phase # "Down"
  /\ IF ver = req /\ ver < MaxVer
     THEN /\ ver' = ver + 1 /\ cross' = (cross \/ heldEpoch # epoch)
     ELSE UNCHANGED <<ver, cross>>
  /\ req' = 0
  /\ UNCHANGED <<epoch, inc, rewound, restores, phase, held, heldInc, heldEpoch, staged>>

Drop ==
  /\ phase = "Live" /\ phase' = "Down" /\ req' = 0
  /\ UNCHANGED <<ver, epoch, inc, rewound, restores, held, heldInc, heldEpoch, staged, cross>>

Restore(recreate) ==
  /\ phase = "Down" /\ restores < 1
  /\ restores' = 1 /\ epoch' = epoch + 1 /\ ver' = 1
  /\ inc' = IF recreate THEN inc + 1 ELSE inc
  /\ rewound' = ~recreate
  /\ UNCHANGED <<phase, held, heldInc, heldEpoch, staged, req, cross>>

\* resumed: true only in the same incarnation with a cursor the store has
\* reached (no cursor_ahead); otherwise resumed: false and a new copy.
Resubscribe ==
  /\ phase = "Down"
  /\ IF inc = heldInc /\ ~rewound
     THEN phase' = "Live"
     ELSE phase' = "Staging"
  /\ UNCHANGED <<ver, epoch, inc, rewound, restores, held, heldInc, heldEpoch, staged, req, cross>>

\* The new copy's page is staged; complete, it replaces the old one at once.
StagePage ==
  /\ phase = "Staging" /\ staged = 0
  /\ staged' = ver
  /\ UNCHANGED <<ver, epoch, inc, rewound, restores, phase, held, heldInc, heldEpoch, req, cross>>

Swap ==
  /\ phase = "Staging" /\ staged > 0
  /\ held' = staged /\ staged' = 0
  /\ heldInc' = inc /\ heldEpoch' = epoch /\ rewound' = FALSE
  /\ phase' = "Live"
  /\ UNCHANGED <<ver, epoch, inc, restores, req, cross>>

Next ==
  \/ Change \/ Frame \/ Move \/ Serve \/ Drop \/ Resubscribe \/ StagePage \/ Swap
  \/ Restore(TRUE) \/ Restore(FALSE)

\* A copy of the current history holds nothing newer than the store.
HeldIsReal == heldEpoch = epoch => held <= ver
\* Live means the copy belongs to the store's current history.
LiveIsCurrentHistory == phase = "Live" => heldEpoch = epoch
\* No move based on another history is ever taken.
NoCrossHistory == ~cross
\* Once loaded, the board never paints an empty copy.
NoEmptyPaint == held > 0

Spec == Init /\ [][Next]_vars
====
