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
EXTENDS Naturals

CONSTANTS MaxSignIn, NoOne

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
  hands,    \* the one the running attempt was given, or NoOne
  attempt,  \* "none", "waiting" for the browser, "finishing" at the service
  wanted,   \* whether the person still wants that attempt
  told,     \* refusals on their way to the gateway
  wrong     \* whether the gateway dropped a sign-in it should have kept
vars == <<made, alive, saved, toEnd, hands, attempt, wanted, told, wrong>>

TypeOK ==
  /\ made \in 0..MaxSignIn
  /\ alive \subseteq SignIns
  /\ saved \in SignIns \cup {NoOne}
  /\ toEnd \subseteq SignIns
  /\ hands \in SignIns \cup {NoOne}
  /\ attempt \in {"none", "waiting", "finishing"}
  /\ wanted \in BOOLEAN
  /\ told \subseteq SignIns
  /\ wrong \in BOOLEAN

Init ==
  /\ made = 0
  /\ alive = {}
  /\ saved = NoOne
  /\ toEnd = {}
  /\ hands = NoOne
  /\ attempt = "none"
  /\ wanted = FALSE
  /\ told = {}
  /\ wrong = FALSE

Starts ==
  /\ attempt = "none"
  /\ made < MaxSignIn
  /\ attempt' = "waiting"
  /\ wanted' = TRUE
  /\ UNCHANGED <<made, alive, saved, toEnd, hands, told, wrong>>

\* Before the code is spent, cancelling ends the attempt. After that the attempt
\* goes on, unwanted, until it knows which sign-in it was given.
Cancels ==
  /\ attempt # "none"
  /\ wanted
  /\ wanted' = FALSE
  /\ attempt' = IF attempt = "waiting" THEN "none" ELSE attempt
  /\ UNCHANGED <<made, alive, saved, toEnd, hands, told, wrong>>

SpendsTheCode ==
  /\ attempt = "waiting"
  /\ attempt' = "finishing"
  /\ UNCHANGED <<made, alive, saved, toEnd, hands, wanted, told, wrong>>

\* Signing in again as the same person ends the sign-in that was there.
ServiceMakes(again) ==
  /\ attempt = "finishing"
  /\ hands = NoOne
  /\ made < MaxSignIn
  /\ made' = made + 1
  /\ alive' = (IF again THEN {} ELSE alive) \cup {made + 1}
  /\ hands' = made + 1
  /\ UNCHANGED <<saved, toEnd, attempt, wanted, told, wrong>>

ServiceRefuses ==
  /\ attempt = "finishing"
  /\ hands = NoOne
  /\ attempt' = "none"
  /\ wanted' = FALSE
  /\ UNCHANGED <<made, alive, saved, toEnd, hands, told, wrong>>

\* One write takes the new sign-in into use and puts the old one on the list.
Saves ==
  /\ hands # NoOne
  /\ wanted \/ ~AskBeforeSaving
  /\ wrong' = (wrong \/ ~wanted)
  /\ toEnd' = IF saved # NoOne /\ KeepTheOldOneToEnd THEN toEnd \cup {saved} ELSE toEnd
  /\ saved' = hands
  /\ hands' = NoOne
  /\ attempt' = "none"
  /\ wanted' = FALSE
  /\ UNCHANGED <<made, alive, told>>

\* Nobody wants it any more, or it could not be saved.
GivesBack ==
  /\ hands # NoOne
  /\ toEnd' = IF KeepTheUnwantedOne THEN toEnd \cup {hands} ELSE toEnd
  /\ hands' = NoOne
  /\ attempt' = "none"
  /\ wanted' = FALSE
  /\ UNCHANGED <<made, alive, saved, told, wrong>>

SignsOut ==
  /\ saved # NoOne
  /\ toEnd' = toEnd \cup {saved}
  /\ saved' = NoOne
  /\ wanted' = FALSE
  /\ attempt' = IF attempt = "waiting" THEN "none" ELSE attempt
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
  /\ told' = told \cup {n}
  /\ UNCHANGED <<made, alive, saved, toEnd, hands, attempt, wanted, wrong>>

Hears(n) ==
  /\ n \in told
  /\ told' = told \ {n}
  /\ LET drops == saved # NoOne /\ (saved = n \/ ~CompareTheToken) IN
     /\ saved' = IF drops THEN NoOne ELSE saved
     /\ wrong' = (wrong \/ (drops /\ saved \in alive))
  /\ UNCHANGED <<made, alive, toEnd, hands, attempt, wanted>>

Next ==
  \/ Starts \/ Cancels \/ SpendsTheCode \/ ServiceRefuses \/ Saves \/ GivesBack
  \/ SignsOut
  \/ \E again \in BOOLEAN : ServiceMakes(again)
  \/ \E n \in SignIns :
       ServiceEnds(n) \/ Forgets(n) \/ SomebodyRemoves(n) \/ Refuses(n) \/ Hears(n)

Spec == Init /\ [][Next]_vars

\* No sign-in lives on at the service without the gateway knowing.
NoneIsForgotten ==
  \A n \in alive : n = saved \/ n \in toEnd \/ n = hands
\* What is being ended is never in use as well.
EndedIsNotUsed == saved \notin toEnd /\ hands \notin toEnd
\* No sign-in is dropped on news about another one, and none that the person
\* cancelled is taken into use.
NothingWrong == ~wrong
====
