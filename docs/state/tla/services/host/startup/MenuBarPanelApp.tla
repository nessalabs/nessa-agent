---- MODULE MenuBarPanelApp ----
EXTENDS Naturals, Sequences

VARIABLES nessa, onboarded, offered, installed, nessaVersion, panels, panelVersion,
          connected, pipe, above, gatewayBy, replays, nessaRev, gwChanges,
          replica, panelRev, pageGw, pageRev, installing, grace, shown,
          recordedUnseen, launches, dropped, starting, panelOf, inUse
vars == <<nessa, onboarded, offered, installed, nessaVersion, panels, panelVersion,
          connected, pipe, above, gatewayBy, replays, nessaRev, gwChanges,
          replica, panelRev, pageGw, pageRev, installing, grace, shown,
          recordedUnseen, launches, dropped, starting, panelOf, inUse>>

SingleInstance == TRUE
OneLaunchAtATime == TRUE
StaleLeaves == TRUE
OrderedPipe == TRUE
ClearOnClose == TRUE
SnapshotOnConnect == TRUE
PanelNeverStartsGateway == TRUE
PanelWaitsForSetup == TRUE
PanelNumbersStartup == TRUE
GraceOnClose == TRUE
AwaitShown == TRUE
VersionCheck == TRUE
OwnPanelOnly == TRUE
Witness == TRUE

Unmanaged == "unmanaged"
State(setup_, gw_, rev_) == [setup |-> setup_, gw |-> gw_, rev |-> rev_]
Tell(setup_, gw_, rev_) ==
  IF connected THEN Append(pipe, State(setup_, gw_, rev_)) ELSE pipe
NessaGw(by) == IF by = "nessa" THEN "up" ELSE "down"
FreshPanel ==
  /\ replica' = Unmanaged
  /\ panelRev' = 0
  /\ pageGw' = "unmanaged"
  /\ pageRev' = 0
  /\ installing' = 0
  /\ grace' = FALSE
PanelSide == <<replica, panelRev, pageGw, pageRev, installing, grace>>
Setup == <<shown, recordedUnseen, launches, dropped, starting>>

Init ==
  /\ nessa = "off"
  /\ onboarded = FALSE
  /\ offered = FALSE
  /\ installed = 1
  /\ nessaVersion = 0
  /\ panels = 0
  /\ panelVersion = 0
  /\ connected = FALSE
  /\ pipe = <<>>
  /\ above = FALSE
  /\ gatewayBy = "none"
  /\ replays = 0
  /\ nessaRev = 0
  /\ gwChanges = 0
  /\ replica = Unmanaged
  /\ panelRev = 0
  /\ pageGw = "unmanaged"
  /\ pageRev = 0
  /\ installing = 0
  /\ grace = FALSE
  /\ shown = FALSE
  /\ recordedUnseen = FALSE
  /\ launches = 0
  /\ dropped = FALSE
  /\ starting = 0
  /\ panelOf = 0
  /\ inUse = FALSE

LaunchNessa ==
  /\ nessa = "off"
  /\ ~connected
  /\ launches < 2
  /\ starting = 0
  /\ launches' = launches + 1
  /\ nessa' = IF onboarded THEN "ready" ELSE "setup"
  /\ nessaVersion' = installed
  /\ gatewayBy' = "nessa"
  /\ nessaRev' = 1
  /\ offered' = TRUE
  /\ UNCHANGED <<onboarded, installed, panels, panelVersion, connected, pipe, above, replays,
                 gwChanges, PanelSide, shown, recordedUnseen, dropped, starting>>

PanelShows ==
  /\ connected
  /\ nessa = "setup"
  /\ ~shown
  /\ shown' = TRUE
  /\ UNCHANGED <<nessa, onboarded, offered, installed, nessaVersion, panels, panelVersion,
                 connected, pipe, above, gatewayBy, replays, nessaRev, gwChanges, PanelSide,
                 recordedUnseen, launches, dropped, starting>>

FinishSetup ==
  /\ nessa = "setup"
  /\ shown \/ ~AwaitShown
  /\ nessa' = "ready"
  /\ onboarded' = TRUE
  /\ recordedUnseen' = (recordedUnseen \/ ~shown)
  /\ shown' = FALSE
  /\ pipe' = Tell(FALSE, NessaGw(gatewayBy), nessaRev)
  /\ UNCHANGED <<offered, installed, nessaVersion, panels, panelVersion, connected, above,
                 gatewayBy, replays, nessaRev, gwChanges, PanelSide, launches, dropped, starting>>

