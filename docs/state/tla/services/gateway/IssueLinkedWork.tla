---- MODULE IssueLinkedWork ----
\* The gateway's read of one issue's linked GitHub work. GitHub owns the
\* facts. The gateway holds one in-memory read per issue, made by one fetch
\* at a time within the sign-in generation that made it, and tells open
\* sheets when a fetch read something new. The sheet's side is
\* GithubSheet.tla.
EXTENDS Naturals, FiniteSets

CONSTANTS MaxV, MaxReads, MaxG
NoCache == [has |-> FALSE, val |-> 0, gen |-> 0, fresh |-> FALSE]

VARIABLES truth, reads, gen, connected, cache, flights, limited, startedLimited, told, notice
vars == <<truth, reads, gen, connected, cache, flights, limited, startedLimited, told, notice>>

Init ==
  /\ truth = 0 /\ reads = 0 /\ gen = 1 /\ connected = TRUE
  /\ cache = NoCache /\ flights = {} /\ limited = FALSE /\ startedLimited = FALSE
  /\ told = 0 /\ notice = FALSE

GithubMoves ==
  /\ truth < MaxV /\ truth' = truth + 1
  /\ UNCHANGED <<reads, gen, connected, cache, flights, limited, startedLimited, told, notice>>

\* Time passes: the held read stops being fresh, or the rate limit lifts.
Expire ==
  /\ cache.fresh /\ cache' = [cache EXCEPT !.fresh = FALSE]
  /\ UNCHANGED <<truth, reads, gen, connected, flights, limited, startedLimited, told, notice>>

Lift ==
  /\ limited /\ limited' = FALSE
  /\ UNCHANGED <<truth, reads, gen, connected, cache, flights, startedLimited, told, notice>>

\* The sign-in ends or the vault locks: a new generation, nothing held.
Disconnect ==
  /\ connected /\ gen < MaxG
  /\ connected' = FALSE /\ gen' = gen + 1 /\ cache' = NoCache
  /\ UNCHANGED <<truth, reads, flights, limited, startedLimited, told, notice>>

Reconnect ==
  /\ ~connected /\ connected' = TRUE
  /\ UNCHANGED <<truth, reads, gen, cache, flights, limited, startedLimited, told, notice>>

\* An ask finds the held read stale or missing and starts the one fetch.
FetchStart ==
  /\ connected /\ flights = {} /\ ~limited /\ reads < MaxReads
  /\ ~cache.fresh
  /\ flights' = flights \cup {[gen |-> gen, n |-> reads + 1]}
  /\ reads' = reads + 1
  /\ startedLimited' = (startedLimited \/ limited)
  /\ UNCHANGED <<truth, gen, connected, cache, limited, told, notice>>

\* GitHub answers. A fetch from a generation that is gone is dropped. A
\* read that differs from what open sheets were told raises a notice.
FetchDone(f) ==
  /\ f \in flights /\ flights' = flights \ {f}
  /\ IF f.gen = gen /\ connected
     THEN /\ cache' = [has |-> TRUE, val |-> truth, gen |-> gen, fresh |-> TRUE]
          /\ notice' = (notice \/ truth # told)
     ELSE UNCHANGED <<cache, notice>>
  /\ UNCHANGED <<truth, reads, gen, connected, limited, startedLimited, told>>

FetchLimited(f) ==
  /\ f \in flights /\ flights' = flights \ {f} /\ limited' = TRUE
  /\ UNCHANGED <<truth, reads, gen, connected, cache, startedLimited, told, notice>>

FetchFailed(f) ==
  /\ f \in flights /\ flights' = flights \ {f}
  /\ UNCHANGED <<truth, reads, gen, connected, cache, limited, startedLimited, told, notice>>

\* The sheet takes the notice and reads the held read again.
Deliver ==
  /\ notice /\ cache.has
  /\ notice' = FALSE /\ told' = cache.val
  /\ UNCHANGED <<truth, reads, gen, connected, cache, flights, limited, startedLimited>>

Next ==
  \/ GithubMoves \/ Expire \/ Lift \/ Disconnect \/ Reconnect \/ FetchStart \/ Deliver
  \/ \E f \in flights: FetchDone(f) \/ FetchLimited(f) \/ FetchFailed(f)

Spec == Init /\ [][Next]_vars

SingleFlight == Cardinality(flights) <= 1

GenerationFence == cache.has => (cache.gen = gen /\ connected)

BudgetRespected == ~startedLimited

NoLostInvalidation == (cache.has /\ cache.val # told) => notice
====
