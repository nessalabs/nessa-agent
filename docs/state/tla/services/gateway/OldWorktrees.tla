---------------------------- MODULE OldWorktrees ----------------------------
EXTENDS Integers

None == 9
Week == 2
Last == 3
VARIABLES now, kept, changed, since, saved, on, canSave, step, tried, wrong
vars == <<now, kept, changed, since, saved, on, canSave, step, tried, wrong>>

Init ==
  /\ now = 0 /\ kept = TRUE /\ changed = 0 /\ since = None
  /\ saved = FALSE /\ on \in BOOLEAN /\ canSave \in BOOLEAN /\ step = "idle"
  /\ tried = None /\ wrong = "no"

IsSet == since # None /\ since <= now
IsDue == IsSet /\ now - since >= Week
IsQuiet == changed <= now /\ now - changed >= Week
Fault ==
  IF ~on THEN "off"
  ELSE IF changed <= now /\ now - changed < Week THEN "early"
  ELSE IF tried # None /\ tried <= now /\ now - tried < Week THEN "often"
  ELSE wrong

Begins ==
  /\ step = "idle" /\ kept /\ ~IsSet
  /\ since' = now
  /\ UNCHANGED <<now, kept, changed, saved, on, canSave, step, tried, wrong>>
Waits ==
  /\ step = "idle" /\ kept /\ on /\ IsDue /\ ~IsQuiet
  /\ since' = IF changed <= now THEN changed ELSE now
  /\ UNCHANGED <<now, kept, changed, saved, on, canSave, step, tried, wrong>>
Starts ==
  /\ step = "idle" /\ kept /\ on /\ IsDue /\ IsQuiet
  /\ step' = "clears" /\ wrong' = Fault
  /\ UNCHANGED <<now, kept, changed, since, saved, on, canSave, tried>>
Clears ==
  /\ step = "clears" /\ canSave
  /\ saved' = TRUE /\ kept' = FALSE /\ step' = "idle"
  /\ UNCHANGED <<now, changed, since, on, canSave, tried, wrong>>
CanNot ==
  /\ step = "clears" /\ ~canSave
  /\ since' = now /\ tried' = now /\ step' = "idle"
  /\ UNCHANGED <<now, kept, changed, saved, on, canSave, wrong>>
Stops ==
  /\ step = "clears" /\ step' = "idle"
  /\ UNCHANGED <<now, kept, changed, since, saved, on, canSave, tried, wrong>>

SomeoneWrites ==
  /\ kept /\ changed' = now /\ saved' = FALSE
  /\ UNCHANGED <<now, kept, since, on, canSave, step, tried, wrong>>
SomeoneRemoves ==
  /\ step = "idle" /\ kept /\ canSave
  /\ saved' = TRUE /\ kept' = FALSE
  /\ UNCHANGED <<now, changed, since, on, canSave, step, tried, wrong>>
SomeoneBringsBack ==
  /\ step = "idle" /\ ~kept
  /\ kept' = TRUE /\ changed' = now /\ since' = None /\ tried' = None /\ saved' = FALSE
  /\ UNCHANGED <<now, on, canSave, step, wrong>>
SomeoneTurnsIt ==
  /\ on' = ~on
  /\ UNCHANGED <<now, kept, changed, since, saved, canSave, step, tried, wrong>>
TimeGoes ==
  /\ now < Last /\ now' = now + 1
  /\ UNCHANGED <<kept, changed, since, saved, on, canSave, step, tried, wrong>>
TheClockGoesBack ==
  /\ now > 0 /\ now' = now - 1
  /\ tried' = IF tried # None /\ tried > now - 1 THEN now - 1 ELSE tried
  /\ UNCHANGED <<kept, changed, since, saved, on, canSave, step, wrong>>

Next ==
  \/ Begins \/ Waits \/ Starts \/ Clears \/ CanNot \/ Stops
  \/ SomeoneWrites \/ SomeoneRemoves \/ SomeoneBringsBack \/ SomeoneTurnsIt
  \/ TimeGoes \/ TheClockGoesBack
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ now \in 0..Last /\ kept \in BOOLEAN /\ changed \in 0..Last
  /\ since \in (0..Last) \cup {None} /\ saved \in BOOLEAN /\ on \in BOOLEAN
  /\ canSave \in BOOLEAN /\ step \in {"idle", "clears"} /\ tried \in (0..Last) \cup {None}
  /\ wrong \in {"no", "off", "early", "often"}
NothingLost == ~kept => saved
OnlyWhenOn == wrong # "off"
OnlyWhatIsOld == wrong # "early"
OnlyWhatCanBeSavedGoes == ~canSave => kept
TriedOnceAWeek == wrong # "often"
NeverStuck ==
  /\ (step = "idle" /\ kept /\ ~IsSet) => ENABLED Begins
  /\ (step = "idle" /\ kept /\ on /\ IsDue) => ENABLED (Waits \/ Starts)
  /\ (step = "idle" /\ kept /\ since # None) => (since - now < Week \/ ENABLED Begins)
  /\ step = "clears" => ENABLED (Clears \/ CanNot)
=============================================================================
