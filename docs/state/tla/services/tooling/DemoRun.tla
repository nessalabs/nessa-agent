------------------------------ MODULE DemoRun ------------------------------
EXTENDS Naturals
CONSTANT Chats
VARIABLES phase, gateway, folder, seeded, linked, asked
vars == <<phase, gateway, folder, seeded, linked, asked>>
Phases == {"starting", "seeding", "serving", "stopping", "stopped"}
Init == phase = "starting" /\ gateway = FALSE /\ folder = TRUE /\ seeded = 0 /\ linked = FALSE /\ asked = FALSE
GatewayUp == phase = "starting" /\ gateway' = TRUE /\ phase' = (IF asked THEN "stopping" ELSE "seeding") /\ UNCHANGED <<folder, seeded, linked, asked>>
StartFails == phase = "starting" /\ gateway' = FALSE /\ phase' = "stopping" /\ UNCHANGED <<folder, seeded, linked, asked>>
SeedChat == phase = "seeding" /\ seeded < Chats /\ seeded' = seeded + 1 /\ UNCHANGED <<phase, gateway, folder, linked, asked>>
TurnFails == phase = "seeding" /\ phase' = "stopping" /\ UNCHANGED <<gateway, folder, seeded, linked, asked>>
Serve == phase = "seeding" /\ seeded = Chats /\ phase' = "serving" /\ linked' = TRUE /\ UNCHANGED <<gateway, folder, seeded, asked>>
NewLink == phase = "serving" /\ linked' = TRUE /\ UNCHANGED <<phase, gateway, folder, seeded, asked>>
StartInterrupt == phase = "starting" /\ asked' = TRUE /\ UNCHANGED <<phase, gateway, folder, seeded, linked>>
RunInterrupt == phase \in {"seeding", "serving"} /\ asked' = TRUE /\ phase' = "stopping" /\ UNCHANGED <<gateway, folder, seeded, linked>>
RepeatInterrupt == phase = "stopping" /\ asked' = TRUE /\ phase' = "stopping" /\ UNCHANGED <<gateway, folder, seeded, linked>>
Stop == phase = "stopping" /\ gateway' = FALSE /\ folder' = FALSE /\ phase' = "stopped" /\ UNCHANGED <<seeded, linked, asked>>
Next == GatewayUp \/ StartFails \/ SeedChat \/ TurnFails \/ Serve \/ NewLink \/ StartInterrupt \/ RunInterrupt \/ RepeatInterrupt \/ Stop
Spec == Init /\ [][Next]_vars
TypeOK == phase \in Phases /\ gateway \in BOOLEAN /\ folder \in BOOLEAN /\ seeded \in 0..Chats /\ linked \in BOOLEAN /\ asked \in BOOLEAN
LinkOnlyWhenWhole == linked => seeded = Chats
ServingIsWhole == phase = "serving" => (gateway /\ seeded = Chats)
AskedNeverRuns == asked => phase \notin {"seeding", "serving"}
StoppedLeavesNothing == phase = "stopped" => (~gateway /\ ~folder)
=============================================================================
