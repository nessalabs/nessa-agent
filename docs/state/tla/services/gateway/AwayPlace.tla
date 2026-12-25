----------------------------- MODULE AwayPlace -----------------------------
VARIABLES site, thread, old, keeper, folder, ran
vars == <<site, thread, old, keeper, folder, ran>>

Init ==
  /\ site = "none"
  /\ thread = "none"
  /\ old = FALSE
  /\ keeper = "away"
  /\ folder = FALSE
  /\ ran = "nothing"

Ask ==
  /\ thread = "none" /\ keeper = "away"
  /\ thread' = "asking"
  /\ old' = FALSE
  /\ IF site = "ready"
       THEN UNCHANGED <<site, folder>>
       ELSE site' = "making" /\ folder' = FALSE
  /\ UNCHANGED <<keeper, ran>>
Make ==
  /\ thread = "asking" /\ site = "making" /\ keeper = "away"
  /\ site' = "ready" /\ folder' = TRUE /\ old' = FALSE
  /\ UNCHANGED <<thread, keeper, ran>>
Look ==
  /\ thread = "asking" /\ site = "ready"
  /\ thread' = "looked"
  /\ UNCHANGED <<site, old, keeper, folder, ran>>
Write ==
  /\ thread = "looked"
  /\ thread' = "written"
  /\ UNCHANGED <<site, old, keeper, folder, ran>>
Refused ==
  /\ thread \in {"asking", "looked"}
  /\ thread' = "none"
  /\ UNCHANGED <<site, old, keeper, folder, ran>>
Withdraw ==
  /\ thread = "none" /\ keeper = "away" /\ site \in {"making", "ready"}
  /\ site' = "none" /\ folder' = FALSE
  /\ UNCHANGED <<thread, old, keeper, ran>>
Run ==
  /\ thread = "written"
  /\ ran' = CASE site = "none" -> "here"
              [] site = "ready" /\ folder -> "there"
              [] site = "ready" /\ ~folder -> "in no folder"
              [] OTHER -> "refused"
  /\ UNCHANGED <<site, thread, old, keeper, folder>>

Late ==
  /\ ~old /\ site \in {"making", "ready"}
  /\ old' = TRUE
  /\ UNCHANGED <<site, thread, keeper, folder, ran>>
KeeperLooks ==
  /\ keeper = "away" /\ old /\ site \in {"making", "ready"} /\ thread # "written"
  /\ keeper' = "saw none"
  /\ UNCHANGED <<site, thread, old, folder, ran>>
KeeperLeaves ==
  /\ keeper = "saw none"
  /\ site' = "leaving" /\ keeper' = "away"
  /\ UNCHANGED <<thread, old, folder, ran>>
KeeperClears ==
  /\ keeper = "away" /\ site = "leaving"
  /\ folder' = FALSE
  /\ UNCHANGED <<site, thread, old, keeper, ran>>
KeeperSavesGone ==
  /\ keeper = "away" /\ site = "leaving" /\ ~folder
  /\ site' = "gone"
  /\ UNCHANGED <<thread, old, keeper, folder, ran>>

Next ==
  \/ Ask \/ Make \/ Look \/ Write \/ Refused \/ Withdraw \/ Run \/ Late
  \/ KeeperLooks \/ KeeperLeaves \/ KeeperClears \/ KeeperSavesGone
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ site \in {"none", "making", "ready", "leaving", "gone"}
  /\ thread \in {"none", "asking", "looked", "written"}
  /\ old \in BOOLEAN
  /\ keeper \in {"away", "saw none"}
  /\ folder \in BOOLEAN
  /\ ran \in {"nothing", "here", "there", "in no folder", "refused"}
NeverHere == ran # "here"
OnlyWholePlaces == ran # "in no folder"
UnusedPlaceGoes ==
  (thread = "none" /\ old /\ site \in {"making", "ready", "leaving"}) =>
    ENABLED (KeeperLooks \/ KeeperLeaves \/ KeeperClears \/ KeeperSavesGone)
=============================================================================
