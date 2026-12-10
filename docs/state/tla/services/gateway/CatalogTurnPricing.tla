---- MODULE CatalogTurnPricing ----
EXTENDS Naturals

CONSTANTS MaxChanges

WriteBeforeStamp == TRUE
KeepLiveFiles == TRUE

Snaps == <<
  [models |-> {"m1"}, ceiling |-> 2],
  [models |-> {"m1", "m2"}, ceiling |-> 2],
  [models |-> {"m1"}, ceiling |-> 1]
>>
Ids == 1..3
Models == {"m1", "m2"}
Configured == 0

VARIABLES mode, cur, files, tst, tm, ts, held, convFp, stranded, changes, slips

vars == <<mode, cur, files, tst, tm, ts, held, convFp, stranded, changes, slips>>

Fingerprint == Configured

Has(i) == IF mode = "in-process" THEN i <= cur ELSE i \in files

Track ==
  slips' = slips
    \cup (IF (tst = "Running" /\ tst' = "Running" /\ held # 0) => held' = held THEN {} ELSE {"held"})


Init ==
  /\ slips = {}
  /\ mode \in {"in-process", "standalone"}
  /\ cur = 1
  /\ files = {1}
  /\ tst = "Idle"
  /\ tm = "m1"
  /\ ts = 1
  /\ held = 0
  /\ convFp = Fingerprint
  /\ stranded = FALSE
  /\ changes = 0

Publish ==
  /\ cur < 3
  /\ changes < MaxChanges
  /\ changes' = changes + 1
  /\ cur' = cur + 1
  /\ UNCHANGED <<mode, files, tst, tm, ts, held, convFp, stranded>>
  /\ Track

WriteFile ==
  /\ cur \notin files
  /\ files' = files \cup {cur}
  /\ UNCHANGED <<mode, cur, tst, tm, ts, held, convFp, stranded, changes>>
  /\ Track

DropFile(i) ==
  /\ i \in files
  /\ i # cur
  /\ (~KeepLiveFiles \/ tst = "Idle" \/ ts # i)
  /\ files' = files \ {i}
  /\ UNCHANGED <<mode, cur, tst, tm, ts, held, convFp, stranded, changes>>
  /\ Track

TurnStart(m) ==
  /\ tst = "Idle"
  /\ m \in Snaps[cur].models
  /\ (~WriteBeforeStamp \/ cur \in files)
  /\ tst' = "Running" /\ tm' = m /\ ts' = cur
  /\ UNCHANGED <<mode, cur, files, held, convFp, stranded, changes>>
  /\ Track

FirstRequest ==
  /\ tst = "Running" /\ held = 0
  /\ Has(ts)
  /\ held' = ts
  /\ UNCHANGED <<mode, cur, files, tst, tm, ts, convFp, stranded, changes>>
  /\ Track

LaterRequest ==
  /\ tst = "Running" /\ held # 0
  /\ held' = held
  /\ UNCHANGED <<mode, cur, files, tst, tm, ts, convFp, stranded, changes>>
  /\ Track

TurnEnd ==
  /\ tst = "Running"
  /\ tst' = "Idle" /\ held' = 0
  /\ UNCHANGED <<mode, cur, files, tm, ts, convFp, stranded, changes>>
  /\ Track

Restore ==
  /\ tst = "Idle"
  /\ stranded' = (stranded \/ Fingerprint # convFp)
  /\ UNCHANGED <<mode, cur, files, tst, tm, ts, held, convFp, changes>>
  /\ Track

Next ==
  \/ Publish
  \/ WriteFile
  \/ \E i \in Ids : DropFile(i)
  \/ \E m \in Models : TurnStart(m)
  \/ FirstRequest
  \/ LaterRequest
  \/ TurnEnd
  \/ Restore

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ mode \in {"in-process", "standalone"}
  /\ cur \in Ids
  /\ files \subseteq Ids
  /\ tst \in {"Idle", "Running"}
  /\ tm \in Models
  /\ ts \in Ids
  /\ held \in 0..3

EgressCoversTurn ==
  (tst = "Running" /\ held # 0) => tm \in Snaps[held].models

EgressHoldsForTurn == "held" \notin slips

FingerprintIgnoresCatalog == ~stranded

StampedDigestReadable == tst = "Running" => ts \in files
====
