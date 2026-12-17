---- MODULE ProviderSignIn ----
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Accounts, MaxGen, MaxTok, Requests

None == "none"
NoOp == [phase |-> "none", auth |-> 0, initiator |-> None, seen |-> 0, left |-> 0, by |-> None, tok |-> 0]

VARIABLES store, ev, attempts, op, posted, stale
vars == <<store, ev, attempts, op, posted, stale>>

\* store is the provider's sign-in store: its generation, who is signed in,
\* and which token serial it holds. ev is a ghost count of real changes of
\* authority (a sign-in saved or a sign-out), so a write can be judged against
\* what was true when its writer looked, whatever the generation says.
Init ==
  /\ store = [gen |-> 0, who |-> None, tok |-> 0]
  /\ ev = 0
  /\ attempts = {}
  /\ op = NoOp
  /\ posted = {}
  /\ stale = FALSE

\* A device-flow sign-in reads the generation when it starts and saves only
\* if the store still has it, bumping it.
Begin(a) ==
  /\ ev < MaxGen
  /\ Cardinality(attempts) < 2
  /\ attempts' = attempts \cup {[who |-> a, start |-> store.gen, seen |-> ev]}
  /\ UNCHANGED <<store, ev, op, posted, stale>>

Finish(t) ==
  /\ t \in attempts
  /\ attempts' = attempts \ {t}
  /\ IF store.gen = t.start
       THEN /\ store' = [gen |-> store.gen + 1, who |-> t.who, tok |-> 0]
            /\ ev' = ev + 1
            /\ stale' = (stale \/ t.seen # ev)
       ELSE UNCHANGED <<store, ev, stale>>
  /\ UNCHANGED <<op, posted>>

\* Sign-out bumps the generation too; the generation outlives the secret.
SignOut ==
  /\ ev < MaxGen
  /\ store.who # None
  /\ store' = [gen |-> store.gen + 1, who |-> None, tok |-> 0]
  /\ ev' = ev + 1
  /\ UNCHANGED <<attempts, op, posted, stale>>

\* A provider operation (read the issue, then post) is pinned to the
\* generation it started under. Every request loads the store and goes ahead
\* only while that generation is current.
Start ==
  /\ op = NoOp
  /\ store.who # None
  /\ op' = [phase |-> "ready", auth |-> store.gen, initiator |-> store.who, seen |-> ev,
            left |-> Requests, by |-> None, tok |-> 0]
  /\ UNCHANGED <<store, ev, attempts, posted, stale>>

Load ==
  /\ op.phase = "ready"
  /\ IF store.gen = op.auth /\ store.who # None
       THEN op' = [op EXCEPT !.phase = "sent", !.by = store.who, !.tok = store.tok]
       ELSE op' = NoOp
  /\ UNCHANGED <<store, ev, attempts, posted, stale>>

Answer ==
  /\ op.phase = "sent"
  /\ IF op.left = 1
       THEN /\ posted' = posted \cup {[initiator |-> op.initiator, author |-> op.by]}
            /\ op' = NoOp
       ELSE /\ op' = [op EXCEPT !.phase = "ready", !.left = op.left - 1]
            /\ UNCHANGED posted
  /\ UNCHANGED <<store, ev, attempts, stale>>

Unauthorized ==
  /\ op.phase = "sent"
  /\ op' = [op EXCEPT !.phase = "refreshing"]
  /\ UNCHANGED <<store, ev, attempts, posted, stale>>

\* A refresh replaces the token only under the operation's generation. If
\* another refresh got there first, the operation carries on with that token.
Refresh ==
  /\ op.phase = "refreshing"
  /\ IF store.gen = op.auth
       THEN LET tok == IF store.tok = op.tok /\ store.tok < MaxTok THEN store.tok + 1 ELSE store.tok
            IN /\ store' = [store EXCEPT !.tok = tok]
               /\ op' = [op EXCEPT !.phase = "sent", !.by = store.who, !.tok = tok]
               /\ stale' = (stale \/ op.seen # ev)
       ELSE /\ op' = NoOp
            /\ UNCHANGED <<store, stale>>
  /\ UNCHANGED <<ev, attempts, posted>>

Next ==
  \/ \E a \in Accounts: Begin(a)
  \/ \E t \in attempts: Finish(t)
  \/ SignOut
  \/ Start
  \/ Load
  \/ Answer
  \/ Unauthorized
  \/ Refresh

Spec == Init /\ [][Next]_vars

Symmetric == Permutations(Accounts)

WrittenAsInitiator == \A p \in posted: p.author = p.initiator
NoStaleSave == ~stale
====
