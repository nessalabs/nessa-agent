---- MODULE HostComposition ----
VARIABLES location, phase, compositionStarted, required, gateway, surface
vars == <<location, phase, compositionStarted, required, gateway, surface>>

Init ==
  /\ location \in {"InstallLocation", "OrdinaryLocation"}
  /\ phase = "CheckingLaunch"
  /\ compositionStarted = FALSE
  /\ required = FALSE
  /\ gateway = FALSE
  /\ surface = "None"

Classify ==
  /\ phase = "CheckingLaunch"
  /\ phase' = IF location = "InstallLocation" THEN "InstallRequired" ELSE "Composing"
  /\ UNCHANGED <<location, compositionStarted, required, gateway, surface>>

Compose ==
  /\ phase = "Composing"
  /\ phase' \in {"Ready", "Refused"}
  /\ compositionStarted' = TRUE
  /\ required' = (phase' = "Ready")
  /\ UNCHANGED <<location, gateway, surface>>

StartGateway ==
  /\ phase = "Ready"
  /\ required
  /\ gateway' = TRUE
  /\ UNCHANGED <<location, phase, compositionStarted, required, surface>>

ShowRefusal ==
  /\ phase \in {"InstallRequired", "Refused"}
  /\ surface' = IF phase = "InstallRequired" THEN "InstallPrompt" ELSE "Refusal"
  /\ UNCHANGED <<location, phase, compositionStarted, required, gateway>>

ShowReady ==
  /\ phase = "Ready"
  /\ surface = "None"
  /\ surface' \in {"Setup", "Desktop"}
  /\ UNCHANGED <<location, phase, compositionStarted, required, gateway>>

Next == Classify \/ Compose \/ StartGateway \/ ShowRefusal \/ ShowReady
Spec == Init /\ [][Next]_vars

RequiredBeforeGateway == gateway => required
InstallLocationNeverComposes == location = "InstallLocation" => ~compositionStarted /\ ~gateway
RefusalSurface == phase = "Refused" => ~gateway /\ surface \in {"None", "Refusal"}
InstallRefusalSurface == phase = "InstallRequired" => surface \in {"None", "InstallPrompt"}
====
