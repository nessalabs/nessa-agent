------------------------------- MODULE RunApp -------------------------------
EXTENDS Naturals

VARIABLES app, run, told, toldRun, wait, from, trouble, shown, presses, did, other, lost, unread

vars == <<app, run, told, toldRun, wait, from, trouble, shown, presses, did, other, lost, unread>>
server == <<app, run>>
seen == <<told, toldRun>>

Apps == {"none", "over", "starting", "answering"}
More == IF did < 3 THEN did + 1 ELSE did

TypeOK ==
    /\ app \in Apps /\ told \in Apps
    /\ run \in 0..2 /\ toldRun \in 0..2 /\ from \in 0..2
    /\ wait \in {"none", "run", "agent"} /\ trouble \in BOOLEAN /\ shown \in BOOLEAN
    /\ presses \in 0..2 /\ did \in 0..3 /\ unread \in 0..2
    /\ other \in BOOLEAN /\ lost \in BOOLEAN

Init ==
    /\ app \in {"none", "over"} /\ run = 1 /\ told = app /\ toldRun = 1
    /\ wait = "none" /\ from = 0 /\ trouble = FALSE /\ shown = TRUE
    /\ presses = 0 /\ did = 0 /\ unread = 0 /\ other = FALSE /\ lost = FALSE

Look ==
    /\ shown /\ told' = app /\ toldRun' = run
    /\ UNCHANGED <<server, wait, from, trouble, shown, presses, did, other, lost, unread>>
Starts ==
    /\ app \in {"none", "over"} /\ run < 2
    /\ app' = "starting" /\ run' = run + 1
    /\ UNCHANGED <<seen, wait, from, trouble, shown, presses, did, other, lost, unread>>
Changes ==
    /\ app \in {"starting", "answering"} /\ app' \in {"answering", "over"}
    /\ UNCHANGED <<run, seen, wait, from, trouble, shown, presses, did, other, lost, unread>>

Asks == did' = More /\ unread' = unread + 1 /\ wait' = "agent"

PressOpen ==
    /\ told = "answering" /\ did' = More
    /\ UNCHANGED <<server, wait, from, unread>>
PressWait ==
    /\ told = "starting" /\ ~trouble
    /\ wait' = "run" /\ from' = toldRun - 1
    /\ UNCHANGED <<server, did, unread>>
PressStart ==
    /\ told = "over" /\ ~trouble /\ run < 2
    /\ wait' = "run" /\ from' = toldRun
    /\ IF app = "over" THEN app' = "starting" /\ run' = run + 1 ELSE UNCHANGED server
    /\ UNCHANGED <<did, unread>>
PressAsk ==
    /\ told = "none" \/ (told \in {"over", "starting"} /\ trouble)
    /\ Asks /\ UNCHANGED <<server, from>>
Press ==
    /\ shown /\ wait = "none" /\ presses < 2
    /\ presses' = presses + 1 /\ trouble' = FALSE /\ other' = FALSE
    /\ PressOpen \/ PressWait \/ PressStart \/ PressAsk
    /\ UNCHANGED <<seen, shown, lost>>

OtherPage ==
    /\ shown /\ wait = "run" /\ other' = TRUE
    /\ UNCHANGED <<server, seen, wait, from, trouble, shown, presses, did, lost, unread>>
Opens ==
    /\ shown /\ wait = "run" /\ toldRun > from /\ told = "answering"
    /\ wait' = "none" /\ did' = (IF other THEN did ELSE More)
    /\ lost' = (lost \/ (other /\ did' # did))
    /\ UNCHANGED <<server, seen, from, trouble, shown, presses, other, unread>>
Fails ==
    /\ shown /\ wait = "run" /\ wait' = "none" /\ trouble' = TRUE
    /\ UNCHANGED <<server, seen, from, shown, presses, did, other, lost, unread>>
PortIsTaken ==
    /\ shown /\ wait = "run" /\ (toldRun = from \/ told = "over") /\ Asks
    /\ UNCHANGED <<server, seen, from, trouble, shown, presses, other, lost>>
TurnsOutWell ==
    /\ shown /\ trouble /\ told = "answering" /\ trouble' = FALSE
    /\ UNCHANGED <<server, seen, wait, from, shown, presses, did, other, lost, unread>>
AgentIsSilent ==
    /\ shown /\ wait = "agent" /\ wait' = "none" /\ unread' = 0
    /\ UNCHANGED <<server, seen, from, trouble, shown, presses, did, other, lost>>

Leaves ==
    /\ shown /\ shown' = FALSE /\ wait' = "none" /\ trouble' = FALSE /\ unread' = 0
    /\ UNCHANGED <<server, seen, from, presses, did, other, lost>>
Returns ==
    /\ ~shown /\ shown' = TRUE /\ told' = app /\ toldRun' = run
    /\ UNCHANGED <<server, wait, from, trouble, presses, did, other, lost, unread>>

Next ==
    \/ Look \/ Starts \/ Changes \/ Press \/ OtherPage \/ Opens \/ Fails \/ PortIsTaken
    \/ TurnsOutWell \/ AgentIsSilent \/ Leaves \/ Returns
Spec == Init /\ [][Next]_vars

OnePressOneThing == did <= presses
AsksOnce == unread <= 1
WaitsForItsPress == /\ wait # "none" => shown
                    /\ wait = "run" => did < presses
KeepsOtherPages == ~lost
AlwaysAWayOn ==
    shown /\ presses < 2 =>
        ENABLED Press \/ ENABLED Fails \/ ENABLED AgentIsSilent \/ (told = "over" /\ run = 2)
=============================================================================
