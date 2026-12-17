---- MODULE AuthorityLeaveFinish -----------------------------------------------
\* Enterprise layer, E1 (ENT-1c-i): when the authority may finish an
\* organization's leave.
\*
\* Two authority replicas R1 and R2 serve one organization's row, and a holder
\* H keeps the views they sign. Every clock reading is within S of true time,
\* and each reading is free inside that band. Each replica runs with its own
\* configured maximum age: R1 the larger of two values, R2 the smaller. A
\* replica that reads the row while Joined stamps the view from its clock
\* before the read; the view stays pending until that replica signs it,
\* leading or deposed, at any later time. H treats a view as fresh while its
\* clock is no later than the stamp plus the view's own maximum age. A leave
\* is asked at one time and committed later: the asking replica holds the
\* request across reads and retries, then takes the store's write row, reads
\* its clock and commits. The record keeps the due time from that reading and
\* the leader's maximum age. A view read takes the same write row, so no
\* Joined read lands between the reading and the commit. Every running
\* replica holds a wake for the Leaving row: the committer from its commit,
\* any other from the start of its term. A wake is only a hint and can come at any time, so the finish
\* decides from its own clock against the stored due time, and commits under
\* the epoch it holds against the store's fence; a lost answer makes it send
\* the same commit again. A crash loses a replica's wake, pending read,
\* resend and lease; its new term reads the Leaving row back from the store.
\* A newer replica can take the lease. The store fence is
\* AuthorityStoreWrite's; the view's order and age rule are EnterpriseView's;
\* this model owns the due time.
EXTENDS Integers, FiniteSets, TLC

\* Design choices; a negative control is one edit.
GuardInDecide == TRUE     \* FALSE: the finish trusts the wake and checks no due time
MarginIs4S == TRUE        \* FALSE: the margin is 2S, one pairwise skew
StampAtRead == TRUE       \* FALSE: a view is stamped when it is signed, not before its read
DueStamped == TRUE        \* FALSE: the finish derives the due time from its own maximum age
FenceChecked == TRUE      \* FALSE: a deposed replica's finish still commits
RepeatUnchanged == TRUE   \* FALSE: a repeat leave stamps the due time again and commits
CheckLeaving == TRUE      \* FALSE: a resent finish commits without checking the row is still Leaving
LargestAgeCommits == TRUE \* FALSE: the smaller maximum age commits while the larger serves
StrictlyPast == TRUE      \* FALSE: a finish commits at the due time itself
StampInWrite == TRUE      \* FALSE: the due time is stamped from the clock the leave was asked at
ViewsTakeRow == TRUE      \* FALSE: a view reads Joined between the stamp and the commit

Replicas == {"R1", "R2"}
S == 1
MaxAges == {1, 2}
MaxAge == [r \in Replicas |-> IF r = "R1" THEN 2 ELSE 1]  \* each replica's configuration
Margin == IF MarginIs4S THEN 4 * S ELSE 2 * S
MaxFence == 2

\* No rule reads the absolute time, so each time below is kept relative to
\* true time now. A Tick lowers each one, and stops once no clock reading can
\* tell it from a lower one.
VARIABLES
  st,         \* the org row: "Joined", "Leaving", "Left"        owner: the store
  at,         \* clock reading the leave committed at            owner: the store
  age,        \* maximum age the leave committed under           owner: the store
  fence,      \* the store's fence epoch                         owner: the store
  epoch,      \* epoch each replica holds, 0 for none            owner: the replica
  up,         \* the replica is running, with its wake           owner: the replica
  pend,       \* each replica's pending Joined view: expiry, Unstamped or None
  retry,      \* the replica lost its finish's answer and will resend it  owner: the replica
  out,        \* latest expiry of a signed Joined view, or None  owner: the network
  finishes,   \* ghost: Left transitions, each making one enterprise of one
  finisher,   \* ghost: the replica that finished, or "none"
  late,       \* ghost: "signed" while a Joined view a deposed replica signed
              \* after the leave is fresh, "held" once H has taken it
  freshAtFinish,   \* ghost: a Joined view could still be fresh when a finish committed
  deposedFinished, \* ghost: a finish committed under an epoch behind the fence
  repeatMoved      \* ghost: the step just taken was a repeat leave that wrote

