------------------------ MODULE HostRuntimeResolution ------------------------
\* One agent's runtime on one gateway (contract C1, C2, C7).
\* Candidates, in the order HostRuntimes prefers them: the pin "P" (only while
\* a pin is stored), "A" found only on the captured login-shell PATH, and "B"
\* a catalog fallback path that is always looked at. The process PATH sits
\* between A and B in the product; it is always visible like B and its rank
\* is a unit check. Two facts are kept apart: which program is found (the
\* status) and whether the launch environment of the current capture is
\* ready (envCur). Every input bumps the agent's generation: a capture that
\* lands, a catalog snapshot publish, a pin change, a Re-check, an external
\* re-probe. A bump makes every answer still in flight stale, which is what
\* comparing a stamped generation with the current one does in the product.
\* Captures are single flight: a Re-check kills the running capture.
\* Launch and Readiness are the two consumers of the launch environment.
EXTENDS Naturals, FiniteSets
CONSTANTS MaxChanges
Cand == {"P", "A", "B"}
Versions == 0..2
U == 9
NoProbe == U
Min(s) == IF s = 1 THEN 1 ELSE 2

\* Implementation choices, mutated by the negative controls.
Preference == <<"P", "A", "B">>
KillOnRecheck == TRUE

VARIABLES caps, capture, seenA, shellHasA, envCur, pinned, snap, ver,
          known, probe, fdirty, pdirty, changes, usedNoEnv, admittedProv
vars == <<caps, capture, seenA, shellHasA, envCur, pinned, snap, ver,
          known, probe, fdirty, pdirty, changes, usedNoEnv, admittedProv>>

Visible(c) == CASE c = "P" -> pinned
               [] c = "A" -> capture = "done" /\ seenA
               [] OTHER   -> TRUE
VisibleSet == {c \in Cand : Visible(c)}
Present(c) == known[c] \in {1, 2}
Ok(c) == Present(c) /\ known[c] >= Min(snap)
FirstOf(order) ==
  LET idx == {i \in 1..3 : Visible(order[i]) /\ Present(order[i])}
  IN IF idx = {} THEN "none" ELSE order[CHOOSE i \in idx : \A j \in idx : i <= j]
Active == FirstOf(Preference)
Unsettled == capture = "inflight" \/ \E c \in VisibleSet : known[c] = U
Status ==
  IF Unsettled THEN (IF Active /= "none" /\ Ok(Active) THEN "Ready" ELSE "Resolving")
  ELSE IF Active = "none" THEN (IF capture = "failed" THEN "Unresolved" ELSE "Missing")
  ELSE IF Ok(Active) THEN "Ready"
  ELSE IF \E c \in VisibleSet \ {Active} : Ok(c) /\ known[c] > known[Active] THEN "Shadowed"
  ELSE "Outdated"
Provisional == Status = "Ready" /\ Unsettled

\* A generation bump drops every answer still in flight: when it lands its
\* stamp is older than the current generation.
DropStale == TRUE
Bump == IF DropStale THEN probe' = [c \in Cand |-> NoProbe] ELSE UNCHANGED probe

Init ==
  /\ shellHasA \in BOOLEAN
  /\ caps = {[a |-> shellHasA, cur |-> TRUE]}
  /\ capture = "inflight" /\ seenA = FALSE /\ envCur = FALSE
  /\ pinned = FALSE /\ snap = 1
  /\ ver \in [Cand -> Versions] /\ ver["P"] = 2 /\ ver["B"] /= 1
  /\ known = [c \in Cand |-> U] /\ probe = [c \in Cand |-> NoProbe]
  /\ fdirty = FALSE /\ pdirty = FALSE /\ changes = 0
  /\ usedNoEnv = FALSE /\ admittedProv = FALSE

Recheck ==
  /\ fdirty \/ pdirty
  /\ caps' = IF KillOnRecheck
               THEN {[a |-> shellHasA, cur |-> TRUE]}
               ELSE {[k EXCEPT !.cur = FALSE] : k \in caps} \cup {[a |-> shellHasA, cur |-> TRUE]}
  /\ capture' = "inflight" /\ seenA' = FALSE /\ envCur' = FALSE
  /\ known' = [c \in Cand |-> U] /\ Bump
  /\ fdirty' = FALSE /\ pdirty' = FALSE
  /\ UNCHANGED <<shellHasA, pinned, snap, ver, changes, usedNoEnv, admittedProv>>
ExternalReprobe ==
  /\ fdirty
  /\ known' = [c \in Cand |-> U] /\ Bump /\ fdirty' = FALSE
  /\ UNCHANGED <<caps, capture, seenA, shellHasA, envCur, pinned, snap, ver, pdirty, changes, usedNoEnv, admittedProv>>
CaptureFinish(k) ==
  /\ k \in caps
  /\ caps' = caps \ {k}
  /\ IF k.cur
       THEN /\ \/ capture' = "done" /\ seenA' = k.a
               \/ capture' = "failed" /\ seenA' = FALSE
            /\ envCur' = TRUE /\ Bump
       ELSE UNCHANGED <<capture, seenA, envCur, probe>>
  /\ UNCHANGED <<shellHasA, pinned, snap, ver, known, fdirty, pdirty, changes, usedNoEnv, admittedProv>>
