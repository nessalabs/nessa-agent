---- MODULE ChatImageView ----
\* One window's pasted image bytes and the image focus view.
\* A pasted image is an object URL. The workspace store names it while it is
\* in a composer, on a message in the outbox, or open in the image view; the
\* store's effect revokes a URL in the same step that its last name goes.
\* The window can draw a tile for a URL a moment after it was revoked, so a
\* click can carry any URL ever drawn; opening refuses one that nothing names.
\* An image the conversation holds is read back by reference, never by URL.
EXTENDS FiniteSets, TLC

CONSTANTS Urls, None

VARIABLES composer, outbox, view, drawn, revoked
vars == <<composer, outbox, view, drawn, revoked>>

Sym == Permutations(Urls)

Init ==
  /\ composer = {} /\ outbox = {} /\ view = None
  /\ drawn = {} /\ revoked = {}

ViewNames(v) == IF v \in Urls THEN {v} ELSE {}
Named(c, o, v) == c \cup o \cup ViewNames(v)

Change(c, o, v) ==
  /\ composer' = c /\ outbox' = o /\ view' = v
  /\ revoked' = revoked \cup (Named(composer, outbox, view) \ Named(c, o, v))

Paste(u) ==
  /\ u \notin drawn \cup composer
  /\ Change(composer \cup {u}, outbox, view)
  /\ drawn' = drawn \cup {u}

Remove(u) ==
  /\ u \in composer
  /\ Change(composer \ {u}, outbox, view)
  /\ UNCHANGED drawn

Send(u) ==
  /\ u \in composer
  /\ Change(composer \ {u}, outbox \cup {u}, view)
  /\ UNCHANGED drawn

Held(u) ==
  /\ u \in outbox
  /\ Change(composer, outbox \ {u}, view)
  /\ UNCHANGED drawn

Click(u) ==
  /\ u \in drawn
  /\ IF u \in Named(composer, outbox, view)
     THEN Change(composer, outbox, u)
     ELSE UNCHANGED <<composer, outbox, view, revoked>>
  /\ UNCHANGED drawn

ClickHeld ==
  /\ Change(composer, outbox, "held")
  /\ UNCHANGED drawn

Close ==
  /\ view # None
  /\ Change(composer, outbox, None)
  /\ UNCHANGED drawn

Next ==
  \/ \E u \in Urls: Paste(u) \/ Remove(u) \/ Send(u) \/ Held(u) \/ Click(u)
  \/ ClickHeld \/ Close

\* The image open in the view is never one whose bytes were let go.
ViewedLive == view \in Urls => view \notin revoked
\* A URL nothing names any more has been let go.
NothingKept == \A u \in drawn : u \notin Named(composer, outbox, view) => u \in revoked
\* A URL still named was never let go.
NamedLive == Named(composer, outbox, view) \cap revoked = {}

Spec == Init /\ [][Next]_vars
====
