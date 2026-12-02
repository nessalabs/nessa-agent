---- MODULE IssueLinkedWork ----
\* The gateway's read of one issue's linked GitHub work. GitHub owns the
\* facts. The gateway holds one in-memory read per issue, made by one fetch
\* at a time within the sign-in generation that made it, and tells open
\* sheets when a fetch read something new. A webhook for a bound repository
\* (pull_request, check_run, check_suite, workflow_run, pull_request_review)
\* is only a speed-up: it marks the held read stale and tells open sheets,
\* and reads nothing itself. The held read depends on every repository it
\* names: the issue's links and the pull requests and issues it found there.
\* A fetch takes the webhook count when it starts; if a webhook came while it
\* ran, what it read is held but not fresh, and the ask that waited on the
\* fetch is answered not fresh too. The sheet's side is GithubSheet.tla.
EXTENDS Naturals, FiniteSets

CONSTANTS MaxV, MaxReads, MaxG, MaxHooks
NoCache == [has |-> FALSE, val |-> 0, gen |-> 0, fresh |-> FALSE, mark |-> 0]

VARIABLES truth, reads, gen, connected, cache, flights, limited, startedLimited, told, notice, hooks, answered
vars == <<truth, reads, gen, connected, cache, flights, limited, startedLimited, told, notice, hooks, answered>>
NoAnswer == [fresh |-> FALSE, mark |-> 0]

Init ==
  /\ truth = 0 /\ reads = 0 /\ gen = 1 /\ connected = TRUE
  /\ cache = NoCache /\ flights = {} /\ limited = FALSE /\ startedLimited = FALSE
  /\ told = 0 /\ notice = FALSE /\ hooks = 0 /\ answered = NoAnswer

GithubMoves ==
  /\ truth < MaxV /\ truth' = truth + 1
  /\ UNCHANGED <<reads, gen, connected, cache, flights, limited, startedLimited, told, notice, hooks, answered>>

\* GitHub moves and its webhook reaches the gateway: the held read is
\* marked stale and open sheets are told. Nothing is read here.
Webhook ==
  /\ truth < MaxV /\ hooks < MaxHooks
  /\ truth' = truth + 1 /\ hooks' = hooks + 1
  /\ cache' = [cache EXCEPT !.fresh = FALSE]
  /\ notice' = (notice \/ cache.has)
  /\ answered' = [answered EXCEPT !.fresh = FALSE]
  /\ UNCHANGED <<reads, gen, connected, flights, limited, startedLimited, told>>

\* Time passes: the held read stops being fresh, or the rate limit lifts.
Expire ==
  /\ cache.fresh /\ cache' = [cache EXCEPT !.fresh = FALSE]
  /\ UNCHANGED <<truth, reads, gen, connected, flights, limited, startedLimited, told, notice, hooks, answered>>

Lift ==
  /\ limited /\ limited' = FALSE
  /\ UNCHANGED <<truth, reads, gen, connected, cache, flights, startedLimited, told, notice, hooks, answered>>

\* The sign-in ends or the vault locks: a new generation, nothing held.
Disconnect ==
  /\ connected /\ gen < MaxG
  /\ connected' = FALSE /\ gen' = gen + 1 /\ cache' = NoCache
  /\ UNCHANGED <<truth, reads, flights, limited, startedLimited, told, notice, hooks, answered>>

Reconnect ==
  /\ ~connected /\ connected' = TRUE
  /\ UNCHANGED <<truth, reads, gen, cache, flights, limited, startedLimited, told, notice, hooks, answered>>

\* An ask finds the held read stale or missing and starts the one fetch.
FetchStart ==
  /\ connected /\ flights = {} /\ ~limited /\ reads < MaxReads
  /\ ~cache.fresh
  /\ flights' = flights \cup {[gen |-> gen, n |-> reads + 1, mark |-> hooks]}
  /\ reads' = reads + 1
  /\ startedLimited' = (startedLimited \/ limited)
  /\ UNCHANGED <<truth, gen, connected, cache, limited, told, notice, hooks, answered>>

\* GitHub answers. A fetch from a generation that is gone is dropped. A
\* read that differs from what open sheets were told raises a notice.
FetchDone(f) ==
  /\ f \in flights /\ flights' = flights \ {f}
  /\ IF f.gen = gen /\ connected
     THEN /\ cache' = [has |-> TRUE, val |-> truth, gen |-> gen,
                         fresh |-> f.mark = hooks, mark |-> f.mark]
          /\ notice' = (notice \/ truth # told)
          /\ answered' = [fresh |-> cache'.fresh, mark |-> f.mark]
     ELSE UNCHANGED <<cache, notice, answered>>
  /\ UNCHANGED <<truth, reads, gen, connected, limited, startedLimited, told, hooks>>

FetchLimited(f) ==
  /\ f \in flights /\ flights' = flights \ {f} /\ limited' = TRUE
  /\ UNCHANGED <<truth, reads, gen, connected, cache, startedLimited, told, notice, hooks, answered>>

FetchFailed(f) ==
  /\ f \in flights /\ flights' = flights \ {f}
  /\ UNCHANGED <<truth, reads, gen, connected, cache, limited, startedLimited, told, notice, hooks, answered>>

\* The sheet takes the notice and reads the held read again.
Deliver ==
  /\ notice /\ cache.has
  /\ notice' = FALSE /\ told' = cache.val
  /\ UNCHANGED <<truth, reads, gen, connected, cache, flights, limited, startedLimited, hooks, answered>>

Next ==
  \/ GithubMoves \/ Webhook \/ Expire \/ Lift \/ Disconnect \/ Reconnect \/ FetchStart \/ Deliver
  \/ \E f \in flights: FetchDone(f) \/ FetchLimited(f) \/ FetchFailed(f)

Spec == Init /\ [][Next]_vars

SingleFlight == Cardinality(flights) <= 1

GenerationFence == cache.has => (cache.gen = gen /\ connected)

BudgetRespected == ~startedLimited

NoLostInvalidation == (cache.has /\ cache.val # told) => notice

\* A held read taken before the last webhook is never fresh.
WebhookHonoured == cache.fresh => cache.mark = hooks

\* The ask that waited on a fetch is never told fresh past a webhook.
AnswerHonoursWebhook == answered.fresh => answered.mark = hooks
====
