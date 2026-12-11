---- MODULE CatalogSnapshot ----
EXTENDS Naturals

CONSTANTS MaxChanges

EpochReset == TRUE

NoStatus == [ok |-> FALSE, rev |-> 0, id |-> 0]

CliVersion == 2
BaseMin == 2
BaseModels == {"m1"}
BasePriced == {"m1"}
CodeAuto == {"m1"}

Doc(a, p, g, mn) == [add |-> a, prices |-> p, modes |-> g, min |-> mn]

NoOverride == Doc({}, {}, {}, 0)
OverrideFiles == {
  NoOverride,
  Doc({"m2"}, {"m2"}, {}, 0),
  Doc({}, {}, {}, 3),
  Doc({}, {}, {}, 1),
  Doc({"m2"}, {"m2"}, {"m2"}, 0),
  Doc({"m2"}, {}, {}, 0)
}

Valid(o) ==
  /\ o.modes = {}
  /\ o.add \subseteq o.prices

Max(a, b) == IF a >= b THEN a ELSE b

Content(o) ==
  [rev |-> 1,
   models |-> BaseModels \cup o.add,
   priced |-> BasePriced \cup o.prices,
   auto |-> CodeAuto,
   min |-> Max(BaseMin, o.min)]

Snap(o, i) ==
  [rev |-> 1,
   models |-> BaseModels \cup o.add,
   priced |-> BasePriced \cup o.prices,
   auto |-> CodeAuto,
   min |-> Max(BaseMin, o.min),
   id |-> i]

VARIABLES file, accepted, up, snap, status, badLaunch, changes, epoch, seen, slips

vars == <<file, accepted, up, snap, status, badLaunch, changes, epoch, seen, slips>>

Effective == Content(accepted)

Body(s) == [rev |-> s.rev, models |-> s.models, priced |-> s.priced, auto |-> s.auto, min |-> s.min]

Accepts(e, i) == IF EpochReset /\ e # seen.epoch THEN TRUE ELSE i >= seen.id

Listed(e, s) ==
  IF Accepts(e, s.id) THEN seen' = [epoch |-> e, id |-> s.id, body |-> Body(s)] ELSE UNCHANGED seen

Track ==
  slips' = slips
    \cup (IF ~Valid(file') => accepted' = accepted THEN {} ELSE {"invalid"})
    \cup (IF (up /\ up' /\ Body(snap') # Body(snap)) => snap'.id > snap.id THEN {} ELSE {"id"})


Init ==
  /\ slips = {}
  /\ file = NoOverride
  /\ accepted = NoOverride
  /\ up = TRUE
  /\ snap = Snap(NoOverride, 1)
  /\ status = NoStatus
  /\ badLaunch = FALSE
  /\ changes = 0
  /\ epoch = 1
  /\ seen = [epoch |-> 1, id |-> 1, body |-> Body(Snap(NoOverride, 1))]

EditOverride(v) ==
  /\ changes < MaxChanges
  /\ v # file
  /\ changes' = changes + 1
  /\ file' = v
  /\ UNCHANGED <<accepted, up, snap, status, badLaunch, epoch, seen>>
  /\ Track

PollOverride ==
  /\ up
  /\ Valid(file)
  /\ file # accepted
  /\ accepted' = file
  /\ UNCHANGED <<file, up, snap, status, badLaunch, changes, epoch, seen>>
  /\ Track

Publish ==
  /\ up
  /\ Body(snap) # Effective
  /\ snap' = Snap(accepted, snap.id + 1)
  /\ Listed(epoch, Snap(accepted, snap.id + 1))
  /\ UNCHANGED <<file, accepted, up, status, badLaunch, changes, epoch>>
  /\ Track

Evaluate ==
  /\ up
  /\ (status.id # snap.id)
  /\ status' = [ok |-> CliVersion >= snap.min, rev |-> snap.rev, id |-> snap.id]
  /\ UNCHANGED <<file, accepted, up, snap, badLaunch, changes, epoch, seen>>
  /\ Track

Admit ==
  /\ up
  /\ status.ok
  /\ status.id = snap.id
  /\ badLaunch' = (badLaunch \/ CliVersion < snap.min)
  /\ UNCHANGED <<file, accepted, up, snap, status, changes, epoch, seen>>
  /\ Track

Crash ==
  /\ up
  /\ changes < MaxChanges
  /\ changes' = changes + 1
  /\ up' = FALSE
  /\ status' = NoStatus
  /\ UNCHANGED <<file, accepted, snap, badLaunch, epoch, seen>>
  /\ Track

Start ==
  /\ ~up
  /\ LET o == IF Valid(file) THEN file ELSE accepted
     IN /\ accepted' = o
        /\ snap' = Snap(o, 1)
        /\ Listed(epoch + 1, Snap(o, 1))
  /\ up' = TRUE
  /\ epoch' = epoch + 1
  /\ UNCHANGED <<file, status, badLaunch, changes>>
  /\ Track

Next ==
  \/ \E v \in OverrideFiles : EditOverride(v)
  \/ PollOverride
  \/ Publish
  \/ Evaluate
  \/ Admit
  \/ Crash
  \/ Start

Spec ==
  /\ Init /\ [][Next]_vars
  /\ WF_vars(PollOverride) /\ WF_vars(Publish) /\ WF_vars(Start)

TypeOK ==
  /\ file \in OverrideFiles
  /\ accepted \in OverrideFiles
  /\ up \in BOOLEAN
  /\ snap.id \in 1..(MaxChanges + 2)
  /\ badLaunch \in BOOLEAN

OverrideOnlyTightens ==
  /\ BaseModels \subseteq snap.models
  /\ snap.min >= BaseMin

OverrideNeverGrantsModes == snap.auto \subseteq CodeAuto

PublishedModelsPriced == snap.models \subseteq snap.priced

AdmitMatchesCurrentRules == ~badLaunch

ClientFollowsRestart == up => seen.body = Body(snap)

InvalidOverrideChangesNothing == "invalid" \notin slips

SnapshotIdGrows == "id" \notin slips

SnapshotConverges == <>[](up /\ Body(snap) = Effective)
====
