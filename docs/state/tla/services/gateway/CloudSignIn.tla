---- MODULE CloudSignIn ----
\* How a gateway comes by a sign-in to Nessa Cloud, and how it gets rid of one.
\* A sign-in is made by the service, in one call that takes a while. In the
\* meantime a person can cancel, start again, or sign out. The gateway writes a
\* sign-in down in its first step after the answer, and decides afterwards
\* whether it is used.
\* When the same person signs in again on this device, the service ends the
\* sign-in that was there as it makes the new one. There is nothing to go back
\* to, so the new one takes its place in that same first step.
\* A person can also remove this computer from another one. The gateway then
\* hears "sign in required" for that token, perhaps when it already uses another.
\* What the gateway knows can be ahead of what is saved: the vault can be locked, or
\* a save can fail. The gateway then works with what it knows, and saves it later.
\* Only when it stops first is that lost.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS MaxSignIn, Attempts, People, NoOne

OneCodeAtATime == TRUE
AskBeforeUsing == TRUE
KeepTheOldOneToEnd == TRUE
WriteDownFirst == TRUE
TakeTheSamePlace == TRUE
CompareTheToken == TRUE
HearAfterTheAnswer == TRUE
ForgetOnlyWhatEnded == TRUE
SpareWhatIsDecidedOn == TRUE

SignIns == 1..MaxSignIn

VARIABLES
  made,     \* how many sign-ins the service made
  whose,    \* per sign-in: the person, or NoOne
  alive,    \* those the service still knows
  removed,  \* whether somebody removed the one the gateway uses
  saved,    \* the one the gateway uses, or NoOne
  toEnd,    \* those on the list to be ended
  disk,     \* both, as the vault has them
  lost,     \* those known only to a gateway that stopped
  hands,    \* per attempt: the one it was given, or NoOne
  attempt,  \* "none", "waiting", "finishing" at the service, "deciding" once written down
  wanted,   \* the attempt the person still wants, or NoOne
  told,     \* the sign-in a refusal on its way to the gateway is about, or NoOne
  wrong     \* whether the gateway did something it should not have
vars == <<made, whose, alive, removed, saved, toEnd, disk, lost, hands, attempt, wanted, told, wrong>>

TypeOK ==
  /\ made \in 0..MaxSignIn
  /\ whose \in [SignIns -> People \cup {NoOne}]
  /\ alive \subseteq SignIns
  /\ removed \in BOOLEAN
  /\ saved \in SignIns \cup {NoOne}
  /\ toEnd \subseteq SignIns
  /\ disk \in [saved : SignIns \cup {NoOne}, toEnd : SUBSET SignIns]
  /\ lost \subseteq SignIns
  /\ hands \in [Attempts -> SignIns \cup {NoOne}]
  /\ attempt \in [Attempts -> {"none", "waiting", "finishing", "deciding"}]
  /\ wanted \in Attempts \cup {NoOne}
  /\ told \in SignIns \cup {NoOne}
  /\ wrong \in BOOLEAN

\* A step that was decided on counts only once it is saved.
IsSaved == disk' = [saved |-> saved', toEnd |-> toEnd'] /\ UNCHANGED lost
\* News counts at once. Saving it can fail.
IsKnown ==
  /\ UNCHANGED lost
  /\ \/ disk' = [saved |-> saved', toEnd |-> toEnd']
     \/ UNCHANGED disk

Init ==
  /\ made = 0
  /\ whose = [n \in SignIns |-> NoOne]
  /\ alive = {}
  /\ removed = FALSE
  /\ saved = NoOne
  /\ toEnd = {}
  /\ disk = [saved |-> NoOne, toEnd |-> {}]
  /\ lost = {}
  /\ hands = [a \in Attempts |-> NoOne]
  /\ attempt = [a \in Attempts |-> "none"]
  /\ wanted = NoOne
  /\ told = NoOne
  /\ wrong = FALSE

\* A person can start again while an earlier attempt, cancelled too late, is
\* still at the service. An attempt starts only while the model has a sign-in left
\* for it.
Starts(a) ==
  /\ attempt[a] = "none"
  /\ wanted = NoOne
  /\ made + Cardinality({b \in Attempts : attempt[b] = "finishing" /\ hands[b] = NoOne}) < MaxSignIn
  /\ attempt' = [attempt EXCEPT ![a] = "waiting"]
  /\ wanted' = a
  /\ UNCHANGED <<made, whose, alive, removed, saved, toEnd, disk, lost, hands, told, wrong>>

