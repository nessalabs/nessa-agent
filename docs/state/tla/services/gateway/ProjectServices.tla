---- MODULE ProjectServices ----
EXTENDS Naturals, FiniteSets
VARIABLES saved, known, run, launching, alive, held, reports, asked, answered, ended, chat, gateway, old, owes, crashes
vars == <<saved, known, run, launching, alive, held, reports, asked, answered, ended, chat, gateway, old, owes, crashes>>
Runs == 1..2
IsOver(state) == state \in {"None", "Over"}
Init == /\ saved = "None" /\ known = "None" /\ run = 0 /\ launching = FALSE /\ alive = {}
        /\ held = 0 /\ reports = {} /\ asked = {} /\ answered = {} /\ ended = {} /\ chat = "Here"
        /\ gateway = "Up" /\ old = "Gone" /\ owes = 0 /\ crashes = 0
SaveOver == saved' = "Over" /\ ended' = ended \cup {run}
Finish == /\ known' = "Over" /\ (SaveOver \/ UNCHANGED <<saved, ended>>)
Start == /\ gateway = "Up" /\ chat = "Here" /\ IsOver(known) /\ run < 2
         /\ ended' = IF run = 0 THEN ended ELSE ended \cup {run}
         /\ saved' = "Wanted" /\ known' = "Wanted" /\ run' = run + 1 /\ launching' = TRUE
         /\ UNCHANGED <<alive, held, reports, asked, answered, chat, gateway, old, owes, crashes>>
Launch == /\ gateway = "Up" /\ launching /\ known = "Wanted"
          /\ launching' = FALSE /\ alive' = alive \cup {run} /\ held' = run
          /\ UNCHANGED <<saved, known, run, reports, asked, answered, ended, chat, gateway, old, owes, crashes>>
LaunchFails == /\ gateway = "Up" /\ launching
               /\ launching' = FALSE /\ Finish
               /\ UNCHANGED <<run, alive, held, reports, asked, answered, chat, gateway, old, owes, crashes>>
Exit == /\ alive # {}
        /\ \E r \in alive :
             /\ alive' = alive \ {r}
             /\ reports' = IF held = r THEN reports \cup {r} ELSE reports
        /\ UNCHANGED <<saved, known, run, launching, held, asked, answered, ended, chat, gateway, old, owes, crashes>>
Report == \E r \in reports :
            /\ reports' = reports \ {r}
            /\ IF r = run
               THEN /\ Finish /\ held' = 0
               ELSE UNCHANGED <<saved, known, held, ended>>
            /\ UNCHANGED <<run, launching, alive, asked, answered, chat, gateway, old, owes, crashes>>
Settle == /\ gateway = "Up" /\ known = "Over" /\ saved # "Over" /\ SaveOver
          /\ UNCHANGED <<known, run, launching, alive, held, reports, asked, answered, chat, gateway, old, owes, crashes>>
AskStop == /\ gateway \in {"Up", "Taking"} /\ known = "Wanted"
           /\ IF IsOver(saved)
              THEN known' = saved /\ UNCHANGED <<saved, asked>>
              ELSE /\ saved' = "Stopping" /\ known' = "Stopping" /\ asked' = asked \cup {run}
           /\ UNCHANGED <<run, launching, alive, held, reports, answered, ended, chat, gateway, old, owes, crashes>>
OldAsksStop == /\ gateway = "Taking" /\ old = "Here" /\ saved = "Wanted"
               /\ saved' = "Stopping" /\ asked' = asked \cup {run}
               /\ UNCHANGED <<known, run, launching, alive, held, reports, answered, ended, chat, gateway, old, owes, crashes>>
OldEnds == /\ gateway = "Taking" /\ old = "Here" /\ ~IsOver(saved) /\ owes = 0
           /\ alive' = alive \ {run}
           /\ \/ SaveOver /\ UNCHANGED owes
              \/ owes' = run /\ UNCHANGED <<saved, ended>>
           /\ UNCHANGED <<known, run, launching, held, reports, asked, answered, chat, gateway, old, crashes>>
OldStarts == /\ gateway = "Taking" /\ old = "Here" /\ chat = "Here" /\ saved = "Over" /\ owes = 0 /\ run < 2
             /\ saved' = "Wanted" /\ run' = run + 1 /\ alive' = {run + 1}
             /\ UNCHANGED <<known, launching, held, reports, asked, answered, ended, chat, gateway, old, owes, crashes>>