vars == <<st, at, age, fence, epoch, up, pend, retry, out,
          finishes, finisher, late, freshAtFinish, deposedFinished, repeatMoved>>

Ghosts == <<finishes, finisher, late, freshAtFinish, deposedFinished>>

\* A view is fresh for some holder clock while its expiry is at least -S;
\* below that it is as good as none.
None == -S - 1
Unstamped == -100
Clock == (-S)..S
Top == CHOOSE a \in MaxAges : \A b \in MaxAges : b <= a
Due == at + age + Margin
AtFloor == S - 1 - Top - Margin
Leader(r) == epoch[r] = fence
Largest(r) == \A q \in Replicas : MaxAge[q] <= MaxAge[r]

Init ==
  /\ st = "Joined"
  /\ at = 0
  /\ age = 0
  /\ fence = 1
  /\ epoch = [r \in Replicas |-> IF r = "R1" THEN 1 ELSE 0]
  /\ up = [r \in Replicas |-> TRUE]
  /\ pend = [r \in Replicas |-> None]
  /\ retry = [r \in Replicas |-> FALSE]
  /\ out = None
  /\ finishes = 0
  /\ finisher = "none"
  /\ late = "no"
  /\ freshAtFinish = FALSE
  /\ deposedFinished = FALSE
  /\ repeatMoved = FALSE

\* Time starts at the leave's tick: a read in an earlier tick only stamps
\* older, so a read in this one covers it. Once the row is Left no rule here
\* reads time.
Lower(x, floor) == IF x > floor THEN x - 1 ELSE x
Older(e) == IF e = Unstamped THEN e ELSE Lower(e, None)

Tick ==
  /\ st = "Leaving"
  /\ \/ at > AtFloor
     \/ out > None
     \/ \E r \in Replicas : pend[r] > None
  /\ at' = Lower(at, AtFloor)
  /\ out' = Lower(out, None)
  /\ pend' = [r \in Replicas |-> Older(pend[r])]
  /\ late' = IF out' = None THEN "no" ELSE late
  /\ UNCHANGED <<st, age, fence, epoch, up, retry>>
  /\ UNCHANGED <<finishes, finisher, freshAtFinish, deposedFinished>>
  /\ repeatMoved' = FALSE

\* A replica stamps the view from its clock, then reads the row Joined. The
\* model follows one Joined view: a second can only matter through its stamp,
\* and one read covers every stamp a read before the leave can take.
ReadView(r) ==
  /\ st = "Joined"
  /\ up[r]
  /\ \A q \in Replicas : pend[q] = None
  /\ out = None
  /\ \E c \in Clock :
       pend' = [pend EXCEPT ![r] = IF StampAtRead THEN c + MaxAge[r] ELSE Unstamped]
  /\ UNCHANGED <<st, at, age, fence, epoch, up, retry, out>>
  /\ UNCHANGED Ghosts
  /\ repeatMoved' = FALSE

\* The replica signs its pending view at any later time; signing takes no
\* epoch.
SignView(r) ==
  /\ pend[r] # None
  /\ st # "Left"
  /\ \E c \in Clock :
       LET e == IF pend[r] = Unstamped THEN c + MaxAge[r] ELSE pend[r]
       IN out' = IF e > out THEN e ELSE out
  /\ pend' = [pend EXCEPT ![r] = None]
  /\ late' = IF late = "no" /\ st = "Leaving" /\ ~Leader(r) THEN "signed" ELSE late
  /\ UNCHANGED <<st, at, age, fence, epoch, up, retry>>
  /\ UNCHANGED <<finishes, finisher, freshAtFinish, deposedFinished>>
  /\ repeatMoved' = FALSE

