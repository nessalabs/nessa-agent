---- MODULE CloudSignIn ----
\* How a gateway comes by a sign-in to Nessa Cloud, and how it gets rid of one.
\* A sign-in is made by the service, in one call that takes a while. In the
\* meantime a person can cancel, start again, or sign out. Every sign-in that
\* lives at the service is therefore either the one the gateway uses, kept on a
\* list of sign-ins that still have to be ended, or in the hands of the attempt
\* that asked for it.
\* The service can end a sign-in too: a person removes this computer from
\* another one, or signs in on it again. The gateway then hears "sign in
\* required" for that token, perhaps when it already uses another one.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS MaxSignIn, Attempts, NoOne

AskBeforeSaving == TRUE
KeepTheOldOneToEnd == TRUE
KeepTheUnwantedOne == TRUE
CompareTheToken == TRUE
ForgetOnlyWhatEnded == TRUE

SignIns == 1..MaxSignIn

VARIABLES
  made,     \* how many sign-ins the service made
  alive,    \* those the service still knows
  saved,    \* the one the gateway uses, or NoOne
  toEnd,    \* those on the list to be ended
  hands,    \* per attempt: the one it was given, or NoOne
  attempt,  \* per attempt: "none", "waiting" for the browser, "finishing" at the service
  wanted,   \* the attempt the person still wants, or NoOne
  told,     \* the sign-in a refusal on its way to the gateway is about, or NoOne
  wrong     \* whether the gateway dropped a sign-in it should have kept
vars == <<made, alive, saved, toEnd, hands, attempt, wanted, told, wrong>>

TypeOK ==
  /\ made \in 0..MaxSignIn
  /\ alive \subseteq SignIns
  /\ saved \in SignIns \cup {NoOne}
  /\ toEnd \subseteq SignIns
  /\ hands \in [Attempts -> SignIns \cup {NoOne}]
  /\ attempt \in [Attempts -> {"none", "waiting", "finishing"}]
  /\ wanted \in Attempts \cup {NoOne}
  /\ told \in SignIns \cup {NoOne}
  /\ wrong \in BOOLEAN

Init ==
  /\ made = 0
  /\ alive = {}
  /\ saved = NoOne
  /\ toEnd = {}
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
  /\ UNCHANGED <<made, alive, saved, toEnd, hands, told, wrong>>

\* Before the code is spent, cancelling ends the attempt. After that the attempt
\* goes on, unwanted, until it knows which sign-in it was given.
Unwanted == [a \in Attempts |->
  IF a = wanted /\ attempt[a] = "waiting" THEN "none" ELSE attempt[a]]

Cancels ==
  /\ wanted # NoOne
  /\ wanted' = NoOne
  /\ attempt' = Unwanted
  /\ UNCHANGED <<made, alive, saved, toEnd, hands, told, wrong>>

SpendsTheCode(a) ==
  /\ attempt[a] = "waiting"
  /\ attempt' = [attempt EXCEPT ![a] = "finishing"]
  /\ UNCHANGED <<made, alive, saved, toEnd, hands, wanted, told, wrong>>

\* Signing in again as the same person ends the sign-in that was there.
ServiceMakes(a, again) ==
  /\ attempt[a] = "finishing"
  /\ hands[a] = NoOne
  /\ made < MaxSignIn
  /\ made' = made + 1
  /\ alive' = (IF again THEN {} ELSE alive) \cup {made + 1}
  /\ hands' = [hands EXCEPT ![a] = made + 1]
  /\ UNCHANGED <<saved, toEnd, attempt, wanted, told, wrong>>

\* An attempt is over: nobody waits for it, whoever else is wanted stays so.
IsOver(a) ==
  /\ attempt' = [attempt EXCEPT ![a] = "none"]
  /\ hands' = [hands EXCEPT ![a] = NoOne]
  /\ wanted' = IF wanted = a THEN NoOne ELSE wanted

