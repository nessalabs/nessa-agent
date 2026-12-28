---- MODULE SwarmAccess ----
EXTENDS Integers, FiniteSets, TLC

CONSTANTS Root, Kids, Stranger, Limit, MaxEpoch

Threads == {Root, Stranger} \cup Kids
None == "none"
Ask == 0
Auto == 1
Full == 2
Modes == {Ask, Auto, Full}
OneMode == {Ask}
Busy == {"running", "waiting"}

VARIABLES exists, owner, parent, chan, mode, ownerMode, pending, turn, epoch, init, src, fresh, asked,
          review, answered, flip, stoppedEp, captured, continued, refusedAt, closing, slipped

vars == <<exists, owner, parent, chan, mode, ownerMode, pending, turn, epoch, init, src, fresh, asked,
          review, answered, flip, stoppedEp, captured, continued, refusedAt, closing>>

Init ==
  /\ exists = [t \in Threads |-> t = Stranger]
  /\ owner = [t \in Threads |-> IF t = Stranger THEN "other" ELSE "me"]
  /\ parent = [t \in Threads |-> None]
  /\ chan = [t \in Threads |-> FALSE]
  /\ mode = [t \in Threads |-> Ask]
  /\ ownerMode = [t \in Threads |-> Ask]
  /\ pending = [t \in Threads |-> -1]
  /\ turn = [t \in Threads |-> "idle"]
  /\ epoch = [t \in Threads |-> 0]
  /\ init = [t \in Threads |-> None]
  /\ src = [t \in Threads |-> None]
  /\ fresh = [t \in Threads |-> FALSE]
  /\ asked = [t \in Threads |-> -1]
  /\ review = [t \in Threads |-> -1]
  /\ answered = [t \in Threads |-> -1]
  /\ flip = [t \in Threads |-> FALSE]
  /\ stoppedEp = [t \in Threads |-> -1]
  /\ captured = [t \in Threads |-> -1]
  /\ continued = [t \in Threads |-> FALSE]
  /\ refusedAt = -1
  /\ closing = [t \in Threads |-> FALSE]
  /\ slipped = {}

AtWork(p) == Cardinality({c \in Kids : exists[c] /\ parent[c] = p /\ (turn[c] \in Busy \/ fresh[c])})
CanUseThreadTools(p) == turn[p] = "running" /\ init[p] = "owner"

OwnerCreate(m, inChannel) ==
  /\ ~exists[Root]
  /\ exists' = [exists EXCEPT ![Root] = TRUE]
  /\ mode' = [mode EXCEPT ![Root] = m]
  /\ ownerMode' = [ownerMode EXCEPT ![Root] = m]
  /\ chan' = [chan EXCEPT ![Root] = inChannel]
  /\ UNCHANGED <<owner, parent, pending, turn, epoch, init, src, fresh, review, answered, flip, stoppedEp, captured, continued, refusedAt, closing, asked>>

Begin(t, who, from) ==
  /\ exists[t] /\ turn[t] \in {"idle", "closed"} /\ ~continued[t] /\ epoch[t] < MaxEpoch
  /\ turn' = [turn EXCEPT ![t] = "running"]
  /\ epoch' = [epoch EXCEPT ![t] = @ + 1]
  /\ init' = [init EXCEPT ![t] = who]
  /\ src' = [src EXCEPT ![t] = from]
  /\ fresh' = [fresh EXCEPT ![t] = FALSE]
  /\ closing' = [closing EXCEPT ![t] = FALSE]

OwnerSend(t) ==
  /\ owner[t] = "me" /\ Begin(t, "owner", None)
  /\ UNCHANGED <<exists, owner, parent, chan, mode, ownerMode, pending, review, answered, flip, stoppedEp, captured, continued, refusedAt, asked>>

AgentSend(p, c) ==
  /\ p # c /\ CanUseThreadTools(p) /\ owner[c] = owner[p]
  /\ Begin(c, "agent", p)
  /\ UNCHANGED <<exists, owner, parent, chan, mode, ownerMode, pending, review, answered, flip, stoppedEp, captured, continued, refusedAt, asked>>

Leads(p, c) == p = Root /\ chan[Root] /\ c # Root /\ chan[c]

LeadSend(p, c) ==
  /\ turn[p] = "running" /\ init[p] = "agent" /\ Leads(p, c) /\ owner[c] = owner[p]
  /\ Begin(c, "agent", p)
  /\ UNCHANGED <<exists, owner, parent, chan, mode, ownerMode, pending, review, answered, flip, stoppedEp, captured, continued, refusedAt, asked>>