\* H takes a signed Joined view while it is fresh by H's clock. What H keeps
\* is EnterpriseView's; this model records only the late view it took.
HolderAccepts ==
  /\ late = "signed"
  /\ out > None
  /\ late' = "held"
  /\ UNCHANGED <<st, at, age, fence, epoch, up, pend, retry, out>>
  /\ UNCHANGED <<finishes, finisher, freshAtFinish, deposedFinished>>
  /\ repeatMoved' = FALSE

\* The leader is asked to leave; it holds the request across its reads and
\* retries before it takes the write row. Under the row it reads its clock,
\* and the commit writes Leaving with the due time from that reading and the
\* maximum age it runs with. Every step a rule here reads (a view read,
\* another leave, a finish) waits for the same row, so the reading is taken
\* after every Joined read and the commit is one step. Either control lets
\* Joined views be read after the reading the due time counts from, while
\* time passes: counted from the time the leave was asked, the wait for the
\* row is that gap; with views that do not wait for the row, the time from
\* the reading to the commit is. A read in the leave's tick followed by a
\* commit whose reading is older is that run, so a control commits with a
\* reading up to one tick older than any clock reads now: a gap of one tick
\* already breaks the margin. The fleet runs no larger maximum age than the
\* one the leave commits under.
Stamps == IF StampInWrite /\ ViewsTakeRow THEN Clock ELSE (-S - 1)..S

CommitLeave(r) ==
  /\ st = "Joined"
  /\ Leader(r)
  /\ LargestAgeCommits => Largest(r)
  /\ \E c \in Stamps : at' = c
  /\ age' = MaxAge[r]
  /\ st' = "Leaving"
  /\ UNCHANGED <<fence, epoch, up, pend, retry, out>>
  /\ UNCHANGED Ghosts
  /\ repeatMoved' = FALSE

\* A second Leave or RemoveOrg while Leaving answers Unchanged and writes
\* nothing, so only the control has a step here.
RepeatLeave(r) ==
  /\ st = "Leaving"
  /\ Leader(r)
  /\ ~RepeatUnchanged
  /\ LargestAgeCommits => Largest(r)
  /\ \E c \in Clock : at' = c
  /\ age' = MaxAge[r]
  /\ repeatMoved' = TRUE
  /\ UNCHANGED <<st, fence, epoch, up, pend, retry, out>>
  /\ UNCHANGED Ghosts

\* A replica takes the lease and the fence rises to its epoch; the old
\* leader is deposed.
Lead(r) ==
  /\ up[r]
  /\ fence < MaxFence
  /\ ~Leader(r)
  /\ fence' = fence + 1
  /\ epoch' = [epoch EXCEPT ![r] = fence + 1]
  /\ UNCHANGED <<st, at, age, up, pend, retry, out>>
  /\ UNCHANGED Ghosts
  /\ repeatMoved' = FALSE

\* A crash loses the wake, the pending read, a resend and the lease.
\* Only the leader's crash is a step: a deposed replica's crash loses only
\* what a run where it does nothing more also never uses.
Crash(r) ==
  /\ st = "Leaving"
  /\ Leader(r)
  /\ up[r]
  /\ up' = [up EXCEPT ![r] = FALSE]
  /\ epoch' = [epoch EXCEPT ![r] = 0]
  /\ pend' = [pend EXCEPT ![r] = None]
  /\ retry' = [retry EXCEPT ![r] = FALSE]
  /\ UNCHANGED <<st, at, age, fence, out>>
  /\ UNCHANGED Ghosts
  /\ repeatMoved' = FALSE

\* The replica's new term reads the Leaving row from the store and holds a
\* wake for it again.
Rebuild(r) ==
  /\ ~up[r]
  /\ up' = [up EXCEPT ![r] = TRUE]
  /\ UNCHANGED <<st, at, age, fence, epoch, pend, retry, out>>
  /\ UNCHANGED Ghosts
  /\ repeatMoved' = FALSE

DueFor(r) == IF DueStamped THEN Due ELSE at + MaxAge[r] + Margin

