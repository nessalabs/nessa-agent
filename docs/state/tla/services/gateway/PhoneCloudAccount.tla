---- MODULE PhoneCloudAccount ----
\* One phone and its sign-ins to Nessa Cloud, as the same or as another person.
\* A sign-in waits in the browser, is finished at the service, and is then kept
\* on the phone. The person can sign out, start another sign-in or remove the
\* phone from another device at any of those moments, the keychain can fail, and
\* what the service says about a sign-in can arrive late. One run has one sign-out
\* and one mishap, a removal or a failing keychain, which keeps it small. A sign-in
\* that comes to nothing stays in the browser.
EXTENDS Naturals

OneFinishesAtATime == TRUE
LookBeforeFinishing == TRUE
LookBeforeKeeping == TRUE
KeepWhatWasFinished == TRUE
LeaveTheOtherPerson == TRUE
LeaveWhatIsNotKept == TRUE
HearOnlyForItsOwn == TRUE
HearAfterFinishing == TRUE

SignIns == 1..3
Nobody == 0

VARIABLES
  person,     \* whose account each sign-in is for
  step,       \* "new", "browser", "finishing" or "over"
  latest,     \* the sign-in that began last
  cancelled,  \* sign-ins that were under way when the person signed out
  rows,       \* what the service lists for this phone
  kept,       \* the sign-in this phone works with, or Nobody
  out,        \* the person signed out
  leaving,    \* ended here, and the service may not know it yet
  refused,    \* the service refused a call of this sign-in; the news is on its way
  told,       \* the sign-in the phone says was ended somewhere else, or Nobody
  elsewhere,  \* removed from another device
  unsaved     \* the keychain failed after one was finished
vars == <<person, step, latest, cancelled, rows, kept, out, leaving, refused,
          told, elsewhere, unsaved>>

People == {"a", "b"}

TypeOK ==
  /\ person \in [SignIns -> People]
  /\ step \in [SignIns -> {"new", "browser", "finishing", "over"}]
  /\ latest \in 0..3
  /\ cancelled \subseteq SignIns
  /\ rows \subseteq SignIns
  /\ kept \in 0..3
  /\ out \in BOOLEAN
  /\ leaving \subseteq SignIns
  /\ refused \subseteq SignIns
  /\ told \in 0..3
  /\ elsewhere \subseteq SignIns
  /\ unsaved \in BOOLEAN

\* It begins with the first sign-in kept. The second is for the same person as the
\* other two or for somebody else.
Init ==
  /\ person \in {p \in [SignIns -> People] : p[1] = "a" /\ p[3] = "a"}
  /\ step = [n \in SignIns |-> IF n = 1 THEN "over" ELSE "new"]
  /\ latest = 1
  /\ cancelled = {}
  /\ rows = {1}
  /\ kept = 1
  /\ out = FALSE
  /\ leaving = {}
  /\ refused = {}
  /\ told = Nobody
  /\ elsewhere = {}
  /\ unsaved = FALSE

Begins(n) ==
  /\ step[n] = "new"
  /\ step[n - 1] # "new"
  /\ step' = [step EXCEPT ![n] = "browser"]
  /\ latest' = n
  /\ UNCHANGED <<person, cancelled, rows, kept, out, leaving, refused, told,
                 elsewhere, unsaved>>

\* The service gives a phone one row for each person.
Finishes(n) ==
  /\ step[n] = "browser"
  /\ OneFinishesAtATime => \A m \in SignIns : step[m] # "finishing"
  /\ LookBeforeFinishing => latest = n /\ n \notin cancelled
  /\ step' = [step EXCEPT ![n] = "finishing"]
  /\ rows' = {m \in rows : person[m] # person[n]} \cup {n}
  /\ UNCHANGED <<person, latest, cancelled, kept, out, leaving, refused, told,
                 elsewhere, unsaved>>

MayKeep(n) ==
  /\ LookBeforeKeeping => n \notin cancelled
  /\ KeepWhatWasFinished \/ latest = n

Keeps(n) ==
  /\ step[n] = "finishing"
  /\ step' = [step EXCEPT ![n] = "over"]
  /\ IF MayKeep(n)
     THEN /\ kept' = n
          /\ told' = Nobody
          /\ leaving' = IF kept # Nobody /\ person[kept] # person[n] /\ LeaveTheOtherPerson
                        THEN leaving \cup {kept} ELSE leaving
     ELSE /\ leaving' = IF LeaveWhatIsNotKept THEN leaving \cup {n} ELSE leaving
          /\ UNCHANGED <<kept, told>>
  /\ UNCHANGED <<out, person, latest, cancelled, rows, refused, elsewhere, unsaved>>