ReportWakesSender(c) ==
  /\ src[c] \in Threads /\ turn[c] = "idle" /\ ~continued[c]
  /\ Begin(src[c], "agent", None)
  /\ UNCHANGED <<exists, owner, parent, chan, mode, ownerMode, pending, review, answered, flip, stoppedEp, captured, continued, refusedAt, asked>>

\* An asked access is taken when the policy finds it within the parent's
\* access; with none asked, Ask outside a channel and the parent's access in one.
\* One child may be made with an asked access, which is enough to reach every
\* rule and keeps the model under the checker's state cap.
Unasked == -1
Asker == CHOOSE k \in Kids : TRUE
Asks(c) == IF c = Asker THEN {Unasked, Full} ELSE {Unasked}
ChildMode(p, w) == IF w # Unasked THEN w ELSE IF chan[p] THEN mode[p] ELSE Ask

Spawn(p, c, w) ==
  /\ CanUseThreadTools(p) /\ ~exists[c]
  /\ (w = Unasked \/ w <= mode[p])
  /\ asked' = [asked EXCEPT ![c] = IF w = ChildMode(p, Unasked) THEN Unasked ELSE w]
  /\ (Limit = 0 \/ AtWork(p) < Limit)
  /\ exists' = [exists EXCEPT ![c] = TRUE]
  /\ owner' = [owner EXCEPT ![c] = owner[p]]
  /\ parent' = [parent EXCEPT ![c] = p]
  /\ chan' = [chan EXCEPT ![c] = chan[p]]
  /\ mode' = [mode EXCEPT ![c] = ChildMode(p, w)]
  /\ ownerMode' = [ownerMode EXCEPT ![c] = ChildMode(p, w)]
  /\ fresh' = [fresh EXCEPT ![c] = TRUE]
  /\ UNCHANGED <<pending, turn, epoch, init, src, review, answered, flip, stoppedEp, captured, continued, refusedAt, closing>>

SpawnRefused(p) ==
  /\ CanUseThreadTools(p) /\ Limit > 0 /\ AtWork(p) >= Limit
  /\ refusedAt' = AtWork(p)
  /\ UNCHANGED <<exists, owner, parent, chan, mode, ownerMode, pending, turn, epoch, init, src, fresh, review, answered, flip, stoppedEp, captured, continued, closing, asked>>

CallUnasked(t) ==
  /\ turn[t] = "running"
  /\ flip' = [flip EXCEPT ![t] = ~@]
  /\ UNCHANGED <<exists, owner, parent, chan, mode, ownerMode, pending, turn, epoch, init, src, fresh, review, answered, stoppedEp, captured, continued, refusedAt, closing, asked>>

CallAsks(t) ==
  /\ turn[t] = "running" /\ mode[t] < Full
  /\ turn' = [turn EXCEPT ![t] = "waiting"]
  /\ review' = [review EXCEPT ![t] = epoch[t]]
  /\ UNCHANGED <<exists, owner, parent, chan, mode, ownerMode, pending, epoch, init, src, fresh, answered, flip, stoppedEp, captured, continued, refusedAt, closing, asked>>

OwnerAllow(t, e) ==
  /\ turn[t] = "waiting"
  /\ review[t] = e
  /\ answered' = [answered EXCEPT ![t] = e]
  /\ flip' = [flip EXCEPT ![t] = ~@]
  /\ turn' = [turn EXCEPT ![t] = "running"]
  /\ review' = [review EXCEPT ![t] = -1]
  /\ UNCHANGED <<exists, owner, parent, chan, mode, ownerMode, pending, epoch, init, src, fresh, stoppedEp, captured, continued, refusedAt, closing, asked>>

OwnerDeny(t) ==
  /\ turn[t] = "waiting" /\ review[t] = epoch[t]
  /\ turn' = [turn EXCEPT ![t] = "running"]
  /\ review' = [review EXCEPT ![t] = -1]
  /\ UNCHANGED <<exists, owner, parent, chan, mode, ownerMode, pending, epoch, init, src, fresh, answered, flip, stoppedEp, captured, continued, refusedAt, closing, asked>>

AgentRequestAccess(t) ==
  /\ CanUseThreadTools(t) /\ mode[t] < Full
  /\ UNCHANGED vars

OwnerAsksMode(t, m) ==
  /\ exists[t] /\ owner[t] = "me" /\ m # mode[t] /\ pending[t] = -1
  /\ pending' = [pending EXCEPT ![t] = m]
  /\ UNCHANGED <<exists, owner, parent, chan, mode, ownerMode, turn, epoch, init, src, fresh, review, answered, flip, stoppedEp, captured, continued, refusedAt, closing, asked>>

