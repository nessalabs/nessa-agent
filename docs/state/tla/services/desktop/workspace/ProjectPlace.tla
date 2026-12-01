---- MODULE ProjectPlace ----
\* Where a project's new sessions start, and switching it while sessions work.
\* The root channel on the Mac's gateway owns the fact: `home` (mac or box)
\* with a version, changed only by a compare-and-set commit. Two surfaces
\* (the window and another one) can each pick a place. A pick to the box
\* runs steps whose answers come back late, in any order, or never: make or
\* find the person's box (`ensure`), make the project's twin channel on it,
\* then commit. Every answer carries the pick's version; an older one changes
\* nothing. Box and twin creation are idempotent and harmless to repeat; the
\* commit is the only step that decides anything, and a surface has at most
\* one commit out. Sessions start on the home a surface last read, and never
\* change gateway. The twin is made with a copy of the root's folder before
\* any commit can name it: the window carries the copy from the Mac's
\* gateway to the box's as part of the twin step, and the box takes it
\* once. Drafts and the coordinator chat are ProjectPlaceStarts.tla.
EXTENDS Naturals, FiniteSets

CONSTANTS MaxVer
\* The window is modeled; another surface (the phone, a second window) is
\* the environment's Elsewhere step, which commits like any client.
Surfaces == {"window"}
Places == {"mac", "box"}

\* seeded: the box twin's folder holds the copy of the root's.
VARIABLES home, ver, boxes, twins, started, view, pick, jobs, moved, seeded
vars == <<home, ver, boxes, twins, started, view, pick, jobs, moved, seeded>>

\* pick[s]: the surface's switch in progress.
\*   phase: settled | moving | committing | failed
\*   v: the version of its latest pick; target: where that pick goes
\*   queued: a place picked while a commit was out, started when it answers
Idle == [phase |-> "settled", v |-> 0, target |-> "mac", queued |-> "none"]

Init ==
  /\ home = "mac" /\ ver = 0 /\ boxes = 0 /\ twins = 0 /\ started = {}
  /\ view = [s \in Surfaces |-> [home |-> "mac", ver |-> 0]]
  /\ pick = [s \in Surfaces |-> Idle]
  /\ jobs = {} /\ moved = FALSE /\ seeded = FALSE

\* A commit carries the version of the root its surface read when it sent it.
Job(s, k, v, t) ==
  [s |-> s, kind |-> k, v |-> v, t |-> t, ans |-> "none",
   base |-> IF k = "commit" THEN view[s].ver ELSE 0]

\* The first step of a pick: the box needs a box and a twin; the Mac needs
\* only the commit (the root is the Mac's own channel).
NewPick(t, v) ==
  [phase |-> IF t = "box" THEN "moving" ELSE "committing",
   v |-> v, target |-> t, queued |-> "none"]
FirstJob(s, t, v) == Job(s, IF t = "box" THEN "ensure" ELSE "commit", v, t)

\* The person picks a place on a surface. While that surface's commit is
\* out, the pick waits for it instead of racing it. (At most two jobs are
\* out at once, which keeps the model small and still lets an older pick's
\* answer arrive after a newer pick.)
Pick(s, t) ==
  /\ pick[s].v < MaxVer /\ Cardinality(jobs) < 2
  /\ IF pick[s].phase = "committing"
     THEN /\ pick' = [pick EXCEPT ![s].queued = t]
          /\ UNCHANGED jobs
     ELSE /\ pick' = [pick EXCEPT ![s] = NewPick(t, pick[s].v + 1)]
          /\ jobs' = jobs \cup {FirstJob(s, t, pick[s].v + 1)}
  /\ UNCHANGED <<home, ver, boxes, twins, started, view, moved, seeded>>

\* The local gateway answers `cloud.boxes.ensure` under one lock per cloud:
\* the person's box if there is one, else a new one.
ServeEnsure(j) ==
  /\ j.kind = "ensure" /\ j.ans = "none"
  /\ boxes' = IF boxes = 0 THEN 1 ELSE boxes
  /\ jobs' = (jobs \ {j}) \cup {[j EXCEPT !.ans = "ok"]}
  /\ UNCHANGED <<home, ver, twins, started, view, pick, moved, seeded>>

\* The box gateway answers `channel.create` with the twin's request id:
\* asked again, it is the same channel. The same step then carries the copy
\* of the root's folder from the Mac's gateway into the twin's folder, which
\* the box takes once (asked again, it keeps the copy it has); the step
\* answers only after both.
ServeTwin(j) ==
  /\ j.kind = "twin" /\ j.ans = "none" /\ boxes > 0
  /\ twins' = IF twins = 0 THEN 1 ELSE twins
  /\ seeded' = TRUE
  /\ jobs' = (jobs \ {j}) \cup {[j EXCEPT !.ans = "ok"]}
  /\ UNCHANGED <<home, ver, boxes, started, view, pick, moved>>

\* The Mac gateway answers `channel.setHome`: taken only from the version the
\* surface read when it sent it, and only to a box twin that exists. It
\* cannot see the box's folder: that the twin holds the copy is the twin
\* step's to make true before any commit names it.
ServeCommit(j) ==
  /\ j.kind = "commit" /\ j.ans = "none"
  /\ IF ver = j.base /\ ver < MaxVer /\ (j.t = "mac" \/ twins > 0)
     THEN /\ home' = j.t /\ ver' = ver + 1
          /\ jobs' = (jobs \ {j}) \cup {[j EXCEPT !.ans = "ok"]}
     ELSE /\ jobs' = (jobs \ {j}) \cup {[j EXCEPT !.ans = "refused"]}
          /\ UNCHANGED <<home, ver>>
  /\ UNCHANGED <<boxes, twins, started, view, pick, moved, seeded>>

\* An answer reaches its surface. One from an older pick changes nothing,
\* except a commit's, which always ends the commit the surface waits on.
Answer(j) ==
  /\ j.ans # "none"
  /\ LET p == pick[j.s] IN
     IF j.kind = "commit"
     THEN IF p.queued # "none"
          THEN /\ pick' = [pick EXCEPT ![j.s] = NewPick(p.queued, p.v + 1)]
               /\ jobs' = (jobs \ {j}) \cup {FirstJob(j.s, p.queued, p.v + 1)}
          ELSE /\ pick' = [pick EXCEPT ![j.s].phase =
                    IF j.v = p.v /\ j.ans = "ok" THEN "settled"
                    ELSE IF j.v = p.v THEN "failed" ELSE p.phase]
               /\ jobs' = jobs \ {j}
     ELSE IF j.v # p.v \/ p.phase # "moving"
     THEN /\ jobs' = jobs \ {j} /\ UNCHANGED pick
     ELSE IF j.ans # "ok"
     THEN /\ pick' = [pick EXCEPT ![j.s].phase = "failed"] /\ jobs' = jobs \ {j}
     ELSE IF j.kind = "ensure"
     THEN /\ jobs' = (jobs \ {j}) \cup {Job(j.s, "twin", j.v, j.t)} /\ UNCHANGED pick
     ELSE /\ pick' = [pick EXCEPT ![j.s].phase = "committing"]
          /\ jobs' = (jobs \ {j}) \cup {Job(j.s, "commit", j.v, j.t)}
  /\ UNCHANGED <<home, ver, boxes, twins, started, view, moved, seeded>>

