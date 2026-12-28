---- MODULE DesktopFailureToasts ----
\* The desktop window's failure toasts: one store raises, folds, holds and
\* closes them, and one timer closes the soonest when its time is up.
\*
\* A failure has a key. A failure whose key is already shown folds into that
\* toast: its version goes up, its countdown starts again and it moves to the
\* front. Otherwise it is a new toast at the front, and the oldest leaves once
\* more than Kept are kept. A failure with something the person has to see
\* stays: it has no countdown, does not count towards Kept, and only a close
\* takes it away. While any hold is on (the pointer is over the
\* stack, the window is hidden) every countdown stands still; when the last
\* hold ends they all run again from where they stood.
\*
\* In the code a toast is named by an id and a version. Here a raise of a key
\* always takes the next number for that key, so (key, version) names one
\* raise just as (id, version) does. Time is kept as what is left: a tick
\* takes one from every running countdown and from every timer.
\*
\* The store asks for one timer, for the soonest deadline, after each event
\* and cancels the one before. The model does not rely on that cancel: every
\* timer asked for stays in `timers` until it fires, so a timer for an
\* earlier version or an earlier countdown can land late. An expiry names
\* the toast's key and version; it closes the toast only when the version
\* matches, the toast is running and its countdown has run out.
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS Keys, Kept, Shown, MaxRaise

CONSTANT ToSee  \* the keys whose failures have something the person has to see

CONSTANT Reasons  \* why the countdowns may stand still: the pointer is over the stack, the window is hidden

VARIABLES
  toasts,   \* oldest first: key, version, left, running, and ran: the ticks it
            \* has run since its last raise, kept apart from left for the rules
  holds,    \* the holds on now
  raised,   \* raises so far, which also numbers each raise
  timers,   \* every timer asked for and not yet fired: key, version, in
  ghost     \* last: the key raised last, while it is still in front;
            \* early, held: a timer closed a toast before its time, or on hold;
            \* unseen: a toast that stays went without being closed

vars == <<toasts, holds, raised, timers, ghost>>

Indices == 1..Len(toasts)

Without(s, i) == SubSeq(s, 1, i - 1) \o SubSeq(s, i + 1, Len(s))

Passing(s) == {i \in 1..Len(s) : s[i].key \notin ToSee}

Oldest(is) == CHOOSE i \in is : \A j \in is : i <= j

Newest(s) == IF Cardinality(Passing(s)) > Kept THEN Without(s, Oldest(Passing(s))) ELSE s

Staying(ts) == {ts[i].key : i \in 1..Len(ts)} \cap ToSee

Running(ts) == {i \in 1..Len(ts) : ts[i].running /\ ts[i].key \notin ToSee}

Soonest(ts) == {i \in Running(ts) : \A j \in Running(ts) : ts[i].left <= ts[j].left}

TimerFor(t) == [key |-> t.key, version |-> t.version, in |-> t.left]

\* The store's timer for the soonest running deadline, added to those still out.
Schedule(out, ts) ==
  IF Soonest(ts) = {} THEN out
  ELSE out \cup {TimerFor(ts[CHOOSE i \in Soonest(ts) : TRUE])}

Init ==
  /\ toasts = <<>>
  /\ holds = {}
  /\ raised = 0
  /\ timers = {}
  /\ ghost = [last |-> "none", early |-> FALSE, held |-> FALSE, unseen |-> FALSE]

Raise(k) ==
  /\ raised < MaxRaise
  /\ LET same == {i \in Indices : toasts[i].key = k}
         fresh == [key |-> k, version |-> raised + 1, left |-> Shown, running |-> holds = {}, ran |-> 0]
         next == IF same = {} THEN Newest(Append(toasts, fresh))
                 ELSE Append(Without(toasts, CHOOSE i \in same : TRUE), fresh)
     IN /\ toasts' = next
        /\ timers' = Schedule(timers, next)
        /\ ghost' = [ghost EXCEPT !.last = k, !.unseen = @ \/ ~(Staying(toasts) \subseteq Staying(next))]
  /\ raised' = raised + 1
  /\ UNCHANGED holds

Close(i) ==
  /\ LET next == Without(toasts, i)
     IN /\ toasts' = next
        /\ timers' = Schedule(timers, next)
  /\ ghost' = [ghost EXCEPT !.last = IF i = Len(toasts) THEN "none" ELSE @]
  /\ UNCHANGED <<holds, raised>>

Hold(r) ==
  /\ r \notin holds
  /\ holds' = holds \cup {r}
  /\ LET next == [i \in Indices |-> [toasts[i] EXCEPT !.running = FALSE]]
     IN /\ toasts' = next
        /\ timers' = Schedule(timers, next)
  /\ UNCHANGED <<raised, ghost>>