\* Before the code is spent, cancelling ends the attempt. After that the attempt
\* goes on, unwanted, until it knows which sign-in it was given.
Unwanted == [a \in Attempts |->
  IF a = wanted /\ attempt[a] = "waiting" THEN "none" ELSE attempt[a]]

Cancels ==
  /\ wanted # NoOne
  /\ wanted' = NoOne
  /\ attempt' = Unwanted
  /\ UNCHANGED <<made, whose, alive, removed, saved, toEnd, disk, lost, hands, told, wrong>>

\* One code is spent at a time, up to the first write after its answer. With two,
\* the answers could come in the other order, and a sign-in the service already
\* ended would take the place of the living one.
SpendsTheCode(a) ==
  /\ attempt[a] = "waiting"
  /\ ~OneCodeAtATime \/ \A b \in Attempts : attempt[b] # "finishing"
  /\ attempt' = [attempt EXCEPT ![a] = "finishing"]
  /\ UNCHANGED <<made, whose, alive, removed, saved, toEnd, disk, lost, hands, wanted, told, wrong>>

ServiceMakes(a, p) ==
  /\ attempt[a] = "finishing"
  /\ hands[a] = NoOne
  /\ made < MaxSignIn
  /\ made' = made + 1
  /\ whose' = [whose EXCEPT ![made + 1] = p]
  /\ alive' = {n \in alive : whose[n] # p} \cup {made + 1}
  /\ hands' = [hands EXCEPT ![a] = made + 1]
  /\ UNCHANGED <<removed, saved, toEnd, disk, lost, attempt, wanted, told, wrong>>

\* An attempt is over: nobody waits for it, whoever else is wanted stays so.
IsOver(a) ==
  /\ attempt' = [attempt EXCEPT ![a] = "none"]
  /\ hands' = [hands EXCEPT ![a] = NoOne]
  /\ wanted' = IF wanted = a THEN NoOne ELSE wanted

ServiceRefuses(a) ==
  /\ attempt[a] = "finishing"
  /\ hands[a] = NoOne
  /\ IsOver(a)
  /\ UNCHANGED <<made, whose, alive, removed, saved, toEnd, disk, lost, told, wrong>>

\* The first write after the answer, whether or not the attempt is still wanted.
\* The same person's earlier sign-in is over: the new one takes its place.
WritesDown(a) ==
  /\ hands[a] # NoOne
  /\ attempt[a] = "finishing"
  /\ attempt' = [attempt EXCEPT ![a] = "deciding"]
  /\ LET isSame == TakeTheSamePlace /\ saved # NoOne /\ whose[saved] = whose[hands[a]] IN
     /\ saved' = IF isSame THEN hands[a] ELSE saved
     /\ removed' = IF isSame THEN hands[a] \notin alive ELSE removed
     /\ toEnd' = IF isSame THEN toEnd
                 ELSE IF WriteDownFirst THEN toEnd \cup {hands[a]} ELSE toEnd
  /\ IsKnown
  /\ UNCHANGED <<made, whose, alive, hands, wanted, told, wrong>>