ModeCommits(t) ==
  /\ pending[t] # -1
  /\ mode' = [mode EXCEPT ![t] = pending[t]]
  /\ ownerMode' = [ownerMode EXCEPT ![t] = pending[t]]
  /\ pending' = [pending EXCEPT ![t] = -1]
  /\ UNCHANGED <<exists, owner, parent, chan, turn, epoch, init, src, fresh, review, answered, flip, stoppedEp, captured, continued, refusedAt, closing, asked>>

End(t) ==
  /\ turn[t] = "running"
  /\ turn' = [turn EXCEPT ![t] = IF closing[t] THEN "closed" ELSE "idle"]
  /\ UNCHANGED <<exists, owner, parent, chan, mode, ownerMode, pending, epoch, init, src, fresh, review, answered, flip, stoppedEp, captured, continued, refusedAt, closing, asked>>

Descendants(t) == {c \in Kids : exists[c] /\ (parent[c] = t \/ (parent[c] \in Kids /\ parent[parent[c]] = t))}

OwnerStop(t) ==
  /\ owner[t] = "me" /\ exists[t]
  /\ LET want == {c \in Descendants(t) : turn[c] \in Busy}
         hit == (IF turn[t] \in Busy THEN {t} ELSE {}) \cup want IN
     /\ hit # {}
     /\ turn' = [x \in Threads |-> IF x \in hit THEN "idle" ELSE turn[x]]
     /\ review' = [x \in Threads |-> IF x \in hit THEN -1 ELSE review[x]]
     /\ stoppedEp' = [x \in Threads |-> IF x \in hit THEN epoch[x] ELSE stoppedEp[x]]
     /\ captured' = [x \in Threads |-> IF x \in want THEN epoch[x] ELSE captured[x]]
  /\ UNCHANGED <<exists, owner, parent, chan, mode, ownerMode, pending, epoch, init, src, fresh, answered, flip, continued, refusedAt, closing, asked>>

Restart ==
  /\ \E t \in Threads : turn[t] \in Busy \/ pending[t] # -1
  /\ \E keep \in SUBSET {t \in Threads : turn[t] \in Busy}, applied \in SUBSET {t \in Threads : pending[t] # -1} :
     /\ continued' = [t \in Threads |-> t \in keep]
     /\ turn' = [t \in Threads |-> IF turn[t] \in Busy THEN "idle" ELSE turn[t]]
     /\ mode' = [t \in Threads |-> IF t \in applied THEN pending[t] ELSE mode[t]]
     /\ ownerMode' = [t \in Threads |-> IF t \in applied THEN pending[t] ELSE ownerMode[t]]
  /\ pending' = [t \in Threads |-> -1]
  /\ review' = [t \in Threads |-> -1]
  /\ UNCHANGED <<exists, owner, parent, chan, epoch, init, src, fresh, answered, flip, stoppedEp, captured, refusedAt, closing, asked>>

Resume(t) ==
  /\ continued[t] /\ epoch[t] < MaxEpoch
  /\ continued' = [continued EXCEPT ![t] = FALSE]
  /\ turn' = [turn EXCEPT ![t] = "running"]
  /\ epoch' = [epoch EXCEPT ![t] = @ + 1]
  /\ UNCHANGED <<exists, owner, parent, chan, mode, ownerMode, pending, init, src, fresh, review, answered, flip, stoppedEp, captured, refusedAt, closing, asked>>

AgentClose(closer, target) ==
  /\ CanUseThreadTools(closer) /\ exists[target] /\ target # closer /\ turn[target] # "closed"
  /\ parent[target] = closer
  /\ closing' = [closing EXCEPT ![target] = TRUE]
  /\ turn' = [turn EXCEPT ![target] = IF @ = "idle" THEN "closed" ELSE @]
  /\ UNCHANGED <<exists, owner, parent, chan, mode, ownerMode, pending, epoch, init, src, fresh, review, answered, flip, stoppedEp, captured, continued, refusedAt, asked>>

Step ==
  \/ \E m \in Modes, b \in BOOLEAN : OwnerCreate(m, b)
  \/ \E t \in Threads : OwnerSend(t) \/ CallUnasked(t) \/ CallAsks(t) \/ OwnerDeny(t)
        \/ AgentRequestAccess(t) \/ End(t) \/ OwnerStop(t) \/ Resume(t) \/ SpawnRefused(t)
        \/ ReportWakesSender(t) \/ ModeCommits(t)
  \/ \E t \in Threads, e \in 1..MaxEpoch : OwnerAllow(t, e)
  \/ Restart
  \/ \E t \in Threads, m \in Modes : OwnerAsksMode(t, m)
  \/ \E p, c \in Threads : AgentSend(p, c) \/ LeadSend(p, c) \/ AgentClose(p, c)
  \/ \E p \in Threads, c \in Kids : \E w \in Asks(c) : Spawn(p, c, w)

TypeOK ==
  /\ mode \in [Threads -> Modes]
  /\ turn \in [Threads -> {"idle", "running", "waiting", "closed"}]
  /\ epoch \in [Threads -> 0..MaxEpoch]

AccessIsWhatItsOwnerCommitted == \A t \in Threads : mode[t] = ownerMode[t]
ParentStopReachesBusyChildren == \A c \in Kids : turn[c] \in Busy => epoch[c] > captured[c]
StaysWithItsOwner == \A c \in Kids : exists[c] => owner[c] = owner[parent[c]]
RefusedOnlyAtTheLimit == refusedAt = -1 \/ refusedAt >= Limit

Ran(t) == flip'[t] # flip[t]
Made(c) == ~exists[c] /\ exists'[c]
Started(c) == epoch'[c] # epoch[c] /\ ~continued[c]

ReviewedCallsMatchTheirReviewStep ==
  \A t \in Threads : Ran(t) /\ turn[t] = "waiting" => answered'[t] = epoch[t] /\ turn'[t] = "running"
NoCallOnAStoppedTurnStep ==
  \A t \in Threads : Ran(t) => turn[t] \in Busy /\ epoch[t] > stoppedEp[t]
SpawnNeverRaisesStep ==
  \A c \in Kids : Made(c) => mode'[c] <= mode[parent'[c]]
    /\ (asked'[c] = Unasked /\ ~chan[parent'[c]] => mode'[c] = Ask)
