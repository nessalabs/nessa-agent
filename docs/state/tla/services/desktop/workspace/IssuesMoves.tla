---- MODULE IssuesMoves ----
\* The person's moves on the board. A dragged card is drawn from its own
\* pending move until that move's answer comes; a card with a pending move
\* cannot be dragged again; an answer clears only its own card. Frames keep
\* arriving meanwhile, so an answer can land after something newer. The peek
\* is open on issue 1: it shows the description and newest entries from its
\* own reads, and reads again when the card moves past what it shows; two
\* reads can be out at once and answer in either order.
EXTENDS Naturals, FiniteSets

CONSTANTS MaxVer
Issues == {1, 2}
Max(a, b) == IF a >= b THEN a ELSE b
\* Issue 2 needs one move only; its cap keeps the broken models small.
Cap(i) == IF i = 1 THEN MaxVer ELSE 2

VARIABLES ver, phase, held, high, reqs, overlay, detail, dhigh, dreads
vars == <<ver, phase, held, high, reqs, overlay, detail, dhigh, dreads>>

\* Whether a read already out will bring the peek up to version v.
Covered(v, out) == \E s \in out: s >= v
\* Ask the peek's issue again when its card is newer than the peek and no
\* read out covers it.
Ask(h1, shown, out) ==
  IF h1 > shown /\ ~Covered(h1, out) /\ Cardinality(out) < 2
  THEN out \cup {ver[1]} ELSE out

\* Every write to the held copy keeps the newest version seen.
Hold(h) ==
  /\ held' = h /\ high' = [i \in Issues |-> Max(high[i], h[i])]
  /\ dreads' = Ask(h[1], detail, dreads)
Newer(i, v) == [held EXCEPT ![i] = Max(held[i], v)]

Init ==
  /\ ver = [i \in Issues |-> 1] /\ phase = "Live"
  /\ held = ver /\ high = ver /\ reqs = {} /\ overlay = {}
  /\ detail = 1 /\ dhigh = 1 /\ dreads = {}

\* Someone else changes issue 1.
Change ==
  /\ ver[1] < Cap(1) /\ ver' = [ver EXCEPT ![1] = ver[1] + 1]
  /\ UNCHANGED <<phase, held, high, reqs, overlay, detail, dhigh, dreads>>

\* A frame on the live feed brings the issue as it stands.
Frame(i) ==
  /\ phase = "Live"
  /\ Hold(Newer(i, ver[i]))
  /\ UNCHANGED <<ver, phase, reqs, overlay, detail, dhigh>>

\* The person drags a card that has no move waiting.
Move(i) ==
  /\ phase = "Live" /\ i \notin overlay /\ Cardinality(reqs) < 2
  /\ reqs' = reqs \cup {[i |-> i, base |-> held[i], st |-> "sent", v |-> 0]}
  /\ overlay' = overlay \cup {i}
  /\ UNCHANGED <<ver, phase, held, high, detail, dhigh, dreads>>

\* The gateway takes a move only from the version it was based on.
Serve(r) ==
  /\ r.st = "sent"
  /\ IF ver[r.i] = r.base /\ ver[r.i] < Cap(r.i)
     THEN /\ ver' = [ver EXCEPT ![r.i] = ver[r.i] + 1]
          /\ reqs' = (reqs \ {r}) \cup {[r EXCEPT !.st = "ok", !.v = ver[r.i] + 1]}
     ELSE /\ reqs' = (reqs \ {r}) \cup {[r EXCEPT !.st = "no"]}
          /\ UNCHANGED ver
  /\ UNCHANGED <<phase, held, high, overlay, detail, dhigh, dreads>>

\* The answer clears its own card's pending move, taken or refused.
Answer(r) ==
  /\ r.st # "sent"
  /\ reqs' = reqs \ {r}
  /\ overlay' = overlay \ {r.i}
  /\ IF r.st = "ok" THEN Hold(Newer(r.i, r.v)) ELSE UNCHANGED <<held, high, dreads>>
  /\ UNCHANGED <<ver, phase, detail, dhigh>>

\* The connection drops: answers in flight are lost, and their cards go back.
\* Nothing is sent again by itself; the feed shows whether a move landed.
\* Reopening the feed is the feed model's (IssuesView.tla).
Drop ==
  /\ phase = "Live"
  /\ phase' = "Down" /\ reqs' = {} /\ overlay' = {}
  /\ UNCHANGED <<ver, held, high, detail, dhigh, dreads>>

\* A peek read answers: kept only if newer than what the peek shows, and
\* asked again if the card has moved past it meanwhile.
PeekAnswer(s) ==
  /\ detail' = Max(detail, s) /\ dhigh' = Max(dhigh, Max(detail, s))
  /\ dreads' = Ask(held[1], Max(detail, s), dreads \ {s})
  /\ UNCHANGED <<ver, phase, held, high, reqs, overlay>>

Next ==
  \/ \E s \in dreads: PeekAnswer(s)
  \/ Change \/ Drop
  \/ Frame(1) \/ \E i \in Issues: Move(i)
  \/ \E r \in reqs: Serve(r) \/ Answer(r)

\* Nothing held is older than what was shown.
NeverBackwards == \A i \in Issues: held[i] = high[i]
\* The held copy holds nothing newer than the store: a drag never writes it.
HeldIsReal == \A i \in Issues: held[i] <= ver[i]
\* A card is drawn moved only while one of its moves waits.
OverlayHasRequest == \A i \in overlay: \E r \in reqs: r.i = i
\* Every move that waits is drawn on its card.
PendingIsShown == \A r \in reqs: r.i \in overlay
\* The peek never shows an older read than it showed before.
PeekNeverBackwards == detail = dhigh
\* While live, the peek is as new as its card, or a read of it is out.
PeekFollows == (phase = "Live" /\ dreads = {}) => detail >= held[1]

Spec == Init /\ [][Next]_vars
====
