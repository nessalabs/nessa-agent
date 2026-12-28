---- MODULE VaultLocks ----
EXTENDS Naturals
VARIABLES lock, bound, oldKeyWorks, sealedTo, stored, lost,
          code, seen, step, held, session
vars == <<lock, bound, oldKeyWorks, sealedTo, stored, lost,
          code, seen, step, held, session>>
vault == <<lock, bound, oldKeyWorks, sealedTo>>
keys == <<stored, lost>>
codes == <<code, seen>>
work == <<step, held>>

None == 0
Ids == 1..2

TypeOK ==
  /\ lock \in {"nofile", "long", "short"}
  /\ bound \in 0..2 /\ stored \in 0..2 /\ held \in 0..2
  /\ oldKeyWorks \in BOOLEAN
  /\ sealedTo \in 0..2 /\ code \in 0..2
  /\ lost \in BOOLEAN
  /\ seen \subseteq Ids
  /\ step \in {"idle", "read", "saved", "seal"}
  /\ session \in {"closed", "password", "recovery"}

Init ==
  /\ lock = "nofile" /\ bound = None /\ oldKeyWorks = FALSE /\ sealedTo = None
  /\ stored = None /\ lost = FALSE
  /\ code = None /\ seen = {}
  /\ step = "idle" /\ held = None
  /\ session = "closed"

Confirmed == code # None /\ code \in seen

HasCode == sealedTo # None \/ (lock = "nofile" /\ Confirmed)

Rewrite(newDataKey) == oldKeyWorks' = ~newDataKey

MakeCode ==
  /\ step = "idle" /\ (lock = "nofile" \/ session = "password")
  /\ \E c \in Ids \ seen : code' = c /\ \A d \in Ids \ seen : c <= d
  /\ UNCHANGED <<vault, keys, seen, work, session>>

ConfirmBeforeSetup ==
  /\ step = "idle" /\ lock = "nofile" /\ code # None
  /\ seen' = seen \cup {code}
  /\ UNCHANGED <<vault, keys, code, work, session>>

ConfirmInVault ==
  /\ step = "idle" /\ session = "password" /\ code # None
  /\ sealedTo' = code /\ Rewrite(TRUE)
  /\ seen' = seen \cup {code} /\ code' = None
  /\ session' \in {"password", "closed"}
  /\ UNCHANGED <<lock, bound, keys, work>>

UseThePersonsCode ==
  /\ step = "idle" /\ session = "password"
  /\ \E c \in Ids \ {sealedTo} : sealedTo' = c /\ seen' = seen \cup {c}
  /\ Rewrite(TRUE) /\ code' = None
  /\ UNCHANGED <<lock, bound, keys, work, session>>

Ask(l) ==
  /\ step = "idle" /\ (lock = "nofile" \/ session # "closed")
  /\ l = "short" => HasCode
  /\ held' = None
  /\ step' = IF l = "short" THEN "read" ELSE "seal"
  /\ UNCHANGED <<vault, keys, codes, session>>

UseStored ==
  /\ step = "read" /\ stored # None
  /\ held' = stored /\ step' = "seal"
  /\ UNCHANGED <<vault, keys, codes, session>>

SaveNew ==
  /\ step = "read" /\ stored = None
  /\ \E k \in Ids : k # bound /\ held' = k /\ stored' \in {k, None}
  /\ step' = "saved"
  /\ UNCHANGED <<vault, lost, codes, session>>

ReadBack ==
  /\ step = "saved" /\ stored = held
  /\ step' = "seal"
  /\ UNCHANGED <<vault, keys, codes, held, session>>

Seal ==
  /\ step = "seal"
  /\ lock' = (IF held = None THEN "long" ELSE "short") /\ bound' = held /\ Rewrite(TRUE)
  /\ IF lock = "nofile" /\ Confirmed
       THEN sealedTo' = code
       ELSE UNCHANGED sealedTo
  /\ session' = IF lock = "nofile" THEN "password" ELSE "closed"
  /\ code' = None
  /\ step' = "idle" /\ held' = None
  /\ lost' = (lost /\ stored # held)
  /\ UNCHANGED <<stored, seen>>

Refuse ==
  /\ step # "idle"
  /\ step' = "idle" /\ held' = None
  /\ UNCHANGED <<vault, keys, codes, session>>

Stop ==
  /\ step' = "idle" /\ held' = None
  /\ code' = None /\ session' = "closed"
  /\ UNCHANGED <<vault, keys, seen>>

StoreWiped ==
  /\ stored # None
  /\ stored' = None /\ lost' = TRUE
  /\ UNCHANGED <<vault, codes, work, session>>

OpenWithPassword ==
  /\ step = "idle" /\ session = "closed"
  /\ lock = "long" \/ (lock = "short" /\ stored = bound)
  /\ session' = "password"
  /\ UNCHANGED <<vault, keys, codes, work>>

OpenWithCode ==
  /\ step = "idle" /\ session = "closed" /\ sealedTo # None
  /\ session' = "recovery"
  /\ UNCHANGED <<vault, keys, codes, work>>

Next ==
  \/ MakeCode \/ ConfirmBeforeSetup \/ ConfirmInVault \/ UseThePersonsCode
  \/ Ask("short") \/ Ask("long") \/ UseStored \/ SaveNew \/ ReadBack \/ Seal
  \/ Refuse \/ Stop \/ StoreWiped \/ OpenWithPassword \/ OpenWithCode

Spec == Init /\ [][Next]_vars

ShortNeedsTheComputer == lock = "short" => bound # None
ShortHasARecoveryCode == lock = "short" => sealedTo # None
OnlyASeenCodeOpens == sealedTo # None => sealedTo \in seen
ComputerKeyIsKept == lock = "short" => (stored = bound \/ lost)
OldCopiesStayOld == ~oldKeyWorks
====