Release(r) ==
  /\ r \in holds
  /\ holds' = holds \ {r}
  /\ LET next == IF holds' = {} THEN [i \in Indices |-> [toasts[i] EXCEPT !.running = TRUE]]
                 ELSE toasts
     IN /\ toasts' = next
        /\ timers' = Schedule(timers, next)
  /\ UNCHANGED <<raised, ghost>>

Less(n) == IF n > 0 THEN n - 1 ELSE 0

\* Time passes while something is still counting.
Tick ==
  /\ \/ \E i \in Running(toasts) : toasts[i].left > 0
     \/ \E f \in timers : f.in > 0
  /\ toasts' = [i \in Indices |->
                  IF holds = {} /\ toasts[i].key \notin ToSee
                  THEN [toasts[i] EXCEPT !.left = IF toasts[i].running THEN Less(@) ELSE @,
                                         !.ran = IF @ < Shown THEN @ + 1 ELSE @]
                  ELSE toasts[i]]
  /\ timers' = {[f EXCEPT !.in = Less(@)] : f \in timers}
  /\ UNCHANGED <<holds, raised, ghost>>

\* Whether the reducer closes toast t for the expiry of timer f.
Expires(t, f) == t.key \notin ToSee /\ t.version = f.version /\ t.running /\ t.left = 0

Fire(f) ==
  /\ f.in = 0
  /\ LET hit == {i \in Indices : toasts[i].key = f.key}
         i == CHOOSE j \in hit : TRUE
         gone == hit # {} /\ Expires(toasts[i], f)
         next == IF gone THEN Without(toasts, i) ELSE toasts
     IN /\ toasts' = next
        /\ timers' = Schedule(timers \ {f}, next)
        /\ ghost' = [ghost EXCEPT
                       !.last = IF gone /\ i = Len(toasts) THEN "none" ELSE @,
                       !.unseen = @ \/ (gone /\ f.key \in ToSee),
                       !.early = @ \/ (gone /\ toasts[i].ran < Shown),
                       !.held = @ \/ (gone /\ holds # {})]
  /\ UNCHANGED <<holds, raised>>

Next ==
  \/ \E k \in Keys : Raise(k)
  \/ \E i \in Indices : Close(i)
  \/ \E r \in Reasons : Hold(r) \/ Release(r)
  \/ Tick
  \/ \E f \in timers : Fire(f)

Spec == Init /\ [][Next]_vars

\* Which key or hold is which does not matter: TLC checks one of each mirror image.
Symmetry == Permutations(Keys \ ToSee) \cup Permutations(Reasons)

\* ——— Rules ———

TypeOK ==
  /\ \A i \in Indices :
       toasts[i] \in [key: Keys, version: 1..MaxRaise, left: 0..Shown, running: BOOLEAN, ran: 0..Shown]
  /\ holds \subseteq Reasons
  /\ raised \in 0..MaxRaise
  /\ timers \subseteq [key: Keys, version: 1..MaxRaise, in: 0..Shown]

\* TOAST-001: one toast per failure key, never more than Kept that close by themselves.
OneToastPerKey ==
  /\ \A i, j \in Indices : i # j => toasts[i].key # toasts[j].key
  /\ Cardinality(Passing(toasts)) <= Kept

\* TOAST-001: the failure raised last is in front until it is closed.
LastRaisedInFront ==
  ghost.last # "none" => Len(toasts) > 0 /\ toasts[Len(toasts)].key = ghost.last

\* TOAST-001: while anything holds no countdown runs, and once nothing holds all run.
HeldStandsStill ==
  /\ holds # {} => \A i \in Indices : ~toasts[i].running
  /\ holds = {} => \A i \in Indices : toasts[i].running

\* TOAST-001: a timer never closes a toast before it has run its full time
\* since its last raise, counted from the holds alone and apart from the
\* countdown the code keeps, or while it is held, however late a timer lands.
NeverEarly == ~ghost.early /\ ~ghost.held

\* TOAST-001: every running toast will be closed: the soonest has a timer
\* for its version that is due no later than it is.
SoonestHasTimer ==
  Soonest(toasts) # {} =>
    \E i \in Soonest(toasts) :
      \E f \in timers :
        f.key = toasts[i].key /\ f.version = toasts[i].version /\ f.in <= toasts[i].left

\* TOAST-001: a toast that has to be seen goes only when it is closed.
StaysUntilClosed == ~ghost.unseen

Witness == TRUE
====
