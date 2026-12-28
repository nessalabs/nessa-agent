---- MODULE OnboardingChoice ----
VARIABLES phase, answer, chosen, stood, outcome
vars == <<phase, answer, chosen, stood, outcome>>
Init == /\ phase = "Welcome" /\ answer = "None" /\ chosen = FALSE /\ stood = FALSE /\ outcome = "None"
Choosable == answer \in {"None","Ready"}
Report == /\ phase # "Done"
          /\ answer' \in {"Ready","NotReady"}
          /\ LET ruledOut == answer' = "NotReady" /\ (phase # "Summon" \/ answer = "None")
             IN /\ phase' = IF ruledOut /\ phase = "Summon" THEN "Agent" ELSE phase
                /\ chosen' = (chosen /\ ~ruledOut)
                /\ stood' = ((stood \/ answer' = "Ready") /\ chosen')
          /\ UNCHANGED outcome
Restart == /\ phase # "Done" /\ answer' = "None" /\ stood' = FALSE /\ UNCHANGED <<phase,chosen,outcome>>
Picker == /\ phase = "Welcome" /\ phase' = "Agent" /\ UNCHANGED <<answer,chosen,stood,outcome>>
Choose == /\ phase = "Agent" /\ Choosable /\ chosen' = TRUE /\ stood' = (answer = "Ready") /\ UNCHANGED <<phase,answer,outcome>>
Confirm == /\ phase = "Agent" /\ chosen /\ phase' = "Summon" /\ UNCHANGED <<answer,chosen,stood,outcome>>
Complete == /\ phase = "Summon" /\ phase' = "Done" /\ outcome' = "Completed" /\ UNCHANGED <<answer,chosen,stood>>
Dismiss == /\ phase # "Done" /\ phase' = "Done" /\ outcome' = "Dismissed" /\ chosen' = FALSE /\ stood' = FALSE /\ UNCHANGED answer
Next == Report \/ Restart \/ Picker \/ Choose \/ Confirm \/ Complete \/ Dismiss
Spec == Init /\ [][Next]_vars
PickerHoldsNoRuledOutChoice == phase \in {"Welcome","Agent"} /\ chosen => answer # "NotReady"
SummonNeedsAChoiceThatStood == phase = "Summon" => chosen /\ (answer = "NotReady" => stood)
CompletionHasChoice == outcome = "Completed" => chosen
====