\* The decision, after the private record was written: one write takes the new
\* sign-in into use and puts the old one on the list.
Takes(a) ==
  /\ attempt[a] = "deciding"
  /\ hands[a] \in toEnd
  /\ wanted = a \/ ~AskBeforeUsing
  /\ wrong' = (wrong \/ wanted # a)
  /\ toEnd' = (toEnd \ {hands[a]}) \cup
       (IF saved # NoOne /\ KeepTheOldOneToEnd THEN {saved} ELSE {})
  /\ saved' = hands[a]
  /\ removed' = (hands[a] \notin alive)
  /\ IsOver(a)
  /\ IsSaved
  /\ UNCHANGED <<made, whose, alive, told>>

\* Nobody wants it, the record could not be written, or it already took the place
\* of the same person's earlier one.
Leaves(a) ==
  /\ attempt[a] = "deciding"
  /\ IsOver(a)
  /\ UNCHANGED <<made, whose, alive, removed, saved, toEnd, disk, lost, told, wrong>>

SignsOut ==
  /\ saved # NoOne
  /\ toEnd' = toEnd \cup {saved}
  /\ saved' = NoOne
  /\ removed' = FALSE
  /\ wanted' = NoOne
  /\ attempt' = Unwanted
  /\ IsSaved
  /\ UNCHANGED <<made, whose, alive, hands, told, wrong>>

\* The service ends one from the list. Its answer can be lost. One that an attempt
\* still decides on is left alone.
ServiceEnds(n) ==
  /\ n \in toEnd
  /\ ~SpareWhatIsDecidedOn \/ \A a \in Attempts : hands[a] # n
  /\ wrong' = (wrong \/ \E a \in Attempts : hands[a] = n)
  /\ alive' = alive \ {n}
  /\ UNCHANGED <<made, whose, removed, saved, toEnd, disk, lost, hands, attempt, wanted, told>>

Forgets(n) ==
  /\ n \in toEnd
  /\ \A a \in Attempts : hands[a] # n
  /\ n \notin alive \/ ~ForgetOnlyWhatEnded
  /\ toEnd' = toEnd \ {n}
  /\ UNCHANGED <<made, whose, alive, removed, saved, hands, attempt, wanted, told, wrong>>
  /\ IsSaved

SomebodyRemoves(n) ==
  /\ n \in alive
  /\ alive' = alive \ {n}
  /\ removed' = (removed \/ n = saved)
  /\ UNCHANGED <<made, whose, saved, toEnd, disk, lost, hands, attempt, wanted, told, wrong>>

\* A call with the token of a sign-in that ended is refused.
Refuses(n) ==
  /\ n = saved
  /\ n \notin alive
  /\ told = NoOne
  /\ told' = n
  /\ UNCHANGED <<made, whose, alive, removed, saved, toEnd, disk, lost, hands, attempt, wanted, wrong>>

\* While a code is being spent, the refusal may only mean that a new sign-in of
\* the same person is on its way. The gateway hears it after that answer.
Hears(n) ==
  /\ n = told
  /\ \A a \in Attempts : attempt[a] # "finishing" \/ ~HearAfterTheAnswer
  /\ told' = NoOne
  /\ LET drops == saved # NoOne /\ (saved = n \/ ~CompareTheToken) IN
     /\ saved' = IF drops THEN NoOne ELSE saved
     /\ removed' = IF drops THEN FALSE ELSE removed
     /\ wrong' = (wrong \/ (drops /\ ~removed))
  /\ UNCHANGED <<made, whose, alive, toEnd, hands, attempt, wanted>>
  /\ IsKnown

SavesTheNews ==
  /\ disk # [saved |-> saved, toEnd |-> toEnd]
  /\ UNCHANGED <<made, whose, alive, removed, saved, toEnd, hands, attempt, wanted, told, wrong>>
  /\ IsSaved

\* The gateway stops and starts again with what was saved.
Stops ==
  /\ saved' = disk.saved
  /\ toEnd' = disk.toEnd
  /\ removed' = (disk.saved # NoOne /\ disk.saved \notin alive)
  /\ lost' = {n \in alive : n # disk.saved /\ n \notin disk.toEnd}
  /\ hands' = [a \in Attempts |-> NoOne]
  /\ attempt' = [a \in Attempts |-> "none"]
  /\ wanted' = NoOne
  /\ told' = NoOne
  /\ UNCHANGED <<made, whose, alive, disk, wrong>>

Next ==
  \/ Cancels \/ SignsOut \/ SavesTheNews \/ Stops
  \/ \E a \in Attempts :
       \/ Starts(a) \/ SpendsTheCode(a) \/ ServiceRefuses(a)
       \/ WritesDown(a) \/ Takes(a) \/ Leaves(a)
       \/ \E p \in People : ServiceMakes(a, p)
  \/ \E n \in SignIns :
       ServiceEnds(n) \/ Forgets(n) \/ SomebodyRemoves(n) \/ Refuses(n) \/ Hears(n)

\* Which attempt came first, and what the people are called, makes no difference.
Symmetry == Permutations(Attempts) \cup Permutations(People)

\* A wrong step is the end of the story: there is nothing to learn after it.
Spec == Init /\ [][~wrong /\ Next]_vars

\* No sign-in lives on at the service without being written down, except between
\* the service's answer and the first write, or when the gateway stopped before it
\* could save it.
NoneIsForgotten ==
  \A n \in alive : n = saved \/ n \in toEnd \/ n \in lost
    \/ \E a \in Attempts : hands[a] = n /\ attempt[a] = "finishing"
\* What is being ended is never in use as well.
EndedIsNotUsed == saved \notin toEnd
\* The sign-in in use is alive, unless somebody removed it or its successor is on
\* its way.
UsedIsAlive ==
  saved = NoOne \/ saved \in alive \/ removed
    \/ \E a \in Attempts : attempt[a] = "finishing" /\ hands[a] # NoOne
         /\ whose[hands[a]] = whose[saved]
\* No sign-in is dropped on news about another one or because the person signed
\* in again, none that the person cancelled is taken into use, and none is ended
\* while its attempt decides.
NothingWrong == ~wrong
====