ReplaySetup ==
  /\ nessa = "ready"
  /\ replays < 1
  /\ launches = 1
  /\ nessa' = "setup"
  /\ replays' = replays + 1
  /\ pipe' = Tell(TRUE, NessaGw(gatewayBy), nessaRev)
  /\ UNCHANGED <<onboarded, offered, installed, nessaVersion, panels, panelVersion, connected,
                 above, gatewayBy, nessaRev, gwChanges, PanelSide, Setup>>

LaunchPanel ==
  /\ nessa # "off"
  /\ panels = 0 \/ ~SingleInstance
  /\ starting = 0 \/ ~OneLaunchAtATime
  /\ panels + starting < 2
  /\ starting' = starting + 1
  /\ UNCHANGED <<nessa, onboarded, offered, installed, nessaVersion, panels, panelVersion,
                 connected, pipe, above, gatewayBy, replays, nessaRev, gwChanges, PanelSide,
                 shown, recordedUnseen, launches, dropped>>

PanelStarts ==
  /\ starting > 0
  /\ starting' = 0
  /\ IF panels > 0 /\ SingleInstance
       THEN UNCHANGED <<panels, panelVersion, gatewayBy, PanelSide>>
       ELSE /\ panels' = panels + starting
            /\ panelVersion' = installed
            /\ gatewayBy' = IF ~PanelNeverStartsGateway /\ gatewayBy = "none"
                              THEN "panel" ELSE gatewayBy
            /\ IF panels = 0 THEN FreshPanel ELSE UNCHANGED PanelSide
  /\ UNCHANGED <<nessa, onboarded, offered, installed, nessaVersion, connected, pipe, above,
                 replays, nessaRev, gwChanges, shown, recordedUnseen, launches, dropped>>

PanelLaunchedAlone ==
  /\ nessa = "off"
  /\ panels = 0
  /\ onboarded \/ ~PanelWaitsForSetup
  /\ panels' = 1
  /\ panelVersion' = installed
  /\ FreshPanel
  /\ UNCHANGED <<nessa, onboarded, offered, installed, nessaVersion, connected, pipe, above,
                 gatewayBy, replays, nessaRev, gwChanges, Setup>>

