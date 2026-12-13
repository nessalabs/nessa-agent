---- MODULE BrowserCookieHelper ----
\* One cookie helper for one listed host, seen from the browser host.
\* Two surfaces (a tab and a pop-up) can be on the listed host or another.
\* The helper desk owns the run, the waiting set and the cache state.
\* A helper process returns ok or fail at any time; a config change makes
\* every run in flight stale. Navigation is never refused here.
\* The flags below are the probes' seams. Each is TRUE here.
EXTENDS Naturals, FiniteSets

CONSTANTS Surfaces, MaxRun, MaxGen

VARIABLES state, run, issued, flying, genOf, gen, waiting, on, cookie,
          reloads, staleApplied, badReload, failCookie, unsetReload

vars == <<state, run, issued, flying, genOf, gen, waiting, on, cookie,
          reloads, staleApplied, badReload, failCookie, unsetReload>>

DropsStale == TRUE
ReloadsOnHostOnly == TRUE
ClearsWaiting == TRUE
OneRunAtATime == TRUE
FailLeavesCookieOut == TRUE
SetsBeforeReload == TRUE

States == {"cold", "running", "fresh", "failed"}
Runs == 0..MaxRun
Places == {"listed", "other"}

TypeOK ==
  /\ state \in States /\ run \in Runs /\ issued \in Runs
  /\ flying \subseteq 1..MaxRun /\ genOf \in [1..MaxRun -> 0..MaxGen]
  /\ gen \in 0..MaxGen /\ waiting \subseteq Surfaces
  /\ on \in [Surfaces -> Places] /\ cookie \in Runs
  /\ reloads \in [Surfaces -> 0..2]
  /\ staleApplied \in BOOLEAN /\ badReload \in BOOLEAN
  /\ failCookie \in BOOLEAN /\ unsetReload \in BOOLEAN

Init ==
  /\ state = "cold" /\ run = 0 /\ issued = 0 /\ flying = {}
  /\ genOf = [r \in 1..MaxRun |-> 0] /\ gen = 0 /\ waiting = {}
  /\ on = [s \in Surfaces |-> "other"] /\ cookie = 0
  /\ reloads = [s \in Surfaces |-> 0]
  /\ staleApplied = FALSE /\ badReload = FALSE
  /\ failCookie = FALSE /\ unsetReload = FALSE

Flags == <<staleApplied, badReload, failCookie, unsetReload>>

Start(s) ==
  /\ issued < MaxRun
  /\ state = "running" => ~OneRunAtATime
  /\ state' = "running" /\ run' = issued + 1 /\ issued' = issued + 1
  /\ flying' = flying \cup {issued + 1}
  /\ genOf' = [genOf EXCEPT ![issued + 1] = gen]
  /\ waiting' = (IF state = "running" \/ ~ClearsWaiting THEN waiting ELSE {}) \cup {s}

NavigateListed(s) ==
  /\ on' = [on EXCEPT ![s] = "listed"]
  /\ reloads' = [reloads EXCEPT ![s] = 0]
  /\ \/ /\ state \in {"cold"} \/ (state = "running" /\ ~OneRunAtATime)
        /\ Start(s)
        /\ UNCHANGED <<gen, cookie, Flags>>
     \/ /\ state = "running"
        /\ waiting' = waiting \cup {s}
        /\ UNCHANGED <<state, run, issued, flying, genOf, gen, cookie, Flags>>
     \/ /\ state \in {"fresh", "failed"}
        /\ UNCHANGED <<state, run, issued, flying, genOf, gen, waiting, cookie, Flags>>

NavigateOther(s) ==
  /\ on' = [on EXCEPT ![s] = "other"]
  /\ reloads' = [reloads EXCEPT ![s] = 0]
  /\ UNCHANGED <<state, run, issued, flying, genOf, gen, waiting, cookie, Flags>>

Accepted(r) == (state = "running" /\ r = run /\ genOf[r] = gen) \/ ~DropsStale

Reloaded(set) ==
  {s \in set : on[s] = "listed" \/ ~ReloadsOnHostOnly}

Ok(r) ==
  /\ r \in flying
  /\ flying' = flying \ {r}
  /\ IF Accepted(r)
       THEN LET targets == Reloaded(waiting)
                set == IF SetsBeforeReload THEN r ELSE cookie
            IN /\ cookie' = set
               /\ state' = "fresh"
               /\ waiting' = IF ClearsWaiting THEN {} ELSE waiting
               /\ reloads' = [s \in Surfaces |->
                               IF s \in targets THEN reloads[s] + 1 ELSE reloads[s]]
               /\ staleApplied' = (staleApplied \/ ~(state = "running" /\ r = run /\ genOf[r] = gen))
               /\ badReload' = (badReload \/ \E s \in targets : on[s] # "listed")
               /\ unsetReload' = (unsetReload \/ (targets # {} /\ set # r))
               /\ UNCHANGED <<run, issued, genOf, gen, on, failCookie>>
       ELSE UNCHANGED <<state, run, issued, genOf, gen, waiting, on, cookie, reloads, Flags>>

Fail(r) ==
  /\ r \in flying
  /\ flying' = flying \ {r}
  /\ IF Accepted(r)
       THEN /\ state' = "failed" /\ waiting' = {}
            /\ cookie' = IF FailLeavesCookieOut THEN cookie ELSE r
            /\ failCookie' = (failCookie \/ ~FailLeavesCookieOut)
            /\ staleApplied' = (staleApplied \/ ~(state = "running" /\ r = run /\ genOf[r] = gen))
            /\ UNCHANGED <<run, issued, genOf, gen, on, reloads, badReload, unsetReload>>
       ELSE UNCHANGED <<state, run, issued, genOf, gen, waiting, on, cookie, reloads, Flags>>

\* An ok result whose cookies the profile refused: every cookie or none is
\* set, so it ends like a failed run, with no reload.
Refused(r) == Fail(r)

Expire ==
  /\ state \in {"fresh", "failed"}
  /\ state' = "cold"
  /\ UNCHANGED <<run, issued, flying, genOf, gen, waiting, on, cookie, reloads, Flags>>

Replace ==
  /\ gen < MaxGen
  /\ gen' = gen + 1 /\ state' = "cold" /\ waiting' = {} /\ run' = 0
  /\ UNCHANGED <<issued, flying, genOf, on, cookie, reloads, Flags>>

Next ==
  \/ \E s \in Surfaces : NavigateListed(s) \/ NavigateOther(s)
  \/ \E r \in 1..MaxRun : Ok(r) \/ Fail(r) \/ Refused(r)
  \/ Expire
  \/ Replace

Spec == Init /\ [][Next]_vars

StaleDropped == ~staleApplied
ReloadOnHost == ~badReload
ReloadOnce == \A s \in Surfaces : reloads[s] <= 1
SingleRun == Cardinality({r \in flying : genOf[r] = gen}) <= 1
FailureInjectsNothing == ~failCookie
CookieBeforeReload == ~unsetReload
====
