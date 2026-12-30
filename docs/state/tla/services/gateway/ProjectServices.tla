---- MODULE ProjectServices ----
EXTENDS Naturals, FiniteSets
VARIABLES saved, known, run, launching, alive, held, reports, asked, answered, chat, gateway, crashes
vars == <<saved, known, run, launching, alive, held, reports, asked, answered, chat, gateway, crashes>>
Runs == 1..2
IsOver(state) == state \in {"None", "Over"}
Init == /\ saved = "None" /\ known = "None" /\ run = 0 /\ launching = FALSE /\ alive = {}
        /\ held = 0 /\ reports = {} /\ asked = {} /\ answered = {} /\ chat = "Here"
        /\ gateway = "Up" /\ crashes = 0
Finish == /\ known' = "Over" /\ saved' \in {saved, "Over"}
Start == /\ gateway = "Up" /\ chat = "Here" /\ IsOver(known) /\ run < 2
         /\ saved' = "Wanted" /\ known' = "Wanted" /\ run' = run + 1 /\ launching' = TRUE
         /\ UNCHANGED <<alive, held, reports, asked, answered, chat, gateway, crashes>>
Launch == /\ gateway = "Up" /\ launching /\ known = "Wanted"
          /\ launching' = FALSE /\ alive' = alive \cup {run} /\ held' = run
          /\ UNCHANGED <<saved, known, run, reports, asked, answered, chat, gateway, crashes>>
LaunchFails == /\ gateway = "Up" /\ launching
               /\ launching' = FALSE /\ Finish
               /\ UNCHANGED <<run, alive, held, reports, asked, answered, chat, gateway, crashes>>
Exit == /\ alive # {}
        /\ \E r \in alive :
             /\ alive' = alive \ {r}
             /\ reports' = IF held = r THEN reports \cup {r} ELSE reports
        /\ UNCHANGED <<saved, known, run, launching, held, asked, answered, chat, gateway, crashes>>
Report == \E r \in reports :
            /\ reports' = reports \ {r}
            /\ IF r = run
               THEN /\ Finish /\ held' = 0
               ELSE UNCHANGED <<saved, known, held>>
            /\ UNCHANGED <<run, launching, alive, asked, answered, chat, gateway, crashes>>
Settle == /\ gateway = "Up" /\ known = "Over" /\ saved # "Over" /\ saved' = "Over"
          /\ UNCHANGED <<known, run, launching, alive, held, reports, asked, answered, chat, gateway, crashes>>
AskStop == /\ gateway \in {"Up", "Taking"} /\ known = "Wanted"
           /\ saved' = "Stopping" /\ known' = "Stopping" /\ asked' = asked \cup {run}
           /\ UNCHANGED <<run, launching, alive, held, reports, answered, chat, gateway, crashes>>
OldAsksStop == /\ gateway = "Taking" /\ saved = "Wanted"
               /\ saved' = "Stopping" /\ asked' = asked \cup {run}
               /\ UNCHANGED <<known, run, launching, alive, held, reports, answered, chat, gateway, crashes>>
End == /\ gateway = "Up" /\ known = "Stopping" /\ ~launching /\ held = run
       /\ alive' = alive \ {run} /\ Finish /\ held' = 0
       /\ UNCHANGED <<run, launching, reports, asked, answered, chat, gateway, crashes>>
AnswerStopped == /\ gateway = "Up" /\ run \in asked /\ known = "Over" /\ saved = "Over"
                 /\ answered' = answered \cup {run}
                 /\ UNCHANGED <<saved, known, run, launching, alive, held, reports, asked, chat, gateway, crashes>>
Delete == /\ gateway = "Up" /\ chat = "Here" /\ chat' = "Deleting"
          /\ UNCHANGED <<saved, known, run, launching, alive, held, reports, asked, answered, gateway, crashes>>
ChatGoes == /\ gateway = "Up" /\ chat = "Deleting" /\ IsOver(known) /\ IsOver(saved)
            /\ chat' = "Gone"
            /\ UNCHANGED <<saved, known, run, launching, alive, held, reports, asked, answered, gateway, crashes>>
GatewayGoes == /\ gateway \in {"Up", "Taking"} /\ crashes < 2 /\ gateway' = "Down"
               /\ crashes' = crashes + 1
               /\ launching' = FALSE /\ held' = 0 /\ reports' = {} /\ known' = "None"
               /\ UNCHANGED <<saved, run, alive, asked, answered, chat>>
GatewayComes == /\ gateway = "Down" /\ gateway' = "Taking" /\ known' = saved
                /\ UNCHANGED <<saved, run, launching, alive, held, reports, asked, answered, chat, crashes>>
Merged == IF "Stopping" \in {saved, known} THEN "Stopping" ELSE saved
TakeBack == /\ gateway = "Taking" /\ gateway' = "Up"
            /\ IF IsOver(saved)
               THEN held' = 0 /\ known' = saved /\ UNCHANGED saved
               ELSE IF run \in alive
                    THEN held' = run /\ known' = Merged /\ saved' \in {saved, Merged}
                    ELSE held' = 0 /\ Finish
            /\ UNCHANGED <<run, launching, alive, reports, asked, answered, chat, crashes>>
Next == \/ Start \/ Launch \/ LaunchFails \/ Exit \/ Report \/ Settle \/ AskStop \/ OldAsksStop
        \/ End \/ AnswerStopped \/ Delete \/ ChatGoes \/ GatewayGoes \/ GatewayComes \/ TakeBack
Spec == Init /\ [][Next]_vars
OneProgram == Cardinality(alive) <= 1
OverIsOver == (IsOver(saved) \/ (gateway = "Up" /\ IsOver(known))) => alive = {}
StopIsKept == run \in asked => saved # "Wanted" /\ (gateway = "Up" => known # "Wanted")
StoppedIsWritten == run \in answered => saved = "Over"
NoneAfterTheChat == chat = "Gone" => alive = {} /\ ~launching
====
