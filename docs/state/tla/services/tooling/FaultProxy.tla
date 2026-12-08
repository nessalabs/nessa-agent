---- MODULE FaultProxy ----
EXTENDS Integers, Sequences
CONSTANTS MaxBytes, MaxConns

VARIABLES mode, conn, conns, sent, held, delivered, slipped

vars == <<mode, conn, conns, sent, held, delivered>>

TypeOK ==
  /\ mode \in {"open", "stalled", "dropped"}
  /\ conn \in {"none", "open", "closed"}
  /\ conns \in 0..MaxConns
  /\ sent \in 0..MaxBytes
  /\ held \in Seq(1..MaxBytes)
  /\ delivered \in Seq(1..MaxBytes)

Init ==
  /\ mode = "open"
  /\ conn = "none"
  /\ conns = 0
  /\ sent = 0 /\ held = <<>> /\ delivered = <<>>
  /\ slipped = {}

Connect ==
  /\ conn # "open"
  /\ conns < MaxConns
  /\ mode # "dropped"
  /\ conn' = "open"
  /\ conns' = conns + 1
  /\ sent' = 0 /\ held' = <<>> /\ delivered' = <<>>
  /\ UNCHANGED mode

Send ==
  /\ conn = "open"
  /\ sent < MaxBytes
  /\ sent' = sent + 1
  /\ held' = Append(held, sent + 1)
  /\ UNCHANGED <<mode, conn, conns, delivered>>

Forward ==
  /\ conn = "open"
  /\ mode = "open"
  /\ held # <<>>
  /\ held' = Tail(held)
  /\ delivered' = Append(delivered, Head(held))
  /\ UNCHANGED <<mode, conn, conns, sent>>

Stall ==
  /\ mode = "open"
  /\ mode' = "stalled"
  /\ UNCHANGED <<conn, conns, sent, held, delivered>>

Drop ==
  /\ mode # "dropped"
  /\ mode' = "dropped"
  /\ conn' = IF conn = "open" THEN "closed" ELSE conn
  /\ held' = <<>>
  /\ UNCHANGED <<conns, sent, delivered>>

Heal ==
  /\ mode # "open"
  /\ mode' = "open"
  /\ UNCHANGED <<conn, conns, sent, held, delivered>>

Close ==
  /\ conn = "open"
  /\ conn' = "closed"
  /\ held' = <<>>
  /\ UNCHANGED <<mode, conns, sent, delivered>>

Step == Connect \/ Send \/ Forward \/ Stall \/ Drop \/ Heal \/ Close

NothingWhileStalledStep == (mode = "stalled" /\ mode' = "stalled" /\ conn' = "open" /\ conns' = conns) => delivered' = delivered
NothingAfterDropStep == (conn = "closed" /\ conns' = conns) => delivered' = delivered

Slips ==
  (IF NothingWhileStalledStep THEN {} ELSE {"NothingWhileStalled"})
  \cup (IF NothingAfterDropStep THEN {} ELSE {"NothingAfterDrop"})

Next == Step /\ slipped' = slipped \cup Slips

Spec == Init /\ [][Next]_<<vars, slipped>> /\ WF_vars(Forward)

NothingWhileStalled == "NothingWhileStalled" \notin slipped
NothingAfterDrop == "NothingAfterDrop" \notin slipped
Upto(n) == [i \in 1..n |-> i]
InOrderNoLossNoDuplicate == conn = "open" => delivered \o held = Upto(sent)
DroppedRefusesConnections == mode = "dropped" => conn # "open"
HealedBytesFlow == (mode = "open" /\ conn = "open" /\ held # <<>>) => ENABLED Forward
HealDrains == [](mode = "open" /\ conn = "open" /\ held # <<>> => <>(held = <<>> \/ conn # "open" \/ mode # "open"))
====
