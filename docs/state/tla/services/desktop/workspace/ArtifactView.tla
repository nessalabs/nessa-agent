---- MODULE ArtifactView ----
\* One view of an artifact in the window's focus view (a kind of chat
\* details view; ChatDetailsCard.tla opens and closes it). The view only
\* reads: it shows what the gateway says about the artifact. It sends no
\* commits and owns no request numbers (commits are ArtifactDraft.tla's).
\*
\* The view shows two parts, each from its own read: the newest version
\* (artifacts.get) and the comment list (artifacts.listComments). Each answer
\* carries the artifact's change number when it was served: the gateway
\* counts every change of the artifact (a version, a comment change, the
\* deletion). The view keeps one change number per part and applies an
\* answer only when its number is higher than its own part's, never
\* comparing against the other part. The stream event and the draft owner's
\* answer only make the view read again. That an artifact left a chat is such
\* news too: it was deleted, or only taken out of that chat. After a version
\* read refused artifact_not_found nothing more applies, for either part. Each open shows from nothing (a new view
\* mounts), and a closed view applies nothing, so the model follows one
\* open: closing it would only end the trace.
EXTENDS Naturals

CONSTANTS MaxVer, MaxNotes, MaxAsk, MaxOpens

VARIABLES open, opens, gw, asked, inbox, shown, back, over, dropped
vars == <<open, opens, gw, asked, inbox, shown, back, over, dropped>>

\* gw: the gateway's state: [seq (change number), ver (newest version),
\*   notes (comment changes, counted), gone (deleted)].
\* open, opens: the view is open, and how often it opened.
\* asked: reads this open sent.
\* inbox: what is on its way to the view: [part (version, comments, gone),
\*   s] with s a copy of gw when the answer was served.
\* shown: [vseq, ver, cseq, notes, gone]: each part's change number and
\*   value, and whether the view shows the artifact gone.
\* back: some apply showed an older version or older comments than before,
\*   or applied anything after the view showed the artifact gone.
\* over: some apply took an answer no newer than its own part's number.
\* dropped: an answer newer than its own part was dropped while the view
\*   was open and not gone.

Nothing == [vseq |-> 0, ver |-> 0, cseq |-> 0, notes |-> 0, gone |-> FALSE]

Init ==
  /\ open = FALSE /\ opens = 0 /\ asked = 0
  /\ gw = [seq |-> 1, ver |-> 1, notes |-> 0, gone |-> FALSE]
  /\ inbox = {} /\ shown = Nothing
  /\ back = FALSE /\ over = FALSE /\ dropped = FALSE

OpenView ==
  /\ ~open /\ opens < MaxOpens /\ ~gw.gone
  /\ open' = TRUE /\ opens' = opens + 1 /\ asked' = 0
  /\ shown' = Nothing /\ back' = FALSE /\ over' = FALSE /\ dropped' = FALSE
  /\ UNCHANGED <<gw, inbox>>

\* The view reads one part; the gateway answers with its state now. A
\* version read of a deleted artifact is refused artifact_not_found.
Ask ==
  /\ open /\ ~shown.gone /\ asked < MaxAsk
  /\ asked' = asked + 1
  /\ \E part \in {"version", "comments"} :
       inbox' = inbox \cup
         {[part |-> IF part = "version" /\ gw.gone THEN "gone" ELSE part, s |-> gw]}
  /\ UNCHANGED <<open, opens, gw, shown, back, over, dropped>>

Change(g) ==
  /\ gw' = g
  /\ UNCHANGED <<open, opens, asked, inbox, shown, back, over, dropped>>

NewVersion ==
  /\ ~gw.gone /\ gw.ver < MaxVer
  /\ Change([gw EXCEPT !.seq = @ + 1, !.ver = @ + 1])

NewNote ==
  /\ ~gw.gone /\ gw.notes < MaxNotes
  /\ Change([gw EXCEPT !.seq = @ + 1, !.notes = @ + 1])

\* The artifact left a chat, and the stream says so: news to read again.
\* Controls replace what the view takes that for.
TakenForGone == FALSE

LeftChat(g) ==
  /\ ~gw.gone /\ gw' = g
  /\ shown' = [shown EXCEPT !.gone = @ \/ (open /\ TakenForGone)]
  /\ UNCHANGED <<open, opens, asked, inbox, back, over, dropped>>

Delete == LeftChat([gw EXCEPT !.seq = @ + 1, !.gone = TRUE])
Unlink == LeftChat(gw)

PartSeq(part) == IF part = "version" THEN shown.vseq ELSE shown.cseq

Newer(m) == m.part = "gone" \/ m.s.seq > PartSeq(m.part)

Applied(m) ==
  CASE m.part = "gone" -> [shown EXCEPT !.gone = TRUE]
    [] m.part = "version" -> [shown EXCEPT !.vseq = m.s.seq, !.ver = m.s.ver]
    [] OTHER -> [shown EXCEPT !.cseq = m.s.seq, !.notes = m.s.notes]

OwnSeq(part) == IF part = "version" THEN shown.vseq ELSE shown.cseq

Applies(m) == ~shown.gone /\ Newer(m)

Arrive ==
  /\ open
  /\ \E m \in inbox :
       /\ inbox' = inbox \ {m}
       /\ IF Applies(m)
          THEN LET next == Applied(m) IN
               /\ shown' = next
               /\ back' = (back \/ shown.gone \/ next.ver < shown.ver \/ next.notes < shown.notes)
               /\ over' = (over \/ (m.part # "gone" /\ m.s.seq <= OwnSeq(m.part)))
               /\ UNCHANGED dropped
          ELSE /\ dropped' = (dropped \/ (~shown.gone /\ m.part # "gone"
                                          /\ m.s.seq > OwnSeq(m.part)))
               /\ UNCHANGED <<shown, back, over>>
  /\ UNCHANGED <<open, opens, gw, asked>>

Next == OpenView \/ Ask \/ NewVersion \/ NewNote \/ Delete \/ Unlink \/ Arrive

Spec == Init /\ [][Next]_vars

\* While a view stays open it never shows an older version or older
\* comments than it showed, and once it showed the artifact gone it applies
\* nothing else.
NeverShowsOlderVersion == ~back

\* Each part applies only an answer newer than that part's own number.
OldAnswerNeverOverwrites == ~over

\* An answer newer than its own part is never dropped while the view is open
\* and the artifact not gone: the other part's number does not hold it back.
EachPartKeepsItsOwnOrder == ~dropped

\* An artifact that was only taken out of a chat is not shown as deleted.
GoneIsDeleted == shown.gone => gw.gone

====