Connect ==
  /\ nessa # "off"
  /\ panels > 0
  /\ ~connected
  /\ LET own == panelOf = launches \/ inUse' \/ panelVersion # installed \/ ~OwnPanelOnly
         sameBuild == panelVersion = nessaVersion \/ ~VersionCheck
         links == sameBuild /\ own
         leaves == (panelVersion # installed /\ StaleLeaves) \/ (sameBuild /\ ~own)
     IN IF ~links /\ leaves
       THEN /\ panels' = panels - 1
            /\ panelVersion' = IF panels = 1 THEN 0 ELSE panelVersion
            /\ IF panels = 1 THEN FreshPanel ELSE UNCHANGED PanelSide
            /\ UNCHANGED <<connected, pipe>>
       ELSE IF ~links /\ panelVersion = installed
       THEN UNCHANGED <<panels, panelVersion, connected, pipe, PanelSide>>
       ELSE /\ connected' = TRUE
            /\ pipe' = IF SnapshotOnConnect
                         THEN <<State(nessa = "setup", NessaGw(gatewayBy), nessaRev)>>
                         ELSE <<>>
            /\ installing' = IF installing # launches THEN 0 ELSE installing
            /\ grace' = FALSE
            /\ UNCHANGED <<panels, panelVersion, replica, panelRev, pageGw, pageRev>>
  /\ UNCHANGED <<nessa, onboarded, offered, installed, nessaVersion, above, gatewayBy, replays,
                 nessaRev, gwChanges, Setup>>

Emit(gw_, rev_) ==
  IF rev_ > pageRev
    THEN /\ pageGw' = gw_
         /\ pageRev' = rev_
    ELSE UNCHANGED <<pageGw, pageRev>>

PanelReads(i) ==
  /\ connected
  /\ i \in 1..Len(pipe)
  /\ OrderedPipe => i = 1
  /\ LET m == pipe[i]
         changed == replica # m.gw
         rev_ == IF PanelNumbersStartup THEN panelRev + 1 ELSE m.rev
     IN /\ above' = m.setup
        /\ replica' = m.gw
        /\ IF changed
             THEN /\ panelRev' = IF PanelNumbersStartup THEN panelRev + 1 ELSE panelRev
                  /\ Emit(m.gw, rev_)
             ELSE UNCHANGED <<panelRev, pageGw, pageRev>>
  /\ pipe' = SubSeq(pipe, 1, i - 1) \o SubSeq(pipe, i + 1, Len(pipe))
  /\ UNCHANGED <<nessa, onboarded, offered, installed, nessaVersion, panels, panelVersion,
                 connected, gatewayBy, replays, nessaRev, gwChanges, installing, grace, Setup>>

PanelAsksInstall ==
  /\ connected
  /\ nessa = "ready"
  /\ installed < 2
  /\ installing = 0
  /\ launches = 1
  /\ installing' = launches
  /\ UNCHANGED <<nessa, onboarded, offered, installed, nessaVersion, panels, panelVersion,
                 connected, pipe, above, gatewayBy, replays, nessaRev, gwChanges, replica,
                 panelRev, pageGw, pageRev, grace, Setup>>

QuitNessa ==
  /\ nessa # "off"
  /\ nessa' = "off"
  /\ nessaVersion' = 0
  /\ shown' = FALSE
  /\ UNCHANGED <<onboarded, offered, installed, panels, panelVersion, connected, pipe, above,
                 gatewayBy, replays, nessaRev, gwChanges, PanelSide, recordedUnseen,
                 launches, dropped, starting>>

InstallUpdate ==
  /\ nessa = "ready"
  /\ installing # 0
  /\ installed < 2
  /\ installed' = installed + 1
  /\ nessa' = "off"
  /\ nessaVersion' = 0
  /\ UNCHANGED <<onboarded, offered, panels, panelVersion, connected, pipe, above, gatewayBy,
                 replays, nessaRev, gwChanges, PanelSide, Setup>>

ReplacedOnDisk ==
  /\ nessa = "ready"
  /\ launches = 1
  /\ panels = 0
  /\ starting = 0
  /\ installed < 2
  /\ installing = 0
  /\ installed' = installed + 1
  /\ UNCHANGED <<nessa, onboarded, offered, nessaVersion, panels, panelVersion, connected, pipe,
                 above, gatewayBy, replays, nessaRev, gwChanges, PanelSide, Setup>>

PanelSeesClose ==
  /\ connected
  /\ nessa = "off" \/ (installing # 0 /\ ~dropped /\ launches = 1)
  /\ connected' = FALSE
  /\ pipe' = <<>>
  /\ above' = IF ClearOnClose THEN FALSE ELSE above
  /\ replica' = Unmanaged
  /\ IF replica # Unmanaged
       THEN /\ panelRev' = panelRev + 1
            /\ Emit("unmanaged", panelRev + 1)
       ELSE UNCHANGED <<panelRev, pageGw, pageRev>>
  /\ grace' = (installing # 0 /\ GraceOnClose)
  /\ dropped' = (dropped \/ nessa # "off")
  /\ UNCHANGED <<nessa, onboarded, offered, installed, nessaVersion, panels, panelVersion,
                 gatewayBy, replays, nessaRev, gwChanges, installing, shown, recordedUnseen,
                 launches, starting>>

GraceEnds ==
  /\ grace
  /\ ~connected
  /\ grace' = FALSE
  /\ installing' = 0
  /\ UNCHANGED <<nessa, onboarded, offered, installed, nessaVersion, panels, panelVersion,
                 connected, pipe, above, gatewayBy, replays, nessaRev, gwChanges, replica,
                 panelRev, pageGw, pageRev, Setup>>

QuitPanel ==
  /\ panels > 0
  /\ panels' = panels - 1
  /\ panelVersion' = IF panels = 1 THEN 0 ELSE panelVersion
  /\ connected' = FALSE
  /\ pipe' = <<>>
  /\ above' = FALSE
  /\ FreshPanel
  /\ UNCHANGED <<nessa, onboarded, offered, installed, nessaVersion, gatewayBy, replays,
                 nessaRev, gwChanges, Setup>>

GatewayStops ==
  /\ nessa # "off"
  /\ launches = 1
  /\ gatewayBy # "none"
  /\ gwChanges < 1
  /\ gatewayBy' = "none"
  /\ gwChanges' = gwChanges + 1
  /\ nessaRev' = nessaRev + 1
  /\ pipe' = Tell(nessa = "setup", "down", nessaRev + 1)
  /\ UNCHANGED <<nessa, onboarded, offered, installed, nessaVersion, panels, panelVersion,
                 connected, above, replays, PanelSide, Setup>>

NessaStartsGateway ==
  /\ nessa # "off"
  /\ gatewayBy = "none"
  /\ gwChanges < 1
  /\ gatewayBy' = "nessa"
  /\ gwChanges' = gwChanges + 1
  /\ nessaRev' = nessaRev + 1
  /\ pipe' = Tell(nessa = "setup", "up", nessaRev + 1)
  /\ UNCHANGED <<nessa, onboarded, offered, installed, nessaVersion, panels, panelVersion,
                 connected, above, replays, PanelSide, Setup>>

PanelReconnects ==
  /\ panels > 0
  /\ gatewayBy = "none"
  /\ ~PanelNeverStartsGateway
  /\ gatewayBy' = "panel"
  /\ UNCHANGED <<nessa, onboarded, offered, installed, nessaVersion, panels, panelVersion,
                 connected, pipe, above, replays, nessaRev, gwChanges, PanelSide, Setup>>

PanelIsFree ==
  /\ inUse
  /\ inUse' = FALSE
  /\ LET leaves == /\ connected
                   /\ nessa # "off"
                   /\ panelOf # launches
                   /\ panelVersion = installed
                   /\ OwnPanelOnly
     IN IF leaves
        THEN /\ panels' = panels - 1
             /\ panelVersion' = 0
             /\ connected' = FALSE
             /\ pipe' = <<>>
             /\ above' = FALSE
             /\ FreshPanel
        ELSE UNCHANGED <<panels, panelVersion, connected, pipe, above, PanelSide>>
  /\ UNCHANGED <<nessa, onboarded, offered, installed, nessaVersion, gatewayBy, replays,
                 nessaRev, gwChanges, Setup>>

Next ==
  \/ LaunchNessa \/ PanelShows \/ FinishSetup \/ ReplaySetup
  \/ LaunchPanel \/ PanelStarts \/ PanelLaunchedAlone
  \/ Connect \/ \E i \in 1..Len(pipe) : PanelReads(i)
  \/ PanelAsksInstall \/ QuitNessa \/ InstallUpdate \/ ReplacedOnDisk \/ PanelSeesClose \/ GraceEnds
  \/ QuitPanel \/ GatewayStops \/ PanelReconnects

PanelStartedBy ==
  panelOf' = IF panels' = 0 THEN 0
             ELSE IF panels > 0 THEN panelOf
             ELSE IF starting > starting' THEN launches
             ELSE 0

Connects == ~connected /\ connected'
UseIsKept ==
  inUse' \in IF Connects /\ panelOf # launches /\ gwChanges = 0 /\ nessa = "ready" THEN BOOLEAN
            ELSE IF connected' THEN {inUse} ELSE {FALSE}

Step ==
  \/ inUse' \in BOOLEAN /\ Next /\ PanelStartedBy /\ UseIsKept
  \/ PanelIsFree /\ PanelStartedBy

Spec == Init /\ [][Step]_vars

TypeOK ==
  /\ nessa \in {"off", "setup", "ready"}
  /\ panels \in 0..2
  /\ starting \in 0..2
  /\ connected \in BOOLEAN
  /\ above \in BOOLEAN
  /\ Len(pipe) <= 6
  /\ pageGw \in {"unmanaged", "up", "down"}

OnePanel == panels <= 1
GatewayByNessa == gatewayBy \in {"none", "nessa"}
PanelAfterOffer == panels > 0 => offered
CheckedPanelIsCurrent == (connected /\ nessa # "off") => panelVersion = nessaVersion
AboveNeedsLink == above => connected
AboveMatchesSetup == (connected /\ nessa # "off" /\ pipe = <<>>) => (above = (nessa = "setup"))
PageShowsNessasGateway ==
  (connected /\ nessa # "off" /\ pipe = <<>>) => pageGw = NessaGw(gatewayBy)
InstallNeverStranded == installing # 0 => (connected \/ grace)
RecordedOverShownPanel == ~recordedUnseen
PanelCountsAsNessa ==
  (connected /\ nessa # "off" /\ ~inUse /\ panelVersion = installed) => panelOf = launches

====