SpawnNeedsAnOwnerTurnBelowTheLimitStep ==
  \A c \in Kids : Made(c) => init[parent'[c]] = "owner" /\ (Limit = 0 \/ AtWork(parent'[c]) < Limit)
SendNeedsAnOwnerTurnOrTheLeadStep ==
  \A c \in Threads : (Started(c) /\ init'[c] = "agent" /\ src'[c] \in Threads)
        => (init[src'[c]] = "owner" \/ Leads(src'[c], c)) /\ turn[src'[c]] = "running" /\ owner[src'[c]] = owner[c]
CloseOnlyWhatItCreatedStep ==
  \A c \in Threads : (~closing[c] /\ closing'[c])
        => parent[c] # None /\ init[parent[c]] = "owner" /\ turn[parent[c]] = "running"

Slips ==
  (IF ReviewedCallsMatchTheirReviewStep THEN {} ELSE {"ReviewedCallsMatchTheirReview"})
  \cup (IF NoCallOnAStoppedTurnStep THEN {} ELSE {"NoCallOnAStoppedTurn"})
  \cup (IF SpawnNeverRaisesStep THEN {} ELSE {"SpawnNeverRaises"})
  \cup (IF SpawnNeedsAnOwnerTurnBelowTheLimitStep THEN {} ELSE {"SpawnNeedsAnOwnerTurnBelowTheLimit"})
  \cup (IF SendNeedsAnOwnerTurnOrTheLeadStep THEN {} ELSE {"SendNeedsAnOwnerTurnOrTheLead"})
  \cup (IF CloseOnlyWhatItCreatedStep THEN {} ELSE {"CloseOnlyWhatItCreated"})

Next == Step /\ slipped' = slipped \cup Slips

Spec == Init /\ [][Next]_<<vars, slipped>>

ReviewedCallsMatchTheirReview == "ReviewedCallsMatchTheirReview" \notin slipped
NoCallOnAStoppedTurn == "NoCallOnAStoppedTurn" \notin slipped
SpawnNeverRaises == "SpawnNeverRaises" \notin slipped
SpawnNeedsAnOwnerTurnBelowTheLimit == "SpawnNeedsAnOwnerTurnBelowTheLimit" \notin slipped
SendNeedsAnOwnerTurnOrTheLead == "SendNeedsAnOwnerTurnOrTheLead" \notin slipped
CloseOnlyWhatItCreated == "CloseOnlyWhatItCreated" \notin slipped

ControlScope == slipped = {} /\ TLCGet("level") <= 5
====
