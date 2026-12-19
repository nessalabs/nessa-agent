---- MODULE BrowserCookieSet ----
\* How the browser host applies one accepted cookie helper result.
\* Pairs are the helper's (listed host, declared cookie) pairs. The store
\* maps each pair to the run whose value it holds, 0 for none. Runs come one
\* after another (the desk holds one run at a time, see BrowserCookieHelper).
\* Each accepted run writes its audit lines, sets every pair, reads them back,
\* then reloads the waiting views or deletes. The host does this on the main
\* thread, so no other run's apply interleaves. A store can keep a cookie,
\* refuse it with an error, or report success and keep nothing.
\* The flags below are the probes' seams. Each is TRUE here.
EXTENDS Naturals

CONSTANTS Pairs, MaxRun

VARIABLES store, issued, applying, audited, placed, reloaded,
          setUnaudited, unconfirmedReload

vars == <<store, issued, applying, audited, placed, reloaded,
          setUnaudited, unconfirmedReload>>

AuditsFirst == TRUE
ReadsBack == TRUE
DeletesEveryPair == TRUE

Runs == 0..MaxRun

TypeOK ==
  /\ store \in [Pairs -> Runs] /\ issued \in Runs /\ applying \in Runs
  /\ audited \subseteq Pairs /\ placed \subseteq Pairs
  /\ reloaded \in Runs
  /\ setUnaudited \in BOOLEAN /\ unconfirmedReload \in BOOLEAN

Init ==
  /\ store = [p \in Pairs |-> 0] /\ issued = 0 /\ applying = 0
  /\ audited = {} /\ placed = {} /\ reloaded = 0
  /\ setUnaudited = FALSE /\ unconfirmedReload = FALSE

Idle == applying = 0
End == applying' = 0 /\ audited' = {} /\ placed' = {}

\* The desk accepts a run's output: every declared name was printed once,
\* with a valid value. A run whose output failed never gets here.
Accept ==
  /\ Idle /\ issued < MaxRun
  /\ issued' = issued + 1 /\ applying' = issued + 1
  /\ audited' = {} /\ placed' = {}
  /\ UNCHANGED <<store, reloaded, setUnaudited, unconfirmedReload>>

\* One audit line, before any cookie is set.
Audit(p) ==
  /\ applying # 0 /\ placed = {} /\ p \notin audited
  /\ audited' = audited \cup {p}
  /\ UNCHANGED <<store, issued, applying, placed, reloaded, setUnaudited, unconfirmedReload>>

\* An audit line cannot be written. Nothing was set, so nothing is.
AuditRefused ==
  /\ applying # 0 /\ placed = {} /\ audited # Pairs
  /\ End
  /\ UNCHANGED <<store, issued, reloaded, setUnaudited, unconfirmedReload>>

Set(p) ==
  /\ applying # 0 /\ p \notin placed
  /\ audited = Pairs \/ ~AuditsFirst
  /\ setUnaudited' = (setUnaudited \/ audited # Pairs)
  /\ placed' = placed \cup {p}
  /\ \/ \* The store keeps it.
        /\ store' = [store EXCEPT ![p] = applying]
        /\ UNCHANGED <<applying, audited>>
     \/ \* The store reports success and keeps nothing.
        /\ UNCHANGED <<store, applying, audited>>
     \/ \* The store refuses with an error: delete, no reload.
        /\ store' = [q \in Pairs |->
                      IF DeletesEveryPair \/ q \in placed \/ q = p THEN 0 ELSE store[q]]
        /\ applying' = 0 /\ audited' = {}
  /\ UNCHANGED <<issued, reloaded, unconfirmedReload>>

\* Every pair was set: read them back, then reload or delete.
Confirm ==
  /\ applying # 0 /\ placed = Pairs
  /\ IF (\A p \in Pairs : store[p] = applying) \/ ~ReadsBack
       THEN /\ reloaded' = applying
            /\ unconfirmedReload' = (unconfirmedReload \/ \E p \in Pairs : store[p] # applying)
            /\ End
            /\ UNCHANGED store
       ELSE /\ store' = [p \in Pairs |-> IF DeletesEveryPair \/ p \in placed THEN 0 ELSE store[p]]
            /\ End
            /\ UNCHANGED <<reloaded, unconfirmedReload>>
  /\ UNCHANGED <<issued, setUnaudited>>

Next ==
  \/ Accept
  \/ \E p \in Pairs : Audit(p) \/ Set(p)
  \/ AuditRefused \/ Confirm

Spec == Init /\ [][Next]_vars

AuditBeforeSet == ~setUnaudited
ReloadAfterEveryCookie == ~unconfirmedReload
\* Between applies, every pair holds one run's value, or none holds any.
AllOrNone ==
  Idle => \/ \A p \in Pairs : store[p] = 0
          \/ \E r \in 1..MaxRun : \A p \in Pairs : store[p] = r
====
