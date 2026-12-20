---- MODULE BrowserCookieSet ----
\* How the browser host applies one accepted cookie helper result.
\* Pairs are the helper's (listed host, declared cookie) pairs. The store
\* maps each pair to the run whose value it holds, 0 for none. Runs come one
\* after another (the desk holds one run at a time, see BrowserCookieHelper).
\* Each accepted run writes its audit lines, sets every pair, reads them back,
\* then reloads the waiting views or deletes. No other run's apply
\* interleaves, but the store calls spin the main loop, so a view can
\* navigate in the middle of an apply. A store can keep a cookie, refuse it
\* with an error, or report success and keep nothing. Some stores delete a
\* cookie only when the value matches (WebKitGTK), and a read can fail.
\* Assumed, and checked on real stores: a store that keeps a cookie keeps it
\* under the host it was given. A store that widened one to a domain cookie
\* is outside this model; through wry such a cookie cannot be deleted. So is
\* a store that refuses the same cookie every time and cannot be read: the
\* overwrite in Cleared is taken to succeed.
\* The flags below are the probes' seams. Each is TRUE here.
EXTENDS Naturals

CONSTANTS Pairs, MaxRun

VARIABLES store, issued, applying, audited, placed, reloaded,
          on, navDuring, waits,
          setUnaudited, unconfirmedReload, missed

vars == <<store, issued, applying, audited, placed, reloaded,
          on, navDuring, waits,
          setUnaudited, unconfirmedReload, missed>>

AuditsFirst == TRUE
ReadsBack == TRUE
OverwritesBeforeDelete == TRUE
WaitsDuringApply == TRUE

Runs == 0..MaxRun

TypeOK ==
  /\ store \in [Pairs -> Runs] /\ issued \in Runs /\ applying \in Runs
  /\ audited \subseteq Pairs /\ placed \subseteq Pairs
  /\ reloaded \in Runs /\ on \in {"listed", "other"}
  /\ navDuring \in BOOLEAN /\ waits \in BOOLEAN
  /\ setUnaudited \in BOOLEAN /\ unconfirmedReload \in BOOLEAN
  /\ missed \in BOOLEAN

Init ==
  /\ store = [p \in Pairs |-> 0] /\ issued = 0 /\ applying = 0
  /\ audited = {} /\ placed = {} /\ reloaded = 0
  /\ on = "other" /\ navDuring = FALSE /\ waits = FALSE
  /\ setUnaudited = FALSE /\ unconfirmedReload = FALSE /\ missed = FALSE

Idle == applying = 0
End == applying' = 0 /\ audited' = {} /\ placed' = {}
View == <<on, navDuring, waits>>
Flags == <<setUnaudited, unconfirmedReload, missed>>

\* Delete every declared cookie. On a store that matches values, deleting a
\* cookie as built removes only a pair holding this run's value. Setting it
\* first (a set replaces any value under the same key) makes every pair hold
\* this run's value, so the delete removes every pair, with no read needed.
Cleared ==
  [p \in Pairs |-> IF OverwritesBeforeDelete \/ store[p] = applying THEN 0 ELSE store[p]]

\* The desk accepts a run's output: every declared name was printed once,
\* with a valid value. The view, if on a listed host, waited for this run.
Accept ==
  /\ Idle /\ issued < MaxRun
  /\ issued' = issued + 1 /\ applying' = issued + 1
  /\ audited' = {} /\ placed' = {}
  /\ navDuring' = FALSE /\ waits' = (on = "listed")
  /\ UNCHANGED <<store, reloaded, on, Flags>>

\* The view navigates. During an apply, a navigation to a listed host waits
\* for the apply's end, when the desk still holds the run.
NavigateListed ==
  /\ on' = "listed"
  /\ IF Idle
       THEN UNCHANGED <<navDuring, waits>>
       ELSE /\ navDuring' = TRUE
            /\ waits' = (waits \/ WaitsDuringApply)
  /\ UNCHANGED <<store, issued, applying, audited, placed, reloaded, Flags>>

NavigateOther ==
  /\ on' = "other" /\ navDuring' = FALSE /\ waits' = FALSE
  /\ UNCHANGED <<store, issued, applying, audited, placed, reloaded, Flags>>

\* One audit line, before any cookie is set.
Audit(p) ==
  /\ applying # 0 /\ placed = {} /\ p \notin audited
  /\ audited' = audited \cup {p}
  /\ UNCHANGED <<store, issued, applying, placed, reloaded, View, Flags>>

\* An audit line cannot be written. Nothing was set, so nothing is.
AuditRefused ==
  /\ applying # 0 /\ placed = {} /\ audited # Pairs
  /\ End
  /\ UNCHANGED <<store, issued, reloaded, View, Flags>>

Set(p) ==
  /\ applying # 0 /\ p \notin placed
  /\ audited = Pairs \/ ~AuditsFirst
  /\ setUnaudited' = (setUnaudited \/ audited # Pairs)
  /\ \/ \* The store keeps it.
        /\ store' = [store EXCEPT ![p] = applying]
        /\ placed' = placed \cup {p}
        /\ UNCHANGED <<applying, audited>>
     \/ \* The store reports success and keeps nothing.
        /\ placed' = placed \cup {p}
        /\ UNCHANGED <<store, applying, audited>>
     \/ \* The store refuses with an error: delete, no reload.
        /\ store' = Cleared
        /\ End
  /\ UNCHANGED <<issued, reloaded, View, unconfirmedReload, missed>>

\* Every pair was set: read them back, then reload or delete.
Confirm ==
  /\ applying # 0 /\ placed = Pairs
  /\ IF (\A p \in Pairs : store[p] = applying) \/ ~ReadsBack
       THEN /\ reloaded' = applying
            /\ unconfirmedReload' = (unconfirmedReload \/ \E p \in Pairs : store[p] # applying)
            /\ missed' = (missed \/ (on = "listed" /\ navDuring /\ ~waits))
            /\ navDuring' = FALSE /\ waits' = FALSE
            /\ End
            /\ UNCHANGED <<store, on>>
       ELSE /\ store' = Cleared
            /\ End
            /\ UNCHANGED <<reloaded, View, unconfirmedReload, missed>>
  /\ UNCHANGED <<issued, setUnaudited>>

Next ==
  \/ Accept \/ NavigateListed \/ NavigateOther
  \/ \E p \in Pairs : Audit(p) \/ Set(p)
  \/ AuditRefused \/ Confirm

Spec == Init /\ [][Next]_vars

AuditBeforeSet == ~setUnaudited
ReloadAfterEveryCookie == ~unconfirmedReload
\* A view that reached a listed host during a successful apply is reloaded
\* at its end, so it does not stay on a page loaded without the cookies.
NoViewMissed == ~missed
\* Between applies, every pair holds one run's value, or none holds any.
AllOrNone ==
  Idle => \/ \A p \in Pairs : store[p] = 0
          \/ \E r \in 1..MaxRun : \A p \in Pairs : store[p] = r
====
