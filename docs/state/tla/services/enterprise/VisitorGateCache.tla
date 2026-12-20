---- MODULE VisitorGateCache ---------------------------------------------------
\* Enterprise layer, ENT-4 PR 1: the gate in front of every call and push
\* frame of a visitor session caches its verdict, so a streamed frame costs
\* one comparison. The verdict is cached under the generation of the one
\* watch every fact writer raises after it writes. The gate answers a frame
\* from the cache only while the generation it was cached under is current,
\* and refreshes it otherwise. A fact changes outside any lock, and between
\* the write and the raise the cache cannot know: the rule is about frames
\* after both.
EXTENDS Integers, TLC

MaxGen == 3

\* Design choices; a negative control is one edit.
GenFirst == TRUE      \* FALSE: the gate reads the facts before the generation it caches under
WriteThenRaise == TRUE \* FALSE: a writer raises the generation before it writes
CacheByGen == TRUE    \* FALSE: the gate keeps answering from its cache after the generation moved

VARIABLES
  ok,        \* the facts support the session      owner: their writers
  gen,       \* the watch generation                owner: the watch
  writer,    \* "idle", "half": a write in progress
  writes,    \* writes left (facts go and come back)
  cacheGen,  \* generation the cached verdict was taken under, -1 for none
  cacheOk,   \* the cached verdict
  peek,      \* the gate's read in progress: {} or {[g, ok]}
  bad,       \* ghost: a frame admitted on removed facts after the change and its raise
  denied     \* ghost: a frame refused

vars == <<ok, gen, writer, writes, cacheGen, cacheOk, peek, bad, denied>>

Init ==
  /\ ok = TRUE /\ gen = 0 /\ writer = "idle" /\ writes = 2
  /\ cacheGen = -1 /\ cacheOk = FALSE /\ peek = {} /\ bad = FALSE /\ denied = FALSE

WriteBegin ==
  /\ writer = "idle" /\ writes > 0 /\ gen < MaxGen
  /\ IF WriteThenRaise THEN ok' = ~ok /\ UNCHANGED gen ELSE gen' = gen + 1 /\ UNCHANGED ok
  /\ writer' = "half" /\ writes' = writes - 1
  /\ UNCHANGED <<cacheGen, cacheOk, peek, bad, denied>>

WriteEnd ==
  /\ writer = "half"
  /\ IF WriteThenRaise THEN gen' = gen + 1 /\ UNCHANGED ok ELSE ok' = ~ok /\ UNCHANGED gen
  /\ writer' = "idle"
  /\ UNCHANGED <<writes, cacheGen, cacheOk, peek, bad, denied>>

Stale == IF CacheByGen THEN cacheGen # gen ELSE cacheGen = -1

GateBegin ==
  /\ peek = {} /\ Stale
  /\ peek' = IF GenFirst THEN {[g |-> gen, ok |-> FALSE]} ELSE {[g |-> -1, ok |-> ok]}
  /\ UNCHANGED <<ok, gen, writer, writes, cacheGen, cacheOk, bad, denied>>

Peek == CHOOSE x \in peek : TRUE

GateFinish ==
  /\ peek # {}
  /\ cacheGen' = IF GenFirst THEN Peek.g ELSE gen
  /\ cacheOk' = IF GenFirst THEN ok ELSE Peek.ok
  /\ peek' = {}
  /\ UNCHANGED <<ok, gen, writer, writes, bad, denied>>

Frame ==
  /\ peek = {} /\ ~Stale
  /\ IF cacheOk THEN bad' = (bad \/ (~ok /\ writer = "idle")) /\ UNCHANGED denied
     ELSE denied' = TRUE /\ UNCHANGED bad
  /\ UNCHANGED <<ok, gen, writer, writes, cacheGen, cacheOk, peek>>

Next == WriteBegin \/ WriteEnd \/ GateBegin \/ GateFinish \/ Frame

Spec == Init /\ [][Next]_vars

TypeOK == ok \in BOOLEAN /\ gen \in 0..MaxGen /\ writes \in 0..2

\* No frame is admitted on removed facts once their change and its raise
\* have both happened.
NoFrameAfterRaise == ~bad

\* Reachability witnesses: each is broken on purpose by a probe.
NoDenied == ~denied
NoCachedAfterChange == ~(cacheGen = gen /\ gen > 0 /\ cacheOk)

Witness == TRUE
==============================================================================
