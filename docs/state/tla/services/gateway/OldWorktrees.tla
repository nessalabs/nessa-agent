---------------------------- MODULE OldWorktrees ----------------------------
EXTENDS Integers

None == 9
Week == 2
Last == 3
VARIABLES now, kept, changed, since, saved, on, canSave, step, tried, used, wrong
vars == <<now, kept, changed, since, saved, on, canSave, step, tried, used, wrong>>

Init ==
  /\ now = 0 /\ kept = TRUE /\ changed = 0 /\ since = None
  /\ saved = FALSE /\ on \in BOOLEAN /\ canSave \in BOOLEAN /\ step = "idle"
  /\ tried = None /\ used = FALSE /\ wrong = "no"

IsSet == since # None /\ since <= now
IsDue == IsSet /\ now - since >= Week
IsQuiet == changed <= now /\ now - changed >= Week
Fault ==
  IF ~on THEN "off"
  ELSE IF used THEN "used"
  ELSE IF changed <= now /\ now - changed < Week THEN "early"
  ELSE IF tried # None /\ tried <= now /\ now - tried < Week THEN "often"
  ELSE wrong

Begins ==
  /\ step = "idle" /\ kept /\ ~IsSet
  /\ since' = now
  /\ UNCHANGED <<now, kept, changed, saved, on, canSave, step, tried, used, wrong>>
Waits ==
  /\ step = "idle" /\ kept /\ on /\ IsDue /\ (used \/ ~IsQuiet)
  /\ since' = IF ~used /\ changed <= now THEN changed ELSE now
  /\ UNCHANGED <<now, kept, changed, saved, on, canSave, step, tried, used, wrong>>
Starts ==
  /\ step = "idle" /\ kept /\ on /\ IsDue /\ ~used /\ IsQuiet
  /\ step' = "clears" /\ wrong' = Fault
  /\ UNCHANGED <<now, kept, changed, since, saved, on, canSave, tried, used>>
Forgets == changed' = 0 /\ since' = None /\ tried' = None /\ used' = FALSE
Clears ==
  /\ step = "clears" /\ canSave /\ Forgets
  /\ saved' = TRUE /\ kept' = FALSE /\ step' = "idle"
  /\ wrong' = IF step = "used" THEN "newer" ELSE wrong
  /\ UNCHANGED <<now, on, canSave>>
CanNot ==
  /\ step = "used" \/ (step = "clears" /\ ~canSave)
  /\ since' = now /\ tried' = (IF canSave THEN None ELSE now) /\ step' = "idle"
  /\ UNCHANGED <<now, kept, changed, saved, on, canSave, used, wrong>>
Stops ==
  /\ step # "idle" /\ step' = "idle"
  /\ UNCHANGED <<now, kept, changed, since, saved, on, canSave, tried, used, wrong>>

Seen == IF step = "idle" THEN "idle" ELSE "used"
SomeoneWrites ==
  /\ kept /\ changed' = now /\ saved' = FALSE /\ step' = Seen
  /\ UNCHANGED <<now, kept, since, on, canSave, tried, used, wrong>>
SomeoneWorksInIt ==
  /\ kept /\ ~used /\ used' = TRUE /\ step' = Seen
  /\ UNCHANGED <<now, kept, changed, since, saved, on, canSave, tried, wrong>>
SomeoneIsDone ==
  /\ used /\ used' = FALSE
  /\ UNCHANGED <<now, kept, changed, since, saved, on, canSave, step, tried, wrong>>
SomeoneRemoves ==
  /\ step = "idle" /\ kept /\ canSave /\ Forgets
  /\ saved' = TRUE /\ kept' = FALSE
  /\ UNCHANGED <<now, on, canSave, step, wrong>>
SomeoneBringsBack ==
  /\ step = "idle" /\ ~kept
  /\ kept' = TRUE /\ changed' = now /\ since' = None /\ tried' = None /\ saved' = FALSE
  /\ UNCHANGED <<now, on, canSave, step, used, wrong>>
SomeoneTurnsIt ==
  /\ on' = ~on
  /\ UNCHANGED <<now, kept, changed, since, saved, canSave, step, tried, used, wrong>>
TimeGoes ==
  /\ now < Last /\ now' = now + 1
  /\ UNCHANGED <<kept, changed, since, saved, on, canSave, step, tried, used, wrong>>
TheClockGoesBack ==
  /\ now > 0 /\ now' = now - 1
  /\ tried' = IF tried # None /\ tried > now - 1 THEN now - 1 ELSE tried
  /\ UNCHANGED <<kept, changed, since, saved, on, canSave, step, used, wrong>>

Moves ==
  \/ Begins \/ Waits \/ Starts \/ Clears \/ CanNot \/ Stops
  \/ SomeoneWrites \/ SomeoneWorksInIt \/ SomeoneIsDone \/ SomeoneRemoves \/ SomeoneBringsBack \/ SomeoneTurnsIt
  \/ TimeGoes \/ TheClockGoesBack
Next == wrong = "no" /\ Moves
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ now \in 0..Last /\ kept \in BOOLEAN /\ changed \in 0..Last
  /\ since \in (0..Last) \cup {None} /\ saved \in BOOLEAN /\ on \in BOOLEAN
  /\ canSave \in BOOLEAN /\ step \in {"idle", "clears", "used"} /\ used \in BOOLEAN /\ tried \in (0..Last) \cup {None}
  /\ wrong \in {"no", "off", "used", "early", "often", "newer"}
NothingLost == ~kept => saved
OnlyWhenOn == wrong # "off"
OnlyWhatIsOld == wrong # "early"
NotUnderAChat == wrong # "used"
NotWhileItChanges == wrong # "newer"
OnlyWhatCanBeSavedGoes == ~canSave => kept
TriedOnceAWeek == wrong # "often"
NeverStuck ==
  /\ (step = "idle" /\ kept /\ ~IsSet) => ENABLED Begins
  /\ (step = "idle" /\ kept /\ on /\ IsDue) => ENABLED (Waits \/ Starts)
  /\ (step = "idle" /\ kept /\ since # None) => (since - now < Week \/ ENABLED Begins)
  /\ step # "idle" => ENABLED (Clears \/ CanNot)
=============================================================================