\* A step fails, or a commit's reply is lost on the way back after it
\* landed (a lost box or twin reply is the same as a failure: both steps
\* are asked again by the next pick). The surface takes it as failed; a commit that landed anyway
\* shows up when the surface next reads the root.
Lose(j) ==
  /\ (j.ans = "none" \/ (j.ans = "ok" /\ j.kind = "commit"))
  /\ jobs' = (jobs \ {j}) \cup {[j EXCEPT !.ans = "failed"]}
  /\ UNCHANGED <<home, ver, boxes, twins, started, view, pick, moved, seeded>>

\* A surface reads the root channel (a frame or a list). It keeps the newer.
Read(s) ==
  /\ view[s].ver < ver
  /\ view' = [view EXCEPT ![s] = [home |-> home, ver |-> ver]]
  /\ UNCHANGED <<home, ver, boxes, twins, started, pick, jobs, moved, seeded>>

\* The person starts a session on a surface: it goes to the home that
\* surface last read, and stays on that gateway for good.
\* Only a start on the box is kept: a start on the Mac's own root channel
\* always has a channel.
Start(s) ==
  /\ view[s].home = "box" /\ started = {}
  /\ started' = IF twins > 0 THEN {"twin"} ELSE {"nowhere"}
  /\ UNCHANGED <<home, ver, boxes, twins, view, pick, jobs, moved, seeded>>

\* Another surface switches the project once: the gateway takes it like any
\* commit, to the Mac or to a twin that exists, which it copied the folder
\* into first.
Elsewhere(t) ==
  /\ ver = 0 /\ home # t /\ (t = "mac" \/ (twins > 0 /\ seeded))
  /\ home' = t /\ ver' = ver + 1 /\ moved' = TRUE
  /\ UNCHANGED <<boxes, twins, started, view, pick, jobs, seeded>>

\* The person deletes the box in Settings. The Mac gateway refuses while a
\* project's home is on it; a deleted box takes its twins with it.
\* The window deletes it, so it has read the root first.
DeleteBox ==
  /\ boxes > 0 /\ home # "box" /\ \A s \in Surfaces: view[s].ver = ver
  /\ boxes' = 0 /\ twins' = 0 /\ seeded' = FALSE
  /\ UNCHANGED <<home, ver, started, view, pick, jobs, moved>>

Next ==
  \/ \E t \in Places: Elsewhere(t)
  \/ DeleteBox
  \/ \E s \in Surfaces, t \in Places: Pick(s, t)
  \/ \E j \in jobs: ServeEnsure(j) \/ ServeTwin(j) \/ ServeCommit(j) \/ Answer(j) \/ Lose(j)
  \/ \E s \in Surfaces: Read(s) \/ Start(s)

\* At most one box and one twin, however often a step is asked again.
OneBox == boxes <= 1
OneTwin == twins <= 1
\* The home is a channel that exists.
HomeExists == home = "box" => twins = 1
\* A session only ever starts in a channel that exists.
SessionsInChannels == "nowhere" \notin started
\* A home on a box always holds the copy of the project's folder, so a
\* session started there never starts in an empty one.
HomeHasFiles == home = "box" => seeded
\* A surface never shows a version the gateway has not reached.
ViewNeverAhead == \A s \in Surfaces: view[s].ver <= ver
\* A surface has at most one commit out.
OneCommit == \A s \in Surfaces:
  Cardinality({j \in jobs: j.s = s /\ j.kind = "commit"}) <= 1
\* A settled surface whose view is current shows the gateway's home.
SettledShowsHome == \A s \in Surfaces:
  (pick[s].phase = "settled" /\ view[s].ver = ver) => view[s].home = home

\* With nothing else switching it, the last pick that settled is the home.
LastPickWins == \A s \in Surfaces:
  (pick[s].phase = "settled" /\ pick[s].v > 0 /\ jobs = {} /\ ~moved)
    => home = pick[s].target

Spec == Init /\ [][Next]_vars
====