Publish ==
  /\ changes < MaxChanges /\ snap = 1
  /\ snap' = 2 /\ changes' = changes + 1 /\ Bump
  /\ UNCHANGED <<caps, capture, seenA, shellHasA, envCur, pinned, ver, known, fdirty, pdirty, usedNoEnv, admittedProv>>
SetPin ==
  /\ changes < MaxChanges /\ ~pinned
  /\ pinned' = TRUE /\ changes' = changes + 1 /\ Bump
  /\ known' = [known EXCEPT !["P"] = U]
  /\ UNCHANGED <<caps, capture, seenA, shellHasA, envCur, snap, ver, fdirty, pdirty, usedNoEnv, admittedProv>>
ProbeStart(c) ==
  /\ Visible(c) /\ known[c] = U /\ probe[c] = NoProbe
  /\ probe' = [probe EXCEPT ![c] = ver[c]]
  /\ UNCHANGED <<caps, capture, seenA, shellHasA, envCur, pinned, snap, ver, known, fdirty, pdirty, changes, usedNoEnv, admittedProv>>
ProbeFinish(c) ==
  /\ probe[c] /= NoProbe
  /\ probe' = [probe EXCEPT ![c] = NoProbe]
  /\ known' = [known EXCEPT ![c] = probe[c]]
  /\ UNCHANGED <<caps, capture, seenA, shellHasA, envCur, pinned, snap, ver, fdirty, pdirty, changes, usedNoEnv, admittedProv>>
FileChange(c) ==
  /\ changes < MaxChanges /\ c /= "P"
  /\ \E v \in Versions \ {ver[c]} : (c = "B" => v /= 1) /\ ver' = [ver EXCEPT ![c] = v]
  /\ changes' = changes + 1 /\ fdirty' = TRUE
  /\ UNCHANGED <<caps, capture, seenA, shellHasA, envCur, pinned, snap, known, probe, pdirty, usedNoEnv, admittedProv>>
ProfileEdit ==
  /\ changes < MaxChanges
  /\ shellHasA' = ~shellHasA
  /\ changes' = changes + 1 /\ pdirty' = TRUE
  /\ UNCHANGED <<caps, capture, seenA, envCur, pinned, snap, ver, known, probe, fdirty, usedNoEnv, admittedProv>>
\* A conversation start admitted by HostRuntimes, and a readiness answer
\* (auth status) run under the launch environment.
Launch ==
  /\ Status = "Ready" /\ ~Provisional /\ envCur
  /\ usedNoEnv' = (usedNoEnv \/ ~envCur) /\ admittedProv' = (admittedProv \/ Provisional)
  /\ UNCHANGED <<caps, capture, seenA, shellHasA, envCur, pinned, snap, ver, known, probe, fdirty, pdirty, changes>>
Readiness ==
  /\ Active /= "none" /\ envCur
  /\ usedNoEnv' = (usedNoEnv \/ ~envCur)
  /\ UNCHANGED <<caps, capture, seenA, shellHasA, envCur, pinned, snap, ver, known, probe, fdirty, pdirty, changes, admittedProv>>

Next ==
  \/ Recheck \/ ExternalReprobe \/ ProfileEdit \/ Publish \/ SetPin
  \/ \E k \in caps : CaptureFinish(k)
  \/ \E c \in Cand : ProbeStart(c) \/ ProbeFinish(c) \/ FileChange(c)
  \/ Launch \/ Readiness
Fairness ==
  /\ WF_vars(Recheck)
  /\ WF_vars(\E k \in caps : CaptureFinish(k))
  /\ \A c \in Cand : WF_vars(ProbeStart(c)) /\ WF_vars(ProbeFinish(c))
Spec == Init /\ [][Next]_vars /\ Fairness

\* Rules. ContractOrder is contract C1, written independently of Preference.
ContractOrder == <<"P", "A", "B">>
TypeOK ==
  /\ capture \in {"inflight", "done", "failed"}
  /\ known \in [Cand -> Versions \cup {U}]
  /\ snap \in 1..2
  /\ Status \in {"Resolving", "Ready", "Missing", "Unresolved", "Outdated", "Shadowed"}
SingleFlight == Cardinality(caps) <= 1
NoMissingWhileCapturing ==
  Status \in {"Missing", "Unresolved"} =>
    /\ capture /= "inflight" /\ \A c \in VisibleSet : known[c] = 0
KnownTruthful == ~fdirty => \A c \in Cand : known[c] = U \/ known[c] = ver[c]
CaptureTruthful == (~pdirty /\ capture = "done") => seenA = shellHasA
ShadowedOnlyWithNewer ==
  Status = "Shadowed" =>
    /\ Active /= "none" /\ ~Ok(Active)
    /\ \E c \in VisibleSet \ {Active} : Ok(c) /\ known[c] > known[Active]
ReadyInBand == Status = "Ready" => Ok(Active)
OrderFollowsContract == ~Unsettled => Active = FirstOf(ContractOrder)
LaunchHasCapturedEnv == ~usedNoEnv
ProvisionalNeverAdmits == ~admittedProv
Settled ==
  /\ ~fdirty /\ ~pdirty /\ capture /= "inflight"
  /\ \A c \in Cand : probe[c] = NoProbe
  /\ \A c \in VisibleSet : known[c] = ver[c]
Converges == <>[]Settled
=============================================================================
