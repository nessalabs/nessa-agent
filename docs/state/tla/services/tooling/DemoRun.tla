------------------------------ MODULE DemoRun ------------------------------
EXTENDS Naturals
CONSTANT Chats
VARIABLES phase, gateway, folder, seeded, linked
vars == <<phase, gateway, folder, seeded, linked>>
Phases == {"starting", "seeding", "serving", "stopping", "stopped"}
Init == phase = "starting" /\ gateway = FALSE /\ folder = TRUE /\ seeded = 0 /\ linked = FALSE
GatewayUp == phase = "starting" /\ gateway' = TRUE /\ phase' = "seeding" /\ UNCHANGED <<folder, seeded, linked>>
StartFails == phase = "starting" /\ gateway' \in BOOLEAN /\ phase' = "stopping" /\ UNCHANGED <<folder, seeded, linked>>
SeedChat == phase = "seeding" /\ seeded < Chats /\ seeded' = seeded + 1 /\ UNCHANGED <<phase, gateway, folder, linked>>
TurnFails == phase = "seeding" /\ phase' = "stopping" /\ UNCHANGED <<gateway, folder, seeded, linked>>
Serve == phase = "seeding" /\ seeded = Chats /\ phase' = "serving" /\ linked' = TRUE /\ UNCHANGED <<gateway, folder, seeded>>
NewLink == phase = "serving" /\ linked' = TRUE /\ UNCHANGED <<phase, gateway, folder, seeded>>
Interrupt == phase \in {"starting", "seeding", "serving"} /\ phase' = "stopping" /\ UNCHANGED <<gateway, folder, seeded, linked>>
Stop == phase = "stopping" /\ gateway' = FALSE /\ folder' = FALSE /\ phase' = "stopped" /\ UNCHANGED <<seeded, linked>>
Next == GatewayUp \/ StartFails \/ SeedChat \/ TurnFails \/ Serve \/ NewLink \/ Interrupt \/ Stop
Spec == Init /\ [][Next]_vars
TypeOK == phase \in Phases /\ gateway \in BOOLEAN /\ folder \in BOOLEAN /\ seeded \in 0..Chats /\ linked \in BOOLEAN
LinkOnlyWhenWhole == linked => seeded = Chats
ServingIsWhole == phase = "serving" => (gateway /\ seeded = Chats)
StoppedLeavesNothing == phase = "stopped" => (~gateway /\ ~folder)
=============================================================================
