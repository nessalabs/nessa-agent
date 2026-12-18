---- MODULE AuthorityRotationAudit ---------------------------------------------
\* Enterprise layer, E1c: every rotation of the authority's view key is in the
\* authority's audit, with who asked for it.
\*
\* Two operators run `nessa enterprise rotate-key`, each on its own replica.
\* A run takes the lease (the store's fence rises to its epoch, so the other
\* run is deposed), reconciles the audit with the keyring's kept rotations,
\* appends RotationAsked naming the key it read, rotates the keyring from that
\* key, and appends KeyRotated. A run can crash between any two steps. The
\* keyring write and every audit append are fenced. Which key the organization
\* pins is the AuthorityKeyRotation model's; this model owns the audit.
EXTENDS Integers, Sequences, FiniteSets, TLC

\* Design choices; a negative control is one edit.
AskFirst == TRUE          \* FALSE: a run rotates first and appends its ask after
Reconcile == TRUE         \* FALSE: a run never settles what a crashed run left
KeepAskInitiator == TRUE  \* FALSE: a settled rotation names the reconciling operator
AuditFenced == TRUE       \* FALSE: a deposed run's audit append still lands

Runs == {"A", "B"}
None == "none"
MaxGen == 2
MaxEpoch == 3
MaxEntries == 5

VARIABLES
  key,      \* the keyring's current key generation       owner: the secret store
  fence,    \* the store's fence epoch                       owner: the store
  audit,    \* the authority audit, oldest first            owner: the store
  made,     \* ghost: the generations a rotation started from
  by,       \* ghost: which run made the rotation from each generation
  settled,  \* ghost: a reconcile ran and nothing rotated since
  deposedAudited, \* ghost: an append landed under an epoch behind the fence
  pc,       \* each run's step                               owner: the run
  epoch,    \* each run's epoch                              owner: the run
  read,     \* the key each run read when it asked           owner: the run
  asked     \* the entry number of each run's ask, 0 if none owner: the run

vars == <<key, fence, audit, made, by, settled, deposedAudited, pc, epoch, read, asked>>

Entry(kind, from, ask, init) ==
  [kind |-> kind, from |-> from, asked |-> ask, init |-> init]

Init ==
  /\ key = 0
  /\ fence = 1
  /\ audit = <<>>
  /\ made = {}
  /\ by = [g \in 0..MaxGen |-> None]
  /\ settled = TRUE
  /\ deposedAudited = FALSE
  /\ pc = [r \in Runs |-> "idle"]
  /\ epoch = [r \in Runs |-> 1]
  /\ read = [r \in Runs |-> 0]
  /\ asked = [r \in Runs |-> 0]

Holds(r) == epoch[r] = fence

\* An append lands only while the run's epoch holds; with the fence off it
\* lands anyway and the ghost remembers it.
Appends(r, entries) ==
  /\ AuditFenced => Holds(r)
  /\ Len(audit) + Len(entries) <= MaxEntries
  /\ audit' = audit \o entries
  /\ deposedAudited' = (deposedAudited \/ ~Holds(r))

Audited(g) == \E i \in 1..Len(audit) :
  audit[i].kind \in {"rotated", "found"} /\ audit[i].from = g

Closed(i) == \E j \in 1..Len(audit) :
  audit[j].kind \in {"rotated", "notMade", "found"} /\ audit[j].asked = i

Open == {i \in 1..Len(audit) : audit[i].kind = "asked" /\ ~Closed(i)}

NewestOpen(g) ==
  LET match == {i \in Open : audit[i].from = g}
  IN IF match = {} THEN 0 ELSE CHOOSE i \in match : \A j \in match : j <= i

\* The keyring keeps every rotation here (MaxGen is below MAX_KEPT_ROTATIONS).
\* Each made rotation with no entry is settled against the newest open ask
\* from the same key, keeping that ask's initiator, or recorded as found with
\* none; then every ask still open is settled deposed, since no run is in
\* flight while a run holds the lease.
Unaudited == {g \in made : ~Audited(g)}

Settle(r, g, open) ==
  LET i == open[g]
  IN IF i = 0 THEN Entry("found", g, 0, None)
     ELSE Entry("found", g, i,
                IF KeepAskInitiator THEN audit[i].init ELSE r)

SeqOf(set, f(_)) ==
  LET order[s \in SUBSET set] ==
        IF s = {} THEN <<>>
        ELSE LET m == CHOOSE x \in s : \A y \in s : x <= y
             IN <<f(m)>> \o order[s \ {m}]
  IN order[set]

Plan(r) ==
  LET open == [g \in 0..MaxGen |-> NewestOpen(g)]
      used == {open[g] : g \in Unaudited} \ {0}
      found == SeqOf(Unaudited, LAMBDA g : Settle(r, g, open))
      stale == Open \ used
      deposed == SeqOf(stale, LAMBDA i : Entry("notMade", audit[i].from, i, audit[i].init))
  IN found \o deposed

Lead(r) ==
  /\ pc[r] = "idle"
  /\ fence < MaxEpoch
  /\ fence' = fence + 1
  /\ epoch' = [epoch EXCEPT ![r] = fence + 1]
  /\ pc' = [pc EXCEPT ![r] = "led"]
  /\ asked' = [asked EXCEPT ![r] = 0]
  /\ UNCHANGED <<key, audit, made, by, settled, deposedAudited, read>>

