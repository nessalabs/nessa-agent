---- MODULE DesktopAgentEnable ----
\* Settings › Connections › Agents: an admin enables a catalog agent.
\*
\* The gateway's catalog lists one standard-acp agent with a launch (its
\* digest). Its enablement store keeps the digest an admin enabled, which
\* survives a restart; the agent runs only while that digest is the
\* catalog's launch. Every change (a new launch, an enablement) is a publish
\* with the next snapshot id; a restart starts a new epoch whose snapshots
\* count again from one.
\*
\* The window learns the agent's description (its launch and whether it is
\* enabled) only from agents.listDetails reads. A listing frame tells it a
\* newer snapshot exists, and it reads describe again; frames arrive in
\* order, so the model lets the window ask whenever the gateway has
\* published past the description it holds. A read answers what the
\* gateway publishes when it reads, and two reads can land in either order.
\* A restart drops reads and requests on the connection.
\*
\* An Enable press sends the digest of the launch the window shows. The
\* dialog says "Enabling…" until the press is refused or answered and the
\* window holds a description at or after the snapshot the answer names.
EXTENDS Naturals, FiniteSets

CONSTANTS MaxSnap, MaxEpoch, MaxPress

Launches == {1, 2}
Stamp == [epoch: 0..MaxEpoch, snap: 0..MaxSnap]
None == [epoch |-> 0, snap |-> 0]
NoDesc == [epoch |-> 0, snap |-> 0, launch |-> 0, enabled |-> FALSE]

VARIABLES
  epoch,     \* the gateway process now
  snap,      \* its newest snapshot in this epoch
  launch,    \* the catalog's launch for the agent now
  stored,    \* the digest the enablement store keeps (0: none)
  requests,  \* Enable requests the gateway has not answered (their digests)
  answers,   \* answers on their way to the window
  reads,     \* describe answers on their way to the window
  win        \* the window: desc, phase, target, presses,
             \* pressed (the epoch it held when Enable was pressed),
             \* problem, and ghosts (peak: newest stamp held in its epoch;
             \* waited: the last target taken; shown: launches the window
             \* showed when Enable was pressed)

vars == <<epoch, snap, launch, stored, requests, answers, reads, win>>

Desc == [epoch: 0..MaxEpoch, snap: 0..MaxSnap, launch: 0..2, enabled: BOOLEAN]
Answer == [epoch: 0..MaxEpoch, snap: 0..MaxSnap, kind: {"ok", "changed", "lost"}]

TypeOK ==
  /\ epoch \in 1..MaxEpoch /\ snap \in 1..MaxSnap /\ launch \in Launches
  /\ stored \in 0..2 /\ requests \subseteq Launches
  /\ answers \subseteq Answer /\ reads \subseteq Desc
  /\ win.desc \in Desc
  /\ win.phase \in {"idle", "asking", "waiting"}
  /\ win.target \in Stamp /\ win.presses \in 0..MaxPress
  /\ win.pressed \in 0..MaxEpoch
  /\ win.problem \in BOOLEAN /\ win.peak \in Stamp /\ win.waited \in Stamp
  /\ win.shown \subseteq Launches

StampOf(d) == [epoch |-> d.epoch, snap |-> d.snap]

\* The window's order: a description from another process replaces the one
\* held; within one process the later snapshot wins.
Supersedes(h, n) == h.epoch # n.epoch \/ n.snap > h.snap

\* Epochs are not ordered, so a wait ends on a description from the process
\* that answered at or after its snapshot, or from a process that is
\* neither that one nor the one the window held when it pressed.
Met(h, t, pressed) ==
  \/ h.epoch = t.epoch /\ h.snap >= t.snap
  \/ h.epoch # t.epoch /\ h.epoch # pressed

Enabled == stored = launch

Init ==
  /\ epoch = 1 /\ snap = 1 /\ launch = 1 /\ stored = 0
  /\ requests = {} /\ answers = {} /\ reads = {}
  /\ win = [desc |-> NoDesc, phase |-> "idle",
            target |-> None, presses |-> 0, pressed |-> 0, problem |-> FALSE, peak |-> None,
            waited |-> None, shown |-> {}]

\* The catalog changes the agent's launch, once: a publish.
CatalogChange ==
  /\ snap < MaxSnap /\ launch = 1
  /\ launch' = 2 /\ snap' = snap + 1
  /\ UNCHANGED <<epoch, stored, requests, answers, reads, win>>

Now == [epoch |-> epoch, snap |-> snap]

\* The window reads describe again when the listing is newer than the
\* description it holds.
Ask ==
  /\ Supersedes(StampOf(win.desc), Now)
  /\ Cardinality(reads) < 2
  /\ reads' = reads \cup {[epoch |-> epoch, snap |-> snap, launch |-> launch,
                          enabled |-> Enabled]}
  /\ UNCHANGED <<epoch, snap, launch, stored, requests, answers, win>>

