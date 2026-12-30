---------------------------- MODULE ChatSecrets ----------------------------
EXTENDS Naturals

Windows == {"left", "right"}
None == 0

VARIABLES
  card,
  answers,
  kept,
  given,
  typed,
  step,
  believed,
  confirmed,
  early,
  misled

vars == <<card, answers, kept, given, typed, step, believed, confirmed, early, misled>>
cardVars == <<card, answers, early>>
keyVars == <<kept, given>>

Init ==
  /\ card = "open"
  /\ answers = 0
  /\ kept \in {None, 1}
  /\ given \in (IF kept = None THEN {FALSE} ELSE BOOLEAN)
  /\ typed \in {[w \in Windows |-> IF w = "left" THEN 1 ELSE v] : v \in {1, 2}}
  /\ step = [w \in Windows |-> "looking"]
  /\ believed \in [Windows -> BOOLEAN]
  /\ confirmed = [w \in Windows |-> FALSE]
  /\ early = FALSE
  /\ misled = FALSE

IsAsked == card = "open"

Look(w, next) ==
  /\ step[w] = "looking"
  /\ IsAsked
  /\ step' = [step EXCEPT ![w] = next]

Leave(w) ==
  /\ step' = [step EXCEPT ![w] = "looking"]
  /\ confirmed' = [confirmed EXCEPT ![w] = FALSE]

ReadList(w) == believed' = [believed EXCEPT ![w] = given]

Paste(w) ==
  /\ ~believed[w]
  /\ Look(w, "keeping")
  /\ UNCHANGED <<cardVars, keyVars, typed, believed, confirmed, misled>>

SayGiven(w) ==
  /\ believed[w]
  /\ Look(w, "checking")
  /\ UNCHANGED <<cardVars, keyVars, typed, believed, confirmed, misled>>

NotNow(w) ==
  /\ w = "right"
  /\ Look(w, "declining")
  /\ UNCHANGED <<cardVars, keyVars, typed, believed, confirmed, misled>>

Checked(w) ==
  /\ step[w] = "checking"
  /\ ReadList(w)
  /\ IF given
       THEN /\ step' = [step EXCEPT ![w] = "answering"]
            /\ confirmed' = [confirmed EXCEPT ![w] = TRUE]
       ELSE Leave(w)
  /\ misled' = (misled \/ (~given /\ believed'[w]))
  /\ UNCHANGED <<cardVars, keyVars, typed>>

Kept(w) ==
  /\ step[w] = "keeping"
  /\ kept \in {None, typed[w]}
  /\ kept' = typed[w]
  /\ given' = TRUE
  /\ believed' = [believed EXCEPT ![w] = TRUE]
  /\ \/ /\ step' = [step EXCEPT ![w] = "answering"]
        /\ confirmed' = [confirmed EXCEPT ![w] = TRUE]
     \/ Leave(w)
  /\ UNCHANGED <<cardVars, typed, misled>>

RefuseKeep(w) ==
  /\ step[w] = "keeping"
  /\ kept \notin {None, typed[w]}
  /\ ReadList(w)
  /\ Leave(w)
  /\ misled' = (misled \/ believed'[w] # given)
  /\ UNCHANGED <<cardVars, keyVars, typed>>

Answer(w) ==
  /\ step[w] \in {"answering", "declining"}
  /\ IsAsked
  /\ card' = "answered"
  /\ answers' = IF answers < 2 THEN answers + 1 ELSE answers
  /\ early' = (early \/ (step[w] = "answering" /\ ~confirmed[w]))
  /\ Leave(w)
  /\ UNCHANGED <<keyVars, typed, believed, misled>>

RefuseAnswer(w) ==
  /\ step[w] \in {"answering", "declining"}
  /\ ~IsAsked
  /\ Leave(w)
  /\ UNCHANGED <<cardVars, keyVars, typed, believed, misled>>

WindowCloses(w) ==
  /\ step[w] # "looking"
  /\ Leave(w)
  /\ UNCHANGED <<cardVars, keyVars, typed, believed, misled>>

AgentEnds ==
  /\ card = "open"
  /\ card' = "ended"
  /\ UNCHANGED <<answers, early, keyVars, typed, step, believed, confirmed, misled>>

TakenBack ==
  /\ given
  /\ given' = FALSE
  /\ UNCHANGED <<cardVars, kept, typed, step, believed, confirmed, misled>>

GatewayForgets ==
  /\ kept # None
  /\ kept' = None
  /\ given' = FALSE
  /\ UNCHANGED <<cardVars, typed, step, believed, confirmed, misled>>

Settle(w) == Checked(w) \/ Kept(w) \/ RefuseKeep(w) \/ Answer(w) \/ RefuseAnswer(w)

Next ==
  \/ AgentEnds
  \/ TakenBack
  \/ GatewayForgets
  \/ \E w \in Windows :
       Paste(w) \/ SayGiven(w) \/ NotNow(w) \/ Settle(w) \/ WindowCloses(w)

Spec == Init /\ [][Next]_vars

ToldOnlyAfterKept == ~early
AnsweredOnce == answers <= 1
RefusedIsShownRight == ~misled
AskCanBeAnswered ==
  IsAsked =>
    \A w \in Windows :
      step[w] = "looking" => ENABLED Paste(w) \/ ENABLED SayGiven(w)
GivingEnds == \A w \in Windows : step[w] # "looking" => ENABLED Settle(w)
=============================================================================