ServiceRefuses(a) ==
  /\ attempt[a] = "finishing"
  /\ hands[a] = NoOne
  /\ IsOver(a)
  /\ UNCHANGED <<made, alive, saved, toEnd, told, wrong>>

\* One write takes the new sign-in into use and puts the old one on the list.
Saves(a) ==
  /\ hands[a] # NoOne
  /\ wanted = a \/ ~AskBeforeSaving
  /\ wrong' = (wrong \/ wanted # a)
  /\ toEnd' = IF saved # NoOne /\ KeepTheOldOneToEnd THEN toEnd \cup {saved} ELSE toEnd
  /\ saved' = hands[a]
  /\ IsOver(a)
  /\ UNCHANGED <<made, alive, told>>

\* Nobody wants it any more, or it could not be saved.
GivesBack(a) ==
  /\ hands[a] # NoOne
  /\ toEnd' = IF KeepTheUnwantedOne THEN toEnd \cup {hands[a]} ELSE toEnd
  /\ IsOver(a)
  /\ UNCHANGED <<made, alive, saved, told, wrong>>

SignsOut ==
  /\ saved # NoOne
  /\ toEnd' = toEnd \cup {saved}
  /\ saved' = NoOne
  /\ wanted' = NoOne
  /\ attempt' = Unwanted
  /\ UNCHANGED <<made, alive, hands, told, wrong>>

\* The service ends one from the list. Its answer can be lost.
ServiceEnds(n) ==
  /\ n \in toEnd
  /\ alive' = alive \ {n}
  /\ UNCHANGED <<made, saved, toEnd, hands, attempt, wanted, told, wrong>>

Forgets(n) ==
  /\ n \in toEnd
  /\ n \notin alive \/ ~ForgetOnlyWhatEnded
  /\ toEnd' = toEnd \ {n}
  /\ UNCHANGED <<made, alive, saved, hands, attempt, wanted, told, wrong>>

SomebodyRemoves(n) ==
  /\ n \in alive
  /\ alive' = alive \ {n}
  /\ UNCHANGED <<made, saved, toEnd, hands, attempt, wanted, told, wrong>>

\* A call with the token of a sign-in that ended is refused.
Refuses(n) ==
  /\ n = saved
  /\ n \notin alive
  /\ told = NoOne
  /\ told' = n
  /\ UNCHANGED <<made, alive, saved, toEnd, hands, attempt, wanted, wrong>>

Hears(n) ==
  /\ n = told
  /\ told' = NoOne
  /\ LET drops == saved # NoOne /\ (saved = n \/ ~CompareTheToken) IN
     /\ saved' = IF drops THEN NoOne ELSE saved
     /\ wrong' = (wrong \/ (drops /\ saved \in alive))
  /\ UNCHANGED <<made, alive, toEnd, hands, attempt, wanted>>

Next ==
  \/ Cancels \/ SignsOut
  \/ \E a \in Attempts :
       \/ Starts(a) \/ SpendsTheCode(a) \/ ServiceRefuses(a) \/ Saves(a) \/ GivesBack(a)
       \/ \E again \in BOOLEAN : ServiceMakes(a, again)
  \/ \E n \in SignIns :
       ServiceEnds(n) \/ Forgets(n) \/ SomebodyRemoves(n) \/ Refuses(n) \/ Hears(n)

\* Which attempt came first makes no difference.
Symmetry == Permutations(Attempts)

\* A wrong step is the end of the story: there is nothing to learn after it.
Spec == Init /\ [][~wrong /\ Next]_vars

\* No sign-in lives on at the service without the gateway knowing.
NoneIsForgotten ==
  \A n \in alive : n = saved \/ n \in toEnd \/ \E a \in Attempts : hands[a] = n
\* What is being ended is never in use as well.
EndedIsNotUsed == saved \notin toEnd /\ \A a \in Attempts : hands[a] \notin toEnd
\* No sign-in is dropped on news about another one, and none that the person
\* cancelled is taken into use.
NothingWrong == ~wrong
====
