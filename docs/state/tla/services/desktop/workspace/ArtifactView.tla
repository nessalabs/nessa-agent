---- MODULE ArtifactView ----
\* One view of an artifact in the window's focus view (a kind of chat
\* details view; ChatDetailsCard.tla opens and closes it). The view only
\* reads: it shows what the gateway says about the artifact. It sends no
\* commits and owns no request numbers (commits are ArtifactDraft.tla's).
\*
\* What it shows comes from three places, in any order:
\*   - its own reads (artifact.get, on open and on reconnect), answered with
\*     the gateway's state when the read was served;
\*   - the stream event that announces a new version, a comment change, or
\*     the artifact's unpublish (no request number);
\*   - the draft owner, which tells it the version a commit made.
\* Every one carries the artifact's change number: the gateway counts every
\* change of the artifact (a version, a comment change, the unpublish), and
\* the view applies what it receives only when its change number is newer
\* than what it shows. After the unpublish nothing newer can come, so gone
\* stays shown. Each open shows from nothing (it reads); things on their way
\* when the view closed may still arrive.
EXTENDS Naturals

CONSTANTS MaxVer, MaxNotes, MaxAsk, MaxOpens

VARIABLES open, opens, gw, asked, inbox, shown, last, back, over
vars == <<open, opens, gw, asked, inbox, shown, last, back, over>>

\* gw: the gateway's state of the artifact: [seq (change number), ver (its
\*   newest version), notes (its comments, counted), gone (unpublished)].
\* open, opens: the view is open, and how often it opened.
\* asked: reads this open sent.
\* inbox: what is on its way to the view: [from (read, stream, draft), s]
\*   with s a copy of gw at the time.
\* shown: what the view shows (a copy of gw, seq 0 for nothing yet).
\* last: the last thing this open applied (Nothing before the first).
\* back, over: history, kept as two flags: some apply of this open showed
\*   an older version than the one before it, or anything after gone
\*   (back); or applied a change no newer than the one before it (over).

Nothing == [seq |-> 0, ver |-> 0, notes |-> 0, gone |-> FALSE]

Init ==
  /\ open = FALSE /\ opens = 0 /\ asked = 0
  /\ gw = [seq |-> 1, ver |-> 1, notes |-> 0, gone |-> FALSE]
  /\ inbox = {} /\ shown = Nothing /\ last = Nothing /\ back = FALSE /\ over = FALSE

OpenView ==
  /\ ~open /\ opens < MaxOpens /\ ~gw.gone
  /\ open' = TRUE /\ opens' = opens + 1 /\ asked' = 0
  /\ shown' = Nothing /\ last' = Nothing /\ back' = FALSE /\ over' = FALSE
  /\ UNCHANGED <<gw, inbox>>

CloseView ==
  /\ open /\ open' = FALSE
  /\ UNCHANGED <<opens, gw, asked, inbox, shown, last, back, over>>

\* The view reads; the gateway answers with its state now.
Ask ==
  /\ open /\ asked < MaxAsk
  /\ asked' = asked + 1
  /\ inbox' = inbox \cup {[from |-> "read", s |-> gw]}
  /\ UNCHANGED <<open, opens, gw, shown, last, back, over>>

\* A change at the gateway. The stream announces it to an open view; a
\* person's commit is also told to the view by the draft owner.
Change(g, by) ==
  /\ gw' = g
  /\ inbox' = inbox
       \cup (IF open THEN {[from |-> "stream", s |-> g]} ELSE {})
       \cup (IF by = "draft" THEN {[from |-> "draft", s |-> g]} ELSE {})
  /\ UNCHANGED <<open, opens, asked, shown, last, back, over>>

NewVersion ==
  /\ ~gw.gone /\ gw.ver < MaxVer
  /\ \E by \in {"other", "draft"} :
       Change([gw EXCEPT !.seq = @ + 1, !.ver = @ + 1], by)

NewNote ==
  /\ ~gw.gone /\ gw.notes < MaxNotes
  /\ Change([gw EXCEPT !.seq = @ + 1, !.notes = @ + 1], "other")

Unpublish ==
  /\ ~gw.gone
  /\ Change([gw EXCEPT !.seq = @ + 1, !.gone = TRUE], "other")

\* Something arrives. The view applies it when it is open and the change is
\* newer than what it shows; otherwise it is dropped.
Newer(m) == m.s.seq > shown.seq

Arrive ==
  /\ \E m \in inbox :
       /\ inbox' = inbox \ {m}
       /\ IF open /\ Newer(m)
          THEN /\ shown' = m.s
               /\ last' = m.s
               /\ back' = (back \/ (last.seq > 0 /\ (m.s.ver < last.ver \/ (last.gone /\ ~m.s.gone))))
               /\ over' = (over \/ m.s.seq <= last.seq)
          ELSE UNCHANGED <<shown, last, back, over>>
  /\ UNCHANGED <<open, opens, gw, asked>>

Next == OpenView \/ CloseView \/ Ask \/ NewVersion \/ NewNote \/ Unpublish \/ Arrive

Spec == Init /\ [][Next]_vars

\* While a view stays open it never shows a version older than one it
\* showed, and once it showed the artifact gone it shows nothing else.
NeverShowsOlderVersion == ~back

\* Nothing older replaces what the view shows: everything it applies is the
\* gateway's state at a later change than what it showed (so an old read
\* answer never brings back older comments either).
OldAnswerNeverOverwrites == ~over
====
