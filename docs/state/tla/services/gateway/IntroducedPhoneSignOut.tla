---- MODULE IntroducedPhoneSignOut ----
\* The computer's Nessa Cloud sign-in ends while a phone introduces itself.
\*
\* Owners, one fact each:
\*  - the computer's sign-in owns whether a phone can be checked;
\*  - GatewayPairing owns the count of sign-ins that ended, which it bumps
\*    before it ends the records it finds waiting;
\*  - the credential registry owns the record.
\* What two asks do to each other is AccountIntroducedPhone's.
EXTENDS Naturals

VARIABLES signIn, count, ender, ask, seen, rec
vars == <<signIn, count, ender, ask, seen, rec>>

Enders == {"idle", "stopped", "counted", "done"}
AskPcs == {"idle", "read", "checked", "committed", "done", "refused"}
Recs == {"none", "waiting", "approved", "signedOut"}

\* Implementation switches. Each negative control turns one off.
RereadCount == TRUE   \* an ask reads the count again after its commit
CountFirst == TRUE    \* the count moves before the waiting records end
ReadFirst == TRUE     \* an ask reads the count before it is checked

Init ==
    /\ signIn = TRUE
    /\ count = 0
    /\ ender = "idle"
    /\ ask = "idle"
    /\ seen = 0
    /\ rec = "none"

EndRecord == IF rec = "waiting" THEN "signedOut" ELSE rec

\* No later check passes.
StopsChecks ==
    /\ ender = "idle"
    /\ ender' = "stopped"
    /\ signIn' = FALSE
    /\ UNCHANGED <<count, ask, seen, rec>>

FirstEnd ==
    /\ ender = "stopped"
    /\ ender' = "counted"
    /\ IF CountFirst
          THEN count' = count + 1 /\ UNCHANGED rec
          ELSE rec' = EndRecord /\ UNCHANGED count
    /\ UNCHANGED <<signIn, ask, seen>>

SecondEnd ==
    /\ ender = "counted"
    /\ ender' = "done"
    /\ IF CountFirst
          THEN rec' = EndRecord /\ UNCHANGED count
          ELSE count' = count + 1 /\ UNCHANGED rec
    /\ UNCHANGED <<signIn, ask, seen>>

ReadsCount ==
    /\ ask = "idle"
    /\ ask' = "read"
    /\ seen' = count
    /\ UNCHANGED <<signIn, count, ender, rec>>

Checks ==
    /\ ask = "read"
    /\ ask' = IF signIn THEN "checked" ELSE "refused"
    /\ UNCHANGED <<signIn, count, ender, seen, rec>>

Commits ==
    /\ ask = "checked"
    /\ ask' = "committed"
    /\ seen' = IF ReadFirst THEN seen ELSE count
    /\ rec' = "waiting"
    /\ UNCHANGED <<signIn, count, ender>>

Settles ==
    /\ ask = "committed"
    /\ ask' = "done"
    /\ rec' = IF RereadCount /\ count # seen THEN EndRecord ELSE rec
    /\ UNCHANGED <<signIn, count, ender, seen>>

OwnerApproves ==
    /\ rec = "waiting"
    /\ rec' = "approved"
    /\ UNCHANGED <<signIn, count, ender, ask, seen>>

Next ==
    \/ StopsChecks \/ FirstEnd \/ SecondEnd
    \/ ReadsCount \/ Checks \/ Commits \/ Settles
    \/ OwnerApproves

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ signIn \in BOOLEAN
    /\ count \in 0..1
    /\ ender \in Enders
    /\ ask \in AskPcs
    /\ seen \in 0..1
    /\ rec \in Recs

\* Once both are finished, no phone waits for a sign-in that is over.
NothingWaitsSignedOut ==
    ender = "done" /\ ask \in {"done", "refused", "idle"} => rec # "waiting"

\* The owner's answer outlives the sign-in.
ApprovedStays == [][rec = "approved" => rec' = "approved"]_vars

\* A record ends this way only when the sign-in did end.
EndedForItsCause == rec = "signedOut" => ~signIn

====
