------------------------------- MODULE RunApp -------------------------------
EXTENDS Naturals

VARIABLES app, run, told, toldRun, waits, from, trouble, wrong, shown, presses, did, other, lost, mail, acted, crossed

post == <<mail, acted, crossed>>
server == <<app, run>>
seen == <<told, toldRun>>
card == <<waits, from, trouble, wrong>>
vars == <<server, seen, card, shown, presses, did, other, lost, post>>

Apps == {"none", "over", "starting", "answering", "stopping", "stuck"}
More == IF did < 3 THEN did + 1 ELSE did

TypeOK ==
    /\ app \in Apps /\ told \in Apps
    /\ run \in 0..2 /\ toldRun \in 0..2 /\ from \in 0..2 /\ wrong \in 0..2
    /\ waits \in BOOLEAN /\ trouble \in {"none", "broken", "stopping"} /\ shown \in BOOLEAN
    /\ presses \in 0..2 /\ did \in 0..3 /\ mail \in 0..2
    /\ other \in BOOLEAN /\ lost \in BOOLEAN /\ acted \in BOOLEAN /\ crossed \in BOOLEAN

Init ==
    /\ app \in {"none", "over"} /\ run = 1 /\ told = app /\ toldRun = 1
    /\ waits = FALSE /\ from = 0 /\ trouble = "none" /\ wrong = 0 /\ shown = TRUE
    /\ presses = 0 /\ did = 0 /\ mail = 0 /\ other = FALSE /\ lost = FALSE /\ acted = FALSE /\ crossed = FALSE

Look ==
    /\ shown /\ told' = app /\ toldRun' = run
    /\ UNCHANGED <<server, card, shown, presses, did, other, lost, post>>
Starts ==
    /\ app \in {"none", "over"} /\ run < 2
    /\ app' = "starting" /\ run' = run + 1
    /\ UNCHANGED <<seen, card, shown, presses, did, other, lost, post>>
Changes ==
    /\ \/ app = "starting" /\ app' \in {"answering", "over", "stopping"}
       \/ app = "answering" /\ app' \in {"over", "stopping"}
       \/ app = "stopping" /\ app' \in {"over", "stuck"}
       \/ app = "stuck" /\ app' = "over"
    /\ UNCHANGED <<run, seen, card, shown, presses, did, other, lost, post>>

Ends == waits' = FALSE /\ from' = 0 /\ other' = FALSE
Asks == did' = More /\ mail' = mail + 1

PressOpen ==
    /\ told = "answering" /\ did' = More
    /\ UNCHANGED <<server, waits, from, mail>>
PressWait ==
    /\ told = "starting" /\ trouble # "broken"
    /\ mail = 0
    /\ waits' = TRUE /\ from' = toldRun - 1
    /\ UNCHANGED <<server, did, mail>>
PressStart ==
    /\ told \in {"over", "stopping"} /\ trouble # "broken"
    /\ mail = 0
    /\ waits' = TRUE /\ from' = toldRun
    /\ IF app = "over" /\ run < 2 THEN app' = "starting" /\ run' = run + 1 ELSE UNCHANGED server
    /\ UNCHANGED <<did, mail>>
PressAsk ==
    /\ told \in {"none", "stuck"} \/ (told # "answering" /\ trouble = "broken")
    /\ mail = 0
    /\ Asks /\ UNCHANGED <<server, waits, from>>
Press ==
    /\ shown /\ ~waits /\ ~acted /\ presses < 2
    /\ presses' = presses + 1 /\ trouble' = "none" /\ wrong' = 0 /\ other' = FALSE
    /\ PressOpen \/ PressWait \/ PressStart \/ PressAsk
    /\ crossed' = (crossed \/ acted \/ (waits' /\ mail > 0))
    /\ UNCHANGED <<seen, shown, lost, acted>>

OtherPage ==
    /\ shown /\ waits /\ other' = ~other
    /\ UNCHANGED <<server, seen, card, shown, presses, did, lost, post>>
Opens ==
    /\ shown /\ waits /\ toldRun > from /\ told = "answering"
    /\ Ends /\ did' = (IF other THEN did ELSE More)
    /\ lost' = (lost \/ (other /\ did' # did))
    /\ UNCHANGED <<server, seen, trouble, wrong, shown, presses, post>>
Fails ==
    /\ shown /\ waits /\ Ends /\ trouble' = "broken" /\ wrong' = toldRun
    /\ UNCHANGED <<server, seen, shown, presses, did, lost, post>>
IsStopping ==
    /\ shown /\ waits /\ told = "stopping" /\ toldRun = from
    /\ Ends /\ trouble' = "stopping" /\ wrong' = toldRun
    /\ UNCHANGED <<server, seen, shown, presses, did, lost, post>>
PortIsTaken ==
    /\ shown /\ waits /\ (toldRun = from \/ told = "over") /\ mail = 0
    /\ Asks /\ Ends
    /\ UNCHANGED <<server, seen, trouble, wrong, shown, presses, lost, acted, crossed>>
IsOver ==
    /\ shown /\ trouble # "none"
    /\ \/ told = "answering"
       \/ toldRun # wrong
       \/ trouble = "stopping" /\ told # "stopping"
    /\ trouble' = "none" /\ wrong' = 0
    /\ UNCHANGED <<server, seen, waits, from, shown, presses, did, other, lost, post>>

ActsFromTheList ==
    /\ acted \/ told # "none"
    /\ acted' = ~acted
    /\ UNCHANGED <<server, seen, card, shown, presses, did, other, lost, mail, crossed>>

Gone == shown' = FALSE /\ Ends /\ trouble' = "none" /\ wrong' = 0
Leaves ==
    /\ shown /\ Gone
    /\ UNCHANGED <<server, seen, presses, did, lost, post>>
Arrives ==
    /\ mail > 0 /\ mail' = mail - 1 /\ UNCHANGED <<acted, crossed>> /\ Gone
    /\ UNCHANGED <<server, seen, presses, did, lost>>
IsNotSent ==
    /\ mail > 0 /\ mail' = mail - 1 /\ UNCHANGED <<acted, crossed>>
    /\ UNCHANGED <<server, seen, card, shown, presses, did, other, lost>>
Returns ==
    /\ ~shown /\ shown' = TRUE /\ told' = app /\ toldRun' = run
    /\ UNCHANGED <<server, card, presses, did, other, lost, post>>

Next ==
    \/ Look \/ Starts \/ Changes \/ Press \/ OtherPage \/ Opens \/ Fails \/ IsStopping
    \/ PortIsTaken \/ IsOver \/ Leaves \/ Arrives \/ IsNotSent \/ Returns \/ ActsFromTheList
Spec == Init /\ [][~crossed /\ Next]_vars

OnePressOneThing == did <= presses
AsksOnce == mail <= 1
NothingStartsMeanwhile == ~crossed
WaitsForItsPress == waits => shown /\ presses > 0
KeepsOtherPages == ~lost
AlwaysAWayOn == shown /\ presses < 2 => ENABLED Press \/ waits \/ acted \/ mail > 0
=============================================================================
