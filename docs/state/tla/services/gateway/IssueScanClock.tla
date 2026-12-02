---- MODULE IssueScanClock ----
\* Where a GitHub issue scan's start time comes from. GitHub stamps each
\* edit's updated_at on its own clock. A scan lists every issue changed at
\* or after the watermark, as GitHub stands when it runs the query, and its
\* answer carries GitHub's Date, taken no earlier than the query. When the
\* scan has listed everything, the watermark moves to its start less a
\* margin. This machine's clock runs Skew seconds from GitHub's, either way.
EXTENDS Integers, FiniteSets

CONSTANTS MaxT, Margin, Skew, Latency, MaxEdits

VARIABLES g, stamps, followed, wm, phase, listed, began
vars == <<g, stamps, followed, wm, phase, listed, began>>

\* This machine's clock, read at GitHub time t.
Local(t) == t + Skew

Init ==
  /\ g = 0 /\ stamps = {} /\ followed = {} /\ wm = 0
  /\ phase = "idle" /\ listed = {} /\ began = 0

Tick ==
  /\ g < MaxT /\ g' = g + 1
  /\ UNCHANGED <<stamps, followed, wm, phase, listed, began>>

\* A person edits an issue on GitHub: it is stamped with GitHub's clock.
Edit ==
  /\ g \notin stamps /\ Cardinality(stamps) < MaxEdits /\ stamps' = stamps \cup {g}
  /\ UNCHANGED <<g, followed, wm, phase, listed, began>>

\* GitHub runs the query now.
Query ==
  /\ phase = "idle"
  /\ listed' = {s \in stamps : s >= wm}
  /\ began' = g
  /\ phase' = "answering"
  /\ UNCHANGED <<g, stamps, followed, wm>>

\* The answer arrives, its Date header at most Latency after the query. The
\* scan's start is GitHub's Date less the margin.
Arrive ==
  /\ phase = "answering" /\ g <= began + Latency
  /\ followed' = followed \cup listed
  /\ wm' = g - Margin
  /\ phase' = "idle" /\ listed' = {}
  /\ UNCHANGED <<g, stamps, began>>

Next == Tick \/ Edit \/ Query \/ Arrive

Spec == Init /\ [][Next]_vars

\* An edit not yet followed is at or after the watermark, so the next scan
\* lists it.
NoEditLost == \A s \in stamps : s \notin followed => s >= wm
====