\* A Joined view, signed or pending, that some holder clock still finds
\* fresh. A pending view not yet stamped can still be stamped fresh.
FreshJoined ==
  \/ out > None
  \/ \E r \in Replicas : pend[r] = Unstamped \/ pend[r] > None

\* The finish commits Left under the replica's epoch. The record's due time is
\* cleared at Left.
Commit(r) ==
  /\ st' = "Left"
  /\ at' = 0
  /\ age' = 0
  /\ finishes' = finishes + 1
  /\ finisher' = r
  /\ freshAtFinish' = (freshAtFinish \/ FreshJoined)
  /\ deposedFinished' = (deposedFinished \/ ~Leader(r))

\* On a wake the replica reads the row Leaving and decides with its own clock:
\* the finish is refused until that clock is past the due time. The commit's
\* answer can be lost, and the replica then sends the same commit again.
Finish(r) ==
  /\ up[r]
  /\ st = "Leaving"
  /\ \E c \in Clock : GuardInDecide => (IF StrictlyPast THEN c > DueFor(r) ELSE c >= DueFor(r))
  /\ FenceChecked => Leader(r)
  /\ Commit(r)
  /\ \E lost \in BOOLEAN : retry' = [retry EXCEPT ![r] = lost]
  /\ UNCHANGED <<fence, epoch, up, pend, out>>
  /\ UNCHANGED <<late>>
  /\ repeatMoved' = FALSE

\* The resent commit lands only if the epoch still holds and the row is still
\* Leaving; otherwise the store refuses it and nothing changes.
Retry(r) ==
  /\ retry[r]
  /\ retry' = [retry EXCEPT ![r] = FALSE]
  /\ IF (FenceChecked => Leader(r)) /\ (CheckLeaving => st = "Leaving")
       THEN Commit(r)
       ELSE UNCHANGED <<st, at, age, finishes, finisher, freshAtFinish,
                        deposedFinished>>
  /\ UNCHANGED <<fence, epoch, up, pend, out>>
  /\ UNCHANGED <<late>>
  /\ repeatMoved' = FALSE

Next ==
  \/ Tick \/ HolderAccepts
  \/ \E r \in Replicas :
       \/ ReadView(r) \/ SignView(r) \/ CommitLeave(r) \/ RepeatLeave(r)
       \/ Lead(r) \/ Crash(r) \/ Rebuild(r) \/ Finish(r) \/ Retry(r)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ st \in {"Joined", "Leaving", "Left"}
  /\ fence \in 1..MaxFence
  /\ epoch \in [Replicas -> 0..MaxFence]
  /\ finisher \in Replicas \cup {"none"}
  /\ late \in {"no", "signed", "held"}

\* When a finish commits, no Joined view, signed or pending, is still fresh
\* for any holder clock.
NoFreshJoinedAtFinish == ~freshAtFinish

\* One Left transition, so one enterprise of one is made.
FinishedOnce == finishes <= 1

\* A replica that lost the lease finishes nothing.
DeposedNeverFinishes == ~deposedFinished

\* A second Leave writes nothing: no new revision, no new due time.
RepeatLeaveChangesNothing == ~repeatMoved

\* Progress, not checked by the finite safety run: a replica that keeps the
\* lease while the row is Leaving finishes it, given fair ticks and a fair
\* wake, with time unbounded.
FinishesWhileLed ==
  \A r \in Replicas : (st = "Leaving" /\ Leader(r)) ~> (st = "Left" \/ ~Leader(r))
LiveSpec ==
  /\ Spec
  /\ WF_vars(Tick)
  /\ \A r \in Replicas : WF_vars(Finish(r))

\* R1 starts as leader, so it holds epoch 2 only after a crash and a new lease.
WitnessAfterRebuild == ~(st = "Left" /\ finisher = "R1" /\ epoch["R1"] = 2)
WitnessSecondLeader == ~(st = "Left" /\ finisher = "R2")
WitnessLateSigned == ~(late = "held")
Witness == TRUE

====