OldRemoves == /\ gateway = "Taking" /\ old = "Here" /\ saved = "Over" /\ saved' = "None"
              /\ UNCHANGED <<known, run, launching, alive, held, reports, asked, answered, ended, chat, gateway, old, owes, crashes>>
OldLetsGo == /\ old = "Here" /\ old' = "Gone"
             /\ UNCHANGED <<saved, known, run, launching, alive, held, reports, asked, answered, ended, chat, gateway, owes, crashes>>
OldSettles == /\ owes # 0 /\ owes' = 0
              /\ IF owes = run /\ ~IsOver(saved) THEN SaveOver ELSE UNCHANGED <<saved, ended>>
              /\ UNCHANGED <<known, run, launching, alive, held, reports, asked, answered, chat, gateway, old, crashes>>
End == /\ gateway = "Up" /\ known = "Stopping" /\ ~launching /\ held = run
       /\ alive' = alive \ {run} /\ Finish /\ held' = 0
       /\ UNCHANGED <<run, launching, reports, asked, answered, chat, gateway, old, owes, crashes>>
AnswerStopped == /\ gateway = "Up" /\ run \in asked /\ known = "Over" /\ saved = "Over"
                 /\ answered' = answered \cup {run}
                 /\ UNCHANGED <<saved, known, run, launching, alive, held, reports, asked, ended, chat, gateway, old, owes, crashes>>
Delete == /\ gateway = "Up" /\ chat = "Here" /\ chat' = "Deleting"
          /\ UNCHANGED <<saved, known, run, launching, alive, held, reports, asked, answered, ended, gateway, old, owes, crashes>>
ChatGoes == /\ gateway = "Up" /\ chat = "Deleting" /\ IsOver(known) /\ IsOver(saved)
            /\ chat' = "Gone"
            /\ UNCHANGED <<saved, known, run, launching, alive, held, reports, asked, answered, ended, gateway, old, owes, crashes>>
GatewayGoes == /\ gateway \in {"Up", "Taking"} /\ old = "Gone" /\ crashes < 1 /\ gateway' = "Down"
               /\ crashes' = crashes + 1
               /\ owes' \in {0, IF known = "Over" /\ ~IsOver(saved) THEN run ELSE 0}
               /\ launching' = FALSE /\ held' = 0 /\ reports' = {} /\ known' = "None"
               /\ UNCHANGED <<saved, run, alive, asked, answered, ended, chat, old>>
GatewayComes == /\ gateway = "Down" /\ gateway' = "Taking" /\ known' = saved /\ old' \in {"Here", "Gone"}
                /\ UNCHANGED <<saved, run, launching, alive, held, reports, asked, answered, ended, chat, owes, crashes>>
TakeBack == /\ gateway = "Taking" /\ old = "Gone" /\ gateway' = "Up"
            /\ IF IsOver(saved)
               THEN held' = 0 /\ known' = saved /\ UNCHANGED <<saved, ended>>
               ELSE IF run \in alive
                    THEN held' = run /\ known' = saved /\ UNCHANGED <<saved, ended>>
                    ELSE held' = 0 /\ Finish
            /\ UNCHANGED <<run, launching, alive, reports, asked, answered, chat, old, owes, crashes>>
Next == \/ Start \/ Launch \/ LaunchFails \/ Exit \/ Report \/ Settle \/ AskStop \/ End
        \/ OldAsksStop \/ OldEnds \/ OldStarts \/ OldRemoves \/ OldLetsGo \/ OldSettles
        \/ AnswerStopped \/ Delete \/ ChatGoes \/ GatewayGoes \/ GatewayComes \/ TakeBack
Spec == Init /\ [][Next]_vars
OneProgram == Cardinality(alive) <= 1
OverIsOver == (IsOver(saved) \/ (gateway = "Up" /\ IsOver(known))) => alive = {}
StopIsKept == run \in asked => saved # "Wanted" /\ (gateway = "Up" => known # "Wanted")
StoppedIsWritten == run \in answered => saved \in {"None", "Over"}
EndedStaysEnded == run \in ended => IsOver(saved)
NoneAfterTheChat == chat = "Gone" => alive = {} /\ ~launching
====