CannotSave(n) ==
  /\ step[n] = "finishing"
  /\ ~unsaved /\ elsewhere = {}
  /\ step' = [step EXCEPT ![n] = "over"]
  /\ unsaved' = TRUE
  /\ leaving' = IF LeaveWhatIsNotKept THEN leaving \cup {n} ELSE leaving
  /\ UNCHANGED <<person, latest, cancelled, rows, kept, out, refused, told, elsewhere>>

SignsOut ==
  /\ ~out
  /\ out' = TRUE
  /\ kept # Nobody \/ \E n \in SignIns : step[n] \in {"browser", "finishing"} /\ n \notin cancelled
  /\ cancelled' = cancelled \cup {n \in SignIns : step[n] \in {"browser", "finishing"}}
  /\ kept' = Nobody
  /\ told' = Nobody
  /\ leaving' = IF kept = Nobody THEN leaving ELSE leaving \cup {kept}
  /\ UNCHANGED <<person, step, latest, rows, refused, elsewhere, unsaved>>

\* The service ends them. Asking again after a lost answer changes nothing more.
Leaves ==
  /\ leaving # {}
  /\ rows' = rows \ leaving
  /\ leaving' = {}
  /\ UNCHANGED <<person, step, latest, cancelled, kept, out, refused, told,
                 elsewhere, unsaved>>

\* Removing one that is leaving anyway changes nothing.
RemovedElsewhere(n) ==
  /\ n \in rows \ leaving
  /\ elsewhere = {} /\ ~unsaved
  /\ rows' = rows \ {n}
  /\ elsewhere' = {n}
  /\ UNCHANGED <<person, step, latest, cancelled, kept, out, leaving, refused,
                 told, unsaved>>

IsRefused ==
  /\ kept # Nobody
  /\ kept \notin rows
  /\ refused' = refused \cup {kept}
  /\ UNCHANGED <<person, step, latest, cancelled, rows, kept, out, leaving, told,
                 elsewhere, unsaved>>

HearsOf(n) ==
  /\ n \in refused
  /\ HearAfterFinishing => \A m \in SignIns : step[m] # "finishing"
  /\ refused' = refused \ {n}
  /\ IF kept # Nobody /\ (HearOnlyForItsOwn => kept = n)
     THEN kept' = Nobody /\ told' = kept
     ELSE UNCHANGED <<kept, told>>
  /\ UNCHANGED <<person, step, latest, cancelled, rows, out, leaving, elsewhere, unsaved>>

\* Must be reachable: a probe expects each to break.
NeverToldOfAnEnd == told = Nobody
NeverLeavesTwo == ~(\E n, m \in leaving : n # m)
NeverKeepsAfterNewerBegan == ~(kept = 2 /\ step[3] = "browser")

\* What the service lists for this phone is known to the phone, which works
\* with it, ends it, or is about to do one of the two.
NothingIsLeftBehind ==
  \A n \in rows : n = kept \/ n \in leaving \/ step[n] = "finishing"

\* After signing out, a sign-in that had begun before never signs the phone in.
SignedOutStaysSignedOut == kept \notin cancelled

\* An earlier sign-in never takes the place of a later one.
TheLatestStays ==
  kept # Nobody =>
    \A n \in SignIns : n > kept /\ step[n] = "over" => n \notin rows \/ n \in leaving

\* The phone says "ended somewhere else" only when it was. A failing keychain
\* can cost the earlier sign-in too, because the service has replaced it.
ToldOnlyWhenTrue == told # Nobody => told \in elsewhere \/ unsaved

\* The phone never ends what it works with by its own doing.
WhatIsKeptCounts ==
  kept # Nobody =>
    \/ kept \in rows
    \/ kept \in elsewhere
    \/ unsaved
    \/ \E n \in SignIns : step[n] = "finishing"

\* A step that already broke a rule isn't followed further, which keeps the
\* controls small.
Next ==
  /\ NothingIsLeftBehind /\ TheLatestStays /\ ToldOnlyWhenTrue /\ WhatIsKeptCounts
  /\ \/ \E n \in 2..3 : Begins(n)
     \/ \E n \in 2..3 : Finishes(n) \/ Keeps(n) \/ CannotSave(n)
     \/ \E n \in SignIns : RemovedElsewhere(n) \/ HearsOf(n)
     \/ SignsOut
     \/ Leaves
     \/ IsRefused

Spec == Init /\ [][Next]_vars
====
