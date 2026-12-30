---------------------------- MODULE ChatSecrets ----------------------------
EXTENDS Naturals

Windows == {"left", "right"}
None == 0
Asks == 1..2

VARIABLES
  card,
  ask,
  answered,
  answers,
  kept,
  given,
  typed,
  step,
  seen,
  confirmed,
  early

vars == <<card, ask, answered, answers, kept, given, typed, step, seen, confirmed, early>>
cardVars == <<card, ask, answered, answers, early>>
keyVars == <<kept, given>>

Init ==
  /\ card = "open"
  /\ ask = 1
  /\ answered = FALSE
  /\ answers = [a \in Asks |-> 0]
  /\ kept = None
  /\ given = FALSE
  /\ typed \in {[w \in Windows |-> IF w = "left" THEN 1 ELSE v] : v \in {1, 2}}
  /\ step = [w \in Windows |-> "looking"]
  /\ seen = [w \in Windows |-> 0]
  /\ confirmed = [w \in Windows |-> FALSE]
  /\ early = FALSE

IsAsked == card = "open" /\ ~answered

Look(w, next) ==
  /\ step[w] = "looking"
  /\ IsAsked
  /\ step' = [step EXCEPT ![w] = next]
  /\ seen' = [seen EXCEPT ![w] = ask]

Leave(w) ==
  /\ step' = [step EXCEPT ![w] = "looking"]
  /\ seen' = [seen EXCEPT ![w] = 0]
  /\ confirmed' = [confirmed EXCEPT ![w] = FALSE]

Paste(w) ==
  /\ ~given
  /\ Look(w, "keeping")
  /\ UNCHANGED <<cardVars, keyVars, typed, confirmed>>

SayGiven(w) ==
  /\ given
  /\ Look(w, "answering")
  /\ confirmed' = [confirmed EXCEPT ![w] = TRUE]
  /\ UNCHANGED <<cardVars, keyVars, typed>>

NotNow(w) ==
  /\ w = "right"
  /\ Look(w, "declining")
  /\ UNCHANGED <<cardVars, keyVars, typed, confirmed>>

Kept(w) ==
  /\ step[w] = "keeping"
  /\ kept \in {None, typed[w]}
  /\ kept' = typed[w]
  /\ given' = TRUE
  /\ \/ /\ step' = [step EXCEPT ![w] = "answering"]
        /\ confirmed' = [confirmed EXCEPT ![w] = TRUE]
        /\ UNCHANGED seen
     \/ Leave(w)
  /\ UNCHANGED <<cardVars, typed>>

RefuseKeep(w) ==
  /\ step[w] = "keeping"
  /\ kept \notin {None, typed[w]}
  /\ Leave(w)
  /\ UNCHANGED <<cardVars, keyVars, typed>>

Answer(w) ==
  /\ step[w] \in {"answering", "declining"}
  /\ IsAsked
  /\ seen[w] = ask
  /\ answered' = TRUE
  /\ answers' = [answers EXCEPT ![ask] = IF @ < 2 THEN @ + 1 ELSE @]
  /\ early' = (early \/ (step[w] = "answering" /\ ~confirmed[w]))
  /\ Leave(w)
  /\ UNCHANGED <<card, ask, keyVars, typed>>

RefuseAnswer(w) ==
  /\ step[w] \in {"answering", "declining"}
  /\ ~IsAsked \/ seen[w] # ask
  /\ Leave(w)
  /\ UNCHANGED <<cardVars, keyVars, typed>>

WindowCloses(w) ==
  /\ step[w] # "looking"
  /\ Leave(w)
  /\ UNCHANGED <<cardVars, keyVars, typed>>

AgentAsksAgain ==
  /\ card = "open"
  /\ ask = 1
  /\ ask' = 2
  /\ answered' = FALSE
  /\ UNCHANGED <<card, answers, early, keyVars, typed, step, seen, confirmed>>

AgentEnds ==
  /\ card = "open"
  /\ card' = "ended"
  /\ UNCHANGED <<ask, answered, answers, early, keyVars, typed, step, seen, confirmed>>

TakenBack ==
  /\ given
  /\ given' = FALSE
  /\ UNCHANGED <<cardVars, kept, typed, step, seen, confirmed>>

GatewayForgets ==
  /\ kept # None
  /\ kept' = None
  /\ given' = FALSE
  /\ UNCHANGED <<cardVars, typed, step, seen, confirmed>>

Settle(w) == Kept(w) \/ RefuseKeep(w) \/ Answer(w) \/ RefuseAnswer(w)

Next ==
  \/ AgentAsksAgain
  \/ AgentEnds
  \/ TakenBack
  \/ GatewayForgets
  \/ \E w \in Windows :
       Paste(w) \/ SayGiven(w) \/ NotNow(w) \/ Settle(w) \/ WindowCloses(w)

Spec == Init /\ [][Next]_vars

ToldOnlyAfterKept == ~early
AnsweredOnce == \A a \in Asks : answers[a] <= 1
SettledAsksNoMore == answers[ask] > 0 => answered
AskCanBeAnswered ==
  IsAsked =>
    \A w \in Windows :
      step[w] = "looking" => ENABLED Paste(w) \/ ENABLED SayGiven(w)
GivingEnds == \A w \in Windows : step[w] # "looking" => ENABLED Settle(w)
=============================================================================