ReconcileStep(r) ==
  /\ pc[r] = "led"
  /\ IF Reconcile
       THEN Appends(r, Plan(r))
       ELSE UNCHANGED <<audit, deposedAudited>>
  /\ settled' = TRUE
  /\ pc' = [pc EXCEPT ![r] = IF AskFirst THEN "reconciled" ELSE "toRotate"]
  /\ read' = [read EXCEPT ![r] = key]
  /\ UNCHANGED <<key, fence, made, by, epoch, asked>>

Ask(r) ==
  /\ pc[r] = "reconciled"
  /\ Appends(r, <<Entry("asked", key, 0, r)>>)
  /\ asked' = [asked EXCEPT ![r] = Len(audit) + 1]
  /\ read' = [read EXCEPT ![r] = key]
  /\ pc' = [pc EXCEPT ![r] = "toRotate"]
  /\ UNCHANGED <<key, fence, made, by, settled, epoch>>

\* The keyring write is compare-and-set from the key read, under the fence.
Rotate(r) ==
  /\ pc[r] = "toRotate"
  /\ Holds(r)
  /\ key = read[r]
  /\ key < MaxGen
  /\ key' = key + 1
  /\ made' = made \cup {key}
  /\ by' = [by EXCEPT ![key] = r]
  /\ settled' = FALSE
  /\ pc' = [pc EXCEPT ![r] = IF AskFirst THEN "rotated" ELSE "askAfter"]
  /\ UNCHANGED <<fence, audit, deposedAudited, epoch, read, asked>>

NotRotated(r) ==
  /\ pc[r] = "toRotate"
  /\ (~Holds(r) \/ key # read[r] \/ key = MaxGen)
  /\ IF Holds(r) /\ asked[r] # 0
       THEN Appends(r, <<Entry("notMade", read[r], asked[r], r)>>)
       ELSE UNCHANGED <<audit, deposedAudited>>
  /\ pc' = [pc EXCEPT ![r] = "idle"]
  /\ UNCHANGED <<key, fence, made, by, settled, epoch, read, asked>>

AskAfter(r) ==
  /\ pc[r] = "askAfter"
  /\ Appends(r, <<Entry("asked", read[r], 0, r)>>)
  /\ asked' = [asked EXCEPT ![r] = Len(audit) + 1]
  /\ pc' = [pc EXCEPT ![r] = "rotated"]
  /\ UNCHANGED <<key, fence, made, by, settled, epoch, read>>

Record(r) ==
  /\ pc[r] = "rotated"
  /\ Appends(r, <<Entry("rotated", read[r], asked[r], r)>>)
  /\ pc' = [pc EXCEPT ![r] = "idle"]
  /\ UNCHANGED <<key, fence, made, by, settled, epoch, read, asked>>

\* A deposed run's append is refused; the run stops.
Refused(r) ==
  /\ pc[r] \in {"reconciled", "rotated", "askAfter"}
  /\ AuditFenced
  /\ ~Holds(r)
  /\ pc' = [pc EXCEPT ![r] = "idle"]
  /\ UNCHANGED <<key, fence, audit, made, by, settled, deposedAudited, epoch, read, asked>>

Crash(r) ==
  /\ pc[r] \notin {"idle"}
  /\ pc' = [pc EXCEPT ![r] = "idle"]
  /\ UNCHANGED <<key, fence, audit, made, by, settled, deposedAudited, epoch, read, asked>>

Next == \E r \in Runs :
  \/ Lead(r) \/ ReconcileStep(r) \/ Ask(r) \/ Rotate(r) \/ NotRotated(r)
  \/ AskAfter(r) \/ Record(r) \/ Refused(r) \/ Crash(r)

Spec == Init /\ [][Next]_vars

Idle == \A r \in Runs : pc[r] = "idle"

TypeOK ==
  /\ key \in 0..MaxGen
  /\ made \subseteq 0..(MaxGen - 1)
  /\ Len(audit) <= MaxEntries

\* Once no run is in flight and a reconcile ran after the last rotation, every
\* rotation made is in the audit.
EveryRotationAudited == (Idle /\ settled) => \A g \in made : Audited(g)

\* An audited rotation names the operator who made it, or nobody.
InitiatorNeverInvented == \A i \in 1..Len(audit) :
  (audit[i].kind \in {"rotated", "found"} /\ audit[i].init # None)
    => audit[i].init = by[audit[i].from]

\* A rotation an operator ran is never recorded without that operator.
EveryRotationAttributed == \A i \in 1..Len(audit) :
  audit[i].kind \in {"rotated", "found"} => audit[i].init # None

\* The audit names only rotations the keyring made.
AuditNamesOnlyMade == \A i \in 1..Len(audit) :
  audit[i].kind \in {"rotated", "found"} => audit[i].from \in made

\* No entry is appended under an epoch below the store's fence.
DeposedNeverAudits == ~deposedAudited

\* Every settlement names an earlier ask from the same key, settled once.
SettledOnce == \A i \in 1..Len(audit) :
  audit[i].asked # 0 =>
    /\ audit[i].asked < i
    /\ audit[audit[i].asked].kind = "asked"
    /\ audit[audit[i].asked].from = audit[i].from
    /\ \A j \in 1..Len(audit) : (j # i /\ audit[j].asked = audit[i].asked) => FALSE

WitnessRecorded == ~(\E i \in 1..Len(audit) : audit[i].kind = "rotated")
WitnessSettledAfterCrash == ~(\E i \in 1..Len(audit) :
  audit[i].kind = "found" /\ audit[i].asked # 0)
WitnessDeposedAsk == ~(\E i \in 1..Len(audit) : audit[i].kind = "notMade")
WitnessTwoRotations == ~(Idle /\ \A g \in 0..(MaxGen - 1) : Audited(g))

Witness == TRUE
====
