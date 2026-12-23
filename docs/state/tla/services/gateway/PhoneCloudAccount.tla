---- MODULE PhoneCloudAccount ----
\* One phone and its sign-ins to Nessa Cloud, as the same or as another person.
\* A sign-in waits in the browser, is finished at the service, and is then kept
\* on the phone. The person can sign out, start another sign-in or remove the
\* phone from another device at any of those moments, the keychain can fail, the
\* service's answer can be lost, and what it says about a sign-in can arrive late.
\* One run has one sign-out and one mishap, which keeps it small. A sign-in that
\* comes to nothing stays in the browser, and a sign-out that can't be saved
\* changes nothing.
EXTENDS Naturals

OneFinishesAtATime == TRUE
LookBeforeFinishing == TRUE
LookBeforeKeeping == TRUE
KeepWhatWasFinished == TRUE
LeaveTheOtherPerson == TRUE
LeaveWhatIsNotKept == TRUE
HearOnlyForItsOwn == TRUE
DoubtBeforeFinishing == TRUE
DoubtWhatIsNotKept == TRUE
DoubtWhatMayArrive == TRUE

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
  doubts,     \* those that may have replaced the one this phone works with
  lost,       \* asked to be finished, and no answer came
  unsaved,    \* finished, and the keychain failed
  late,       \* asked, and the request may still reach the service
  unheard     \* the phone's note that one may still reach it
vars == <<person, step, latest, cancelled, rows, kept, out, leaving, refused,
          told, elsewhere, doubts, lost, unsaved, late, unheard>>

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
  /\ doubts \subseteq SignIns
  /\ lost \subseteq SignIns
  /\ unsaved \subseteq SignIns
  /\ late \subseteq SignIns
  /\ unheard \subseteq SignIns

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
  /\ doubts = {}
  /\ lost = {}
  /\ unsaved = {}
  /\ late = {}
  /\ unheard = {}

Begins(n) ==
  /\ step[n] = "new"
  /\ step[n - 1] # "new"
  /\ step' = [step EXCEPT ![n] = "browser"]
  /\ latest' = n
  /\ UNCHANGED <<person, cancelled, rows, kept, out, leaving, refused, told,
                 elsewhere, doubts, lost, unsaved, late, unheard>>

\* The service gives a phone one row for each person. The phone can't know yet
\* whose sign-in it finishes, so it first writes down that the one it works with
\* may be replaced.
Finishes(n) ==
  /\ step[n] = "browser"
  /\ OneFinishesAtATime => \A m \in SignIns : step[m] # "finishing"
  /\ LookBeforeFinishing => latest = n /\ n \notin cancelled
  /\ step' = [step EXCEPT ![n] = "finishing"]
  /\ rows' = {m \in rows : person[m] # person[n]} \cup {n}
  /\ doubts' = IF kept # Nobody /\ DoubtBeforeFinishing THEN doubts \cup {n} ELSE doubts
  /\ UNCHANGED <<person, latest, cancelled, kept, out, leaving, refused, told,
                 elsewhere, lost, unsaved, late, unheard>>

MayKeep(n) ==
  /\ LookBeforeKeeping => n \notin cancelled
  /\ KeepWhatWasFinished \/ latest = n

\* Finished for another person, it can't have replaced this one.
GivesUp(n) ==
  /\ leaving' = IF LeaveWhatIsNotKept THEN leaving \cup {n} ELSE leaving
  /\ doubts' = IF kept # Nobody /\ person[n] = person[kept] /\ DoubtWhatIsNotKept
               THEN doubts ELSE doubts \ {n}
  /\ UNCHANGED <<kept, told>>

Keeps(n) ==
  /\ step[n] = "finishing"
  /\ step' = [step EXCEPT ![n] = "over"]
  /\ IF MayKeep(n)
     THEN /\ kept' = n
          /\ told' = Nobody
          /\ doubts' = IF DoubtWhatMayArrive THEN unheard ELSE {}
          /\ leaving' = IF kept # Nobody /\ person[kept] # person[n] /\ LeaveTheOtherPerson
                        THEN leaving \cup {kept} ELSE leaving
     ELSE GivesUp(n)
  /\ UNCHANGED <<out, person, latest, cancelled, rows, refused, elsewhere, lost, unsaved, late, unheard>>

NoMishapYet == elsewhere = {} /\ lost = {} /\ unsaved = {}

CannotSave(n) ==
  /\ step[n] = "finishing"
  /\ NoMishapYet
  /\ step' = [step EXCEPT ![n] = "over"]
  /\ GivesUp(n)
  /\ unsaved' = {n}
  /\ UNCHANGED <<person, latest, cancelled, rows, out, refused, elsewhere, lost, late, unheard>>

\* No answer comes. The service got the request, may get it later, or never
\* does, and the phone can't tell.
LosesTheAnswer(n) ==
  /\ step[n] = "browser"
  /\ NoMishapYet
  /\ \A m \in SignIns : step[m] # "finishing"
  /\ latest = n /\ n \notin cancelled
  /\ step' = [step EXCEPT ![n] = "over"]
  /\ lost' = {n}
  /\ late' = {n}
  /\ unheard' = {n}
  /\ doubts' = IF kept # Nobody THEN doubts \cup {n} ELSE doubts
  /\ UNCHANGED <<person, latest, cancelled, rows, kept, out, leaving, refused, told,
                 elsewhere, unsaved>>

