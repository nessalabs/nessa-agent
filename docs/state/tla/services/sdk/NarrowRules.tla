---------------- MODULE NarrowRules ----------------
EXTENDS Naturals
VARIABLES open, rules, waiting, chosen, last

vars == <<open, rules, waiting, chosen, last>>

OwnReachOnly == TRUE
BroadDropped == TRUE
PushRefused == TRUE
NeverFirst == TRUE
NeverMeetsAnyPlace == TRUE
AlwaysNeedsEveryPlace == TRUE
Witness == TRUE

Calls == {"One", "Two", "Push", "Across"}
Every == "Every"
Outer == "Outer"
Places(call) == IF call = "Across" THEN {"One", "Two"} ELSE {call}
Reaches == {"One", "Push", Outer, Every}
Named == Calls \ {"Across"}
NamedBy(call) == IF call = "Two" THEN Outer ELSE call
Effects == {"Allow", "Deny"}
NoCall == "None"
Nothing == [how |-> "None", call |-> NoCall]

Rule(reach, effect) == [reach |-> reach, effect |-> effect]
In(reach) ==
  CASE reach = Every -> {"One", "Two", "Push"}
    [] reach = Outer -> {"One", "Two"}
    [] OTHER -> {reach}
Meets(reach, call) == Places(call) \cap In(reach) # {}
Holds(reach, call) == Places(call) \subseteq In(reach)
Covers(rule, call) ==
  IF rule.effect = "Allow"
  THEN IF AlwaysNeedsEveryPlace THEN Holds(rule.reach, call) ELSE Meets(rule.reach, call)
  ELSE IF NeverMeetsAnyPlace THEN Meets(rule.reach, call) ELSE Holds(rule.reach, call)
Has(effect, call) == \E rule \in rules : rule.effect = effect /\ Covers(rule, call)

Init ==
  /\ open = FALSE
  /\ rules \in {{}, {Rule(Every, "Allow")}, {Rule(Every, "Deny")}}
  /\ waiting = NoCall
  /\ chosen = {<<rule.reach, rule.effect>> : rule \in {each \in rules : each.effect = "Deny"}}
  /\ last = Nothing

Opens ==
  /\ ~open
  /\ open' = TRUE
  /\ rules' = IF BroadDropped THEN {rule \in rules : rule # Rule(Every, "Allow")} ELSE rules
  /\ UNCHANGED <<waiting, chosen, last>>

Decides(call) ==
  IF NeverFirst /\ Has("Deny", call) THEN "Denied"
  ELSE IF Has("Allow", call) THEN "Unasked"
  ELSE IF Has("Deny", call) THEN "Denied"
  ELSE "Asks"

Asked(call) ==
  /\ open
  /\ waiting = NoCall
  /\ LET how == Decides(call) IN
       /\ last' = [how |-> how, call |-> call]
       /\ waiting' = IF how = "Asks" THEN call ELSE NoCall
  /\ UNCHANGED <<open, rules, chosen>>

AnswersOnce ==
  /\ waiting # NoCall
  /\ waiting' = NoCall
  /\ last' = Nothing
  /\ UNCHANGED <<open, rules, chosen>>

Saves(effect) ==
  /\ waiting \in Named
  /\ PushRefused => ~(waiting = "Push" /\ effect = "Allow")
  /\ LET reach == IF OwnReachOnly THEN NamedBy(waiting) ELSE Every IN
       rules' = {rule \in rules : rule.reach # reach} \cup {Rule(reach, effect)}
  /\ chosen' = {each \in chosen : each[1] # NamedBy(waiting)} \cup {<<NamedBy(waiting), effect>>}
  /\ waiting' = NoCall
  /\ last' = Nothing
  /\ UNCHANGED open

Revokes ==
  /\ open
  /\ waiting = NoCall
  /\ \E rule \in rules :
       /\ rules' = rules \ {rule}
       /\ chosen' = chosen \ {<<rule.reach, rule.effect>>}
  /\ last' = Nothing
  /\ UNCHANGED <<open, waiting>>

Next ==
  \/ Opens \/ AnswersOnce \/ Revokes
  \/ \E call \in Calls : Asked(call)
  \/ \E effect \in Effects : Saves(effect)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ open \in BOOLEAN
  /\ rules \subseteq [reach : Reaches, effect : Effects]
  /\ waiting \in Calls \cup {NoCall}
  /\ chosen \subseteq (Reaches \X Effects)

UnaskedOnlyWhereChosen ==
  last.how = "Unasked" =>
    \E each \in chosen : each[2] = "Allow" /\ Holds(each[1], last.call)
PushAlwaysAsks == ~(last.how = "Unasked" /\ last.call = "Push")
NeverWins ==
  last.how = "Unasked" =>
    ~\E each \in chosen : each[2] = "Deny" /\ Meets(each[1], last.call)
=============================================================================