\* A description lands: kept only if newer, and it ends a wait it meets.
Learn(r) ==
  LET keep == Supersedes(StampOf(win.desc), StampOf(r))
      desc == IF keep THEN r ELSE win.desc
      met == win.phase = "waiting" /\ Met(StampOf(desc), win.target, win.pressed)
      peak == IF desc.epoch # win.peak.epoch THEN StampOf(desc)
              ELSE IF desc.snap > win.peak.snap THEN StampOf(desc) ELSE win.peak
  IN /\ reads' = reads \ {r}
     /\ win' = [win EXCEPT !.desc = desc, !.peak = peak,
                  !.phase = IF met THEN "idle" ELSE @,
                  !.target = IF met THEN None ELSE @]
     /\ UNCHANGED <<epoch, snap, launch, stored, requests, answers>>

\* A read fails. The window reads again, with backoff, while the listing is
\* newer than what it holds (Ask stays enabled); a read on a client the
\* window has replaced is dropped, which Restart models by emptying reads.
Fail(r) ==
  /\ reads' = reads \ {r}
  /\ UNCHANGED <<epoch, snap, launch, stored, requests, answers, win>>

\* Enable: shown only for an agent the held description says is not
\* enabled, and it names the launch the window shows.
Press ==
  /\ win.phase = "idle" /\ win.presses < MaxPress
  /\ win.desc.launch # 0 /\ ~win.desc.enabled
  /\ requests' = requests \cup {win.desc.launch}
  /\ win' = [win EXCEPT !.phase = "asking",
               !.presses = @ + 1, !.problem = FALSE, !.pressed = win.desc.epoch,
               !.shown = @ \cup {win.desc.launch}]
  /\ UNCHANGED <<epoch, snap, launch, stored, answers, reads>>

\* The gateway enables only the launch the request names, and only while it
\* is the catalog's launch; enabling is a publish.
Apply(d) ==
  /\ d \in requests
  /\ requests' = requests \ {d}
  /\ IF d = launch /\ snap < MaxSnap
       THEN /\ stored' = d /\ snap' = snap + 1
            /\ answers' = answers \cup {[epoch |-> epoch, snap |-> snap + 1, kind |-> "ok"]}
       ELSE /\ UNCHANGED <<stored, snap>>
            /\ answers' = answers \cup {[epoch |-> epoch, snap |-> 0,
                                        kind |-> IF d = launch THEN "lost" ELSE "changed"]}
  /\ UNCHANGED <<epoch, launch, reads, win>>

\* The window hears the answer.
Hear(a) ==
  /\ a \in answers /\ win.phase = "asking"
  /\ answers' = answers \ {a}
  /\ win' =
       IF a.kind = "ok"
         THEN LET t == [epoch |-> a.epoch, snap |-> a.snap]
              IN IF Met(StampOf(win.desc), t, win.pressed)
                   THEN [win EXCEPT !.phase = "idle", !.target = None, !.waited = t]
                   ELSE [win EXCEPT !.phase = "waiting", !.target = t, !.waited = t]
         ELSE [win EXCEPT !.phase = "idle", !.problem = (a.kind = "changed")]
  /\ UNCHANGED <<epoch, snap, launch, stored, requests, reads>>

\* The connection drops: reads and requests on it are lost (each lost
\* request heard as an error); the enablement store keeps its digest. The
\* window learns of the new process only from what it reads next.
Restart ==
  /\ epoch < MaxEpoch
  /\ epoch' = epoch + 1 /\ snap' = 1
  /\ reads' = {} /\ requests' = {}
  /\ answers' = answers \cup
       IF requests # {} THEN {[epoch |-> epoch, snap |-> 0, kind |-> "lost"]} ELSE {}
  /\ UNCHANGED <<launch, stored, win>>

Next ==
  \/ CatalogChange \/ Ask \/ Press \/ Restart
  \/ \E r \in reads : Learn(r) \/ Fail(r)
  \/ \E d \in requests : Apply(d)
  \/ \E a \in answers : Hear(a)

Spec == Init /\ [][Next]_vars

\* AGENT-042: an older description never replaces a newer one in one
\* process.
NeverOlder == win.desc.epoch = win.peak.epoch => win.desc.snap >= win.peak.snap

\* AGENT-042: "Enabling…" ends only once the window holds a description at
\* or after the snapshot the enable was applied in, unless that process has
\* gone.
DoneMeansSeen ==
  (win.phase = "idle" /\ win.waited # None /\ win.waited.epoch = win.desc.epoch)
    => win.desc.snap >= win.waited.snap

\* AGENT-042: once every frame and read has arrived, the window shows the
\* catalog's launch now and whether it is enabled, across a restart.
HeldCurrent ==
  (reads = {} /\ ~Supersedes(StampOf(win.desc), Now))
    => win.desc.launch = launch /\ win.desc.enabled = Enabled

\* AGENT-037 seen from the window: the gateway only ever keeps a launch the
\* window showed when Enable was pressed.
EnableOnlyShown == stored = 0 \/ stored \in win.shown

\* An Enable always ends: once nothing more is on its way and the window
\* holds the current description, the dialog no longer says "Enabling…".
EnablingEnds ==
  (requests = {} /\ answers = {} /\ reads = {}
   /\ ~Supersedes(StampOf(win.desc), Now))
    => win.phase = "idle"

\* Probes replace this with the negation of a reachable situation.
Witness == TRUE

====
