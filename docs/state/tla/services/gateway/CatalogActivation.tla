---- MODULE CatalogActivation ----
EXTENDS Naturals

CONSTANTS MaxChanges, None

Schemas == {1, 2}

Bundle(r, k, s, sc) == [rev |-> r, key |-> k, sig |-> s, schema |-> sc]

Outcomes == {
  Bundle(3, "K1", "ok", 1),
  Bundle(2, "K1", "ok", 1),
  Bundle(1, "K1", "ok", 1),
  Bundle(3, "K1", "bad", 1),
  Bundle(3, "K1", "ok", 2),
  Bundle(2, "K1", "ok", 2),
  Bundle(3, "K2", "ok", 2)
}

Builds == {
  [bundled |-> 1, trusted |-> {"K1"}, reads |-> 1],
  [bundled |-> 2, trusted |-> {"K1"}, reads |-> 2],
  [bundled |-> 2, trusted |-> {"K2"}, reads |-> 2]
}

VARIABLES build, cache, watermark, stateOk, remoteOff, up, active,
          lastActive, sameBuild, changes, storedMax, refusedGood, slips

vars == <<build, cache, watermark, stateOk, remoteOff, up, active,
          lastActive, sameBuild, changes, storedMax, refusedGood, slips>>

Max(a, b) == IF a >= b THEN a ELSE b

Trusted(b, c) == c # None /\ c.key \in b.trusted

BestRev(b, c) == IF Trusted(b, c) /\ c.rev > b.bundled THEN c.rev ELSE b.bundled

Effective == IF remoteOff THEN build.bundled ELSE BestRev(build, cache[build.reads])

Accepts(o) ==
  /\ o.sig = "ok"
  /\ o.key \in build.trusted
  /\ o.rev > Max(watermark[o.schema], build.bundled)

GoodNewer(o) ==
  /\ o.sig = "ok"
  /\ o.key \in build.trusted
  /\ o.rev > Max(storedMax[o.schema], build.bundled)

Track ==
  slips' = slips
    \cup (IF \A s \in Schemas : watermark'[s] >= watermark[s] THEN {} ELSE {"watermark"})
    \cup (IF (up /\ up') => active' >= active THEN {} ELSE {"whileUp"})
    \cup (IF (~up /\ up' /\ sameBuild /\ stateOk) => active' >= lastActive THEN {} ELSE {"restart"})


Init ==
  /\ slips = {}
  /\ build = [bundled |-> 2, trusted |-> {"K1"}, reads |-> 2]
  /\ cache = [s \in Schemas |-> None]
  /\ watermark = [s \in Schemas |-> 0]
  /\ stateOk = TRUE
  /\ remoteOff = FALSE
  /\ up = TRUE
  /\ active = 2
  /\ lastActive = 2
  /\ sameBuild = TRUE
  /\ changes = 0
  /\ storedMax = [s \in Schemas |-> 0]
  /\ refusedGood = FALSE

Fetch(o) ==
  /\ up /\ stateOk /\ ~remoteOff
  /\ o.schema = build.reads
  /\ changes < MaxChanges
  /\ changes' = changes + 1
  /\ IF Accepts(o)
       THEN /\ cache' = [cache EXCEPT ![o.schema] = o]
            /\ watermark' = [watermark EXCEPT ![o.schema] = o.rev]
            /\ storedMax' = [storedMax EXCEPT ![o.schema] = Max(@, o.rev)]
            /\ UNCHANGED refusedGood
       ELSE /\ refusedGood' = (refusedGood \/ GoodNewer(o))
            /\ UNCHANGED <<cache, watermark, storedMax>>
  /\ UNCHANGED <<build, stateOk, remoteOff, up, active, lastActive, sameBuild>>
  /\ Track

Activate ==
  /\ up
  /\ active # Effective
  /\ active' = Effective
  /\ lastActive' = Effective
  /\ UNCHANGED <<build, cache, watermark, stateOk, remoteOff, up, sameBuild, changes, storedMax, refusedGood>>
  /\ Track

Corrupt ==
  /\ stateOk
  /\ changes < MaxChanges
  /\ changes' = changes + 1
  /\ stateOk' = FALSE
  /\ UNCHANGED <<build, cache, watermark, remoteOff, up, active, lastActive, sameBuild, storedMax, refusedGood>>
  /\ Track

Repair ==
  /\ ~stateOk
  /\ changes < MaxChanges
  /\ changes' = changes + 1
  /\ stateOk' = TRUE
  /\ UNCHANGED <<build, cache, watermark, remoteOff, up, active, lastActive, sameBuild, storedMax, refusedGood>>
  /\ Track

Crash ==
  /\ up
  /\ changes < MaxChanges
  /\ changes' = changes + 1
  /\ up' = FALSE
  /\ active' = None
  /\ UNCHANGED <<build, cache, watermark, stateOk, remoteOff, lastActive, sameBuild, storedMax, refusedGood>>
  /\ Track

AppUpdate(b) ==
  /\ ~up
  /\ changes < MaxChanges
  /\ b # build
  /\ changes' = changes + 1
  /\ build' = b
  /\ sameBuild' = FALSE
  /\ UNCHANGED <<cache, watermark, stateOk, remoteOff, up, active, lastActive, storedMax, refusedGood>>
  /\ Track

Start ==
  /\ ~up
  /\ IF stateOk
       THEN LET c == IF Trusted(build, cache[build.reads]) THEN cache[build.reads] ELSE None
            IN /\ cache' = [cache EXCEPT ![build.reads] = c]
               /\ remoteOff' = FALSE
               /\ active' = BestRev(build, c)
               /\ lastActive' = BestRev(build, c)
               /\ UNCHANGED <<watermark, stateOk>>
       ELSE /\ remoteOff' = TRUE
            /\ active' = build.bundled
            /\ lastActive' = build.bundled
            /\ UNCHANGED <<cache, watermark, stateOk>>
  /\ up' = TRUE
  /\ sameBuild' = TRUE
  /\ UNCHANGED <<build, changes, storedMax, refusedGood>>
  /\ Track

Next ==
  \/ \E o \in Outcomes : Fetch(o)
  \/ Activate
  \/ Corrupt
  \/ Repair
  \/ Crash
  \/ \E b \in Builds : AppUpdate(b)
  \/ Start

Spec == Init /\ [][Next]_vars /\ WF_vars(Activate) /\ WF_vars(Start)

TypeOK ==
  /\ build \in Builds
  /\ \A s \in Schemas : cache[s] \in Outcomes \cup {None}
  /\ \A s \in Schemas : watermark[s] \in 0..3
  /\ stateOk \in BOOLEAN
  /\ remoteOff \in BOOLEAN
  /\ up \in BOOLEAN
  /\ active \in 1..3 \cup {None}
  /\ changes \in 0..MaxChanges

CacheOnlyGood ==
  \A s \in Schemas : cache[s] # None => cache[s].sig = "ok" /\ cache[s].schema = s

CacheTrustedWhenUp ==
  up /\ ~remoteOff /\ cache[build.reads] # None => cache[build.reads].key \in build.trusted

WatermarkCoversCache ==
  \A s \in Schemas : cache[s] # None => watermark[s] >= cache[s].rev

UnreadableStateServesBaseline ==
  up /\ remoteOff => active = build.bundled

OwnSchemaNeverStuck == ~refusedGood

WatermarkNeverDecreases == "watermark" \notin slips

ActiveNeverDecreasesWhileUp == "whileUp" \notin slips

ActiveNeverDecreasesAcrossRestart == "restart" \notin slips

ActiveConverges == <>[](up /\ active = Effective)
====