Arrives(n) ==
  /\ n \in late
  /\ late' = {}
  /\ rows' = {m \in rows : person[m] # person[n]} \cup {n}
  /\ UNCHANGED <<person, step, latest, cancelled, kept, out, leaving, refused, told,
                 elsewhere, doubts, lost, unsaved, unheard>>

\* After a minute the service takes it no more. The phone looks at the time
\* before it finishes the next one, since the late one can still arrive after it.
\* With no next one it makes no difference.
IsTooLate ==
  /\ unheard # {}
  /\ \E m \in SignIns : step[m] \in {"new", "browser"}
  /\ \A m \in SignIns : step[m] # "finishing"
  /\ late' = {}
  /\ unheard' = {}
  /\ UNCHANGED <<person, step, latest, cancelled, rows, kept, out, leaving, refused,
                 told, elsewhere, doubts, lost, unsaved>>

SignsOut ==
  /\ ~out
  /\ out' = TRUE
  /\ kept # Nobody \/ \E n \in SignIns : step[n] \in {"browser", "finishing"} /\ n \notin cancelled
  /\ cancelled' = cancelled \cup {n \in SignIns : step[n] \in {"browser", "finishing"}}
  /\ kept' = Nobody
  /\ told' = Nobody
  /\ doubts' = {}
  /\ leaving' = IF kept = Nobody THEN leaving ELSE leaving \cup {kept}
  /\ UNCHANGED <<person, step, latest, rows, refused, elsewhere, lost, unsaved, late, unheard>>

\* The service ends them. Asking again after a lost answer changes nothing more.
Leaves ==
  /\ leaving # {}
  /\ rows' = rows \ leaving
  /\ leaving' = {}
  /\ UNCHANGED <<person, step, latest, cancelled, kept, out, refused, told,
                 elsewhere, doubts, lost, unsaved, late, unheard>>

\* Removing one that is leaving anyway changes nothing.
RemovedElsewhere(n) ==
  /\ n \in rows \ leaving
  /\ NoMishapYet
  /\ rows' = rows \ {n}
  /\ elsewhere' = {n}
  /\ UNCHANGED <<person, step, latest, cancelled, kept, out, leaving, refused,
                 told, doubts, lost, unsaved, late, unheard>>

IsRefused ==
  /\ kept # Nobody
  /\ kept \notin rows
  /\ refused' = refused \cup {kept}
  /\ UNCHANGED <<person, step, latest, cancelled, rows, kept, out, leaving, told,
                 elsewhere, doubts, lost, unsaved, late, unheard>>

\* In doubt the phone is signed out without a reason.
HearsOf(n) ==
  /\ n \in refused
  /\ refused' = refused \ {n}
  /\ IF kept # Nobody /\ (HearOnlyForItsOwn => kept = n)
     THEN kept' = Nobody /\ told' = (IF doubts = {} THEN kept ELSE Nobody) /\ doubts' = {}
     ELSE UNCHANGED <<kept, told, doubts>>
  /\ UNCHANGED <<person, step, latest, cancelled, rows, out, leaving, elsewhere, lost, unsaved, late, unheard>>

\* Must be reachable: a probe expects each to break.
NeverToldOfAnEnd == told = Nobody
NeverLeavesTwo == ~(\E n, m \in leaving : n # m)
NeverKeepsAfterNewerBegan == ~(kept = 2 /\ step[3] = "browser")
NeverSignedOutInDoubt == ~(kept = Nobody /\ told = Nobody /\ ~out /\ lost # {})

\* What the service lists for this phone is known to the phone, which works
\* with it, ends it, or is about to do one of the two. Only a lost answer can
\* leave one that no phone knows.
NothingIsLeftBehind ==
  \A n \in rows : n = kept \/ n \in leaving \/ step[n] = "finishing" \/ n \in lost

\* After signing out, a sign-in that had begun before never signs the phone in.
SignedOutStaysSignedOut == kept \notin cancelled

\* An earlier sign-in never takes the place of a later one, and one that was
\* finished is never dropped.
TheLatestStays ==
  kept # Nobody =>
    \A n \in SignIns : n > kept /\ step[n] = "over" => n \in lost \cup unsaved

\* The phone says "ended somewhere else" only when it was.
ToldOnlyWhenTrue == told # Nobody => told \in elsewhere

\* The phone replaces what it works with only while a sign-in finishes or after
\* a mishap, and never without the note that it may have.
WhatIsKeptCounts ==
  \/ kept = Nobody
  \/ kept \in rows \cup elsewhere
  \/ /\ doubts # {}
     /\ lost # {} \/ unsaved # {} \/ \E n \in SignIns : step[n] = "finishing"

\* A step that already broke a rule isn't followed further, which keeps the
\* controls small.
Next ==
  /\ NothingIsLeftBehind /\ TheLatestStays /\ ToldOnlyWhenTrue /\ WhatIsKeptCounts
  /\ \/ \E n \in 2..3 : Begins(n)
     \/ \E n \in 2..3 : Finishes(n) \/ Keeps(n) \/ CannotSave(n) \/ LosesTheAnswer(n)
                        \/ Arrives(n)
     \/ \E n \in SignIns : RemovedElsewhere(n) \/ HearsOf(n)
     \/ SignsOut
     \/ Leaves
     \/ IsTooLate
     \/ IsRefused

Spec == Init /\ [][Next]_vars
====
