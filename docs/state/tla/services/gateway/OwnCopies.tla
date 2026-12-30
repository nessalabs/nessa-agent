----------------------------- MODULE OwnCopies -----------------------------
VARIABLES chat, record, kept, folder, branch, ahead, keeper, lost
vars == <<chat, record, kept, folder, branch, ahead, keeper, lost>>

Init ==
  /\ chat = "none"
  /\ record = "none"
  /\ kept = FALSE
  /\ folder = "none"
  /\ branch = FALSE
  /\ ahead = FALSE
  /\ keeper = "away"
  /\ lost = FALSE

Ask ==
  /\ chat = "none" /\ record = "none" /\ ~kept /\ folder = "none" /\ ~branch
  /\ chat' = "making" /\ record' = "making"
  /\ UNCHANGED <<kept, folder, branch, ahead, keeper, lost>>
MakeFolder ==
  /\ chat = "making" /\ record = "making" /\ folder = "none"
  /\ folder' = "clean" /\ branch' = TRUE
  /\ UNCHANGED <<kept, chat, record, ahead, keeper, lost>>
SaveMade ==
  /\ chat = "making" /\ record = "making" /\ folder = "clean"
  /\ record' = "made"
  /\ UNCHANGED <<kept, chat, folder, branch, ahead, keeper, lost>>
Open ==
  /\ chat = "making" /\ record = "made"
  /\ chat' = "open"
  /\ UNCHANGED <<kept, record, folder, branch, ahead, keeper, lost>>
GiveUp ==
  /\ chat = "making"
  /\ chat' = "none"
  /\ UNCHANGED <<kept, record, folder, branch, ahead, keeper, lost>>
Delete ==
  /\ chat = "open"
  /\ chat' = "deleted"
  /\ UNCHANGED <<kept, record, folder, branch, ahead, keeper, lost>>
ChatsAreReset ==
  /\ chat \in {"open", "deleted"}
  /\ chat' = "none"
  /\ UNCHANGED <<kept, record, folder, branch, ahead, keeper, lost>>

Write ==
  /\ (record = "made" \/ kept) /\ folder # "none"
  /\ folder' = "work"
  /\ UNCHANGED <<kept, chat, record, branch, ahead, keeper, lost>>
Commit ==
  /\ (record = "made" \/ kept) /\ folder = "work"
  /\ folder' = "clean" /\ ahead' = TRUE
  /\ UNCHANGED <<kept, chat, record, branch, keeper, lost>>
PersonRemoves ==
  /\ record = "made" \/ kept
  /\ folder' = "none"
  /\ UNCHANGED <<kept, chat, record, branch, ahead, keeper, lost>>

UndoHalfMade ==
  /\ chat = "none" /\ record = "making"
  /\ folder' = "none" /\ branch' = FALSE /\ record' = "none"
  /\ lost' = (lost \/ folder = "work" \/ ahead)
  /\ UNCHANGED <<kept, chat, ahead, keeper>>
KeeperLooks ==
  /\ keeper = "away" /\ chat \in {"none", "deleted"} /\ record = "made"
  /\ IF folder = "work" \/ kept
       THEN kept' = TRUE /\ keeper' = "kept it"
       ELSE keeper' = "saw it saved" /\ UNCHANGED kept
  /\ UNCHANGED <<chat, record, folder, branch, ahead, lost>>
KeeperLetsGo ==
  /\ keeper = "kept it"
  /\ record' = "none" /\ keeper' = "away"
  /\ UNCHANGED <<kept, chat, folder, branch, ahead, lost>>
KeeperRemoves ==
  /\ keeper = "saw it saved"
  /\ IF folder = "work"
       THEN keeper' = "away" /\ UNCHANGED <<kept, folder, lost>>
       ELSE keeper' = "removed it" /\ folder' = "none" /\ lost' = (lost \/ folder = "work")
  /\ UNCHANGED <<kept, chat, record, branch, ahead>>
KeeperEnds ==
  /\ keeper = "removed it"
  /\ IF chat = "none" /\ ~ahead
       THEN branch' = FALSE /\ lost' = (lost \/ ahead)
       ELSE UNCHANGED <<kept, branch, lost>>
  /\ record' = "none" /\ keeper' = "away"
  /\ UNCHANGED <<kept, chat, folder, ahead>>
KeeperForgets ==
  /\ keeper = "away" /\ record = "none" /\ kept /\ folder = "none"
  /\ kept' = FALSE
  /\ UNCHANGED <<chat, record, folder, branch, ahead, keeper, lost>>
Restart ==
  /\ keeper # "away"
  /\ keeper' = "away"
  /\ UNCHANGED <<kept, chat, record, folder, branch, ahead, lost>>

Next ==
  \/ Ask \/ MakeFolder \/ SaveMade \/ Open \/ GiveUp \/ Delete \/ ChatsAreReset
  \/ Write \/ Commit \/ PersonRemoves
  \/ UndoHalfMade \/ KeeperLooks \/ KeeperLetsGo \/ KeeperRemoves \/ KeeperEnds
  \/ KeeperForgets
  \/ Restart
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ chat \in {"none", "making", "open", "deleted"}
  /\ record \in {"none", "making", "made"} /\ kept \in BOOLEAN
  /\ folder \in {"none", "clean", "work"}
  /\ branch \in BOOLEAN /\ ahead \in BOOLEAN /\ lost \in BOOLEAN
  /\ keeper \in {"away", "kept it", "saw it saved", "removed it"}
NothingLost == ~lost
KeptStays == kept => keeper \notin {"saw it saved", "removed it"}
NeverForgotten == folder # "none" => (record # "none" \/ kept)
UnusedCopyGoes ==
  (chat \in {"none", "deleted"} /\ record \in {"making", "made"}) =>
    ENABLED (UndoHalfMade \/ KeeperLooks \/ KeeperLetsGo \/ KeeperRemoves \/ KeeperEnds)
=============================================================================
