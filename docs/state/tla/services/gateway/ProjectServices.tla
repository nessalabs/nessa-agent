---- MODULE ProjectServices ----
EXTENDS Naturals, FiniteSets
VARIABLES saved, run, launching, alive, held, reports, asked, chat, gateway, crashes
vars == <<saved, run, launching, alive, held, reports, asked, chat, gateway, crashes>>
Runs == 1..2
Init == /\ saved = "None" /\ run = 0 /\ launching = FALSE /\ alive = {} /\ held = 0
        /\ reports = {} /\ asked = {} /\ chat = "Here" /\ gateway = "Up" /\ crashes = 0
Start == /\ gateway = "Up" /\ chat = "Here" /\ saved \in {"None", "Over"} /\ run < 2
         /\ saved' = "Wanted" /\ run' = run + 1 /\ launching' = TRUE
         /\ UNCHANGED <<alive, held, reports, asked, chat, gateway, crashes>>
Launch == /\ gateway = "Up" /\ launching /\ saved = "Wanted"
          /\ launching' = FALSE /\ alive' = alive \cup {run} /\ held' = run
          /\ UNCHANGED <<saved, run, reports, asked, chat, gateway, crashes>>
LaunchFails == /\ gateway = "Up" /\ launching
               /\ launching' = FALSE /\ saved' = "Over"
               /\ UNCHANGED <<run, alive, held, reports, asked, chat, gateway, crashes>>
Exit == /\ alive # {}
        /\ \E r \in alive :
             /\ alive' = alive \ {r}
             /\ reports' = IF held = r THEN reports \cup {r} ELSE reports
        /\ UNCHANGED <<saved, run, launching, held, asked, chat, gateway, crashes>>
Report == \E r \in reports :
            /\ reports' = reports \ {r}
            /\ IF r = run
               THEN /\ saved' = "Over" /\ held' = 0
               ELSE UNCHANGED <<saved, held>>
            /\ UNCHANGED <<run, launching, alive, asked, chat, gateway, crashes>>
AskStop == /\ gateway = "Up" /\ saved = "Wanted"
           /\ saved' = "Stopping" /\ asked' = asked \cup {run}
           /\ UNCHANGED <<run, launching, alive, held, reports, chat, gateway, crashes>>
End == /\ gateway = "Up" /\ saved = "Stopping" /\ ~launching /\ held = run
       /\ alive' = alive \ {run} /\ saved' = "Over" /\ held' = 0
       /\ UNCHANGED <<run, launching, reports, asked, chat, gateway, crashes>>
Delete == /\ gateway = "Up" /\ chat = "Here" /\ chat' = "Deleting"
          /\ UNCHANGED <<saved, run, launching, alive, held, reports, asked, gateway, crashes>>
ChatGoes == /\ gateway = "Up" /\ chat = "Deleting" /\ saved \in {"None", "Over"}
            /\ chat' = "Gone"
            /\ UNCHANGED <<saved, run, launching, alive, held, reports, asked, gateway, crashes>>
GatewayGoes == /\ gateway = "Up" /\ crashes < 2 /\ gateway' = "Down" /\ crashes' = crashes + 1
               /\ launching' = FALSE /\ held' = 0 /\ reports' = {}
               /\ UNCHANGED <<saved, run, alive, asked, chat>>
GatewayComes == /\ gateway = "Down" /\ gateway' = "Up"
                /\ IF saved \in {"Wanted", "Stopping"}
                   THEN IF run \in alive
                        THEN held' = run /\ saved' = saved
                        ELSE held' = 0 /\ saved' = "Over"
                   ELSE UNCHANGED <<held, saved>>
                /\ UNCHANGED <<run, launching, alive, reports, asked, chat, crashes>>
Next == \/ Start \/ Launch \/ LaunchFails \/ Exit \/ Report \/ AskStop \/ End
        \/ Delete \/ ChatGoes \/ GatewayGoes \/ GatewayComes
Spec == Init /\ [][Next]_vars
OneProgram == Cardinality(alive) <= 1
OverIsOver == saved \in {"None", "Over"} => alive = {}
StopIsKept == run \in asked => saved # "Wanted"
NoneAfterTheChat == chat = "Gone" => alive = {} /\ ~launching
====
