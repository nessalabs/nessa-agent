---- MODULE PageAccess ----
\* Whether a page is public or private, when answers get lost, old answers
\* are given again and another computer changes the page too. The gateway sends
\* a public page's files open and a private page's files locked, and goes by
\* its own record, never by the cloud's word alone.
\*
\* Closing counts in the record from the moment it is asked for. Opening counts
\* once the page is read and is what this move, and only this move, makes it.
\*
\* Requests "a" and "b" each move the page once, or "a" and a first publish do. The person decides on the
\* page as it is, and may repeat a request with its own id at any time, also
\* after the other one. A first publish opens the page as it finds it, so a
\* repeat of it can be a new move: it acts only while nothing asked for later
\* chose the access. The cloud makes a move only on the revision it names,
\* and answers a repeat of a finished one with the old answer.
\*
\* Somebody else's page is built on from here too. It has no record until it is
\* taken in, and then the person says whether they see it public or private.
\* What they saw may be old. They can take it in again and say it again. Only
\* its owner moves it.
EXTENDS Naturals

Reqs == {"a", "b"}
Modes == {"public", "private"}
None == [to |-> "none", at |-> 0]
MaxElsewhere == 1

VARIABLES mode, rev, chosen, last, asked, done, aims, chooser, record, moving, run, elsewhere, leaked, theirs
vars == <<mode, rev, chosen, last, asked, done, aims, chooser, record, moving, run, elsewhere, leaked, theirs>>

\* mode, rev: the cloud's page.
\* last: what the person here asked for last.
\* chosen: what the last thing asked for here made it. Another computer that
\*   makes the very same opening at that revision makes the same choice.
\* asked[r]: saved. What r moves the page to, and the revision it names.
\* done[r]: the cloud made r's move.
\* aims: the revisions at which the first publish asked the cloud to open it.
\* chooser: saved. Whether the first publish chose the access last.
\* record: saved. The gateway's own private or public.
\*   "none" until a page of somebody else is taken in.
\* moving: saved. The opening whose end is not known.
\* run: in memory. The request at work, and whether it was asked before.
\* theirs: the page is somebody else's.
\* leaked: files went out open when the last choice here was private.

Idle == [r |-> "none", again |-> FALSE, move |-> None]

Init ==
  /\ theirs \in BOOLEAN
  /\ rev = 1 /\ chosen = "private" /\ last = None
  /\ asked = [r \in Reqs |-> None]
  /\ done = [r \in Reqs |-> FALSE]
  /\ aims = {} /\ chooser = "other"
  /\ \/ ~theirs /\ record = "private" /\ mode = "private"
     \/ theirs /\ record = "none" /\ mode \in Modes
  /\ moving = None
  /\ run = Idle /\ elsewhere = 0 /\ leaked = FALSE

Made(move) == move # None /\ rev = move.at + 1 /\ mode = move.to
Chosen(move) ==
  IF move = last /\ mode = move.to /\ rev - 1 = move.at THEN move.to ELSE chosen

Start(r, move, again) ==
  /\ IF move.to = "private"
     THEN record' = "private" /\ moving' = None
     ELSE moving' = move /\ UNCHANGED record
  /\ run' = [r |-> r, again |-> again, move |-> move]
  /\ chooser' = IF r = "first" THEN r ELSE "other"
  /\ UNCHANGED <<mode, rev, chosen, done, elsewhere, leaked, theirs>>

\* A page of somebody else is taken in, for the first time or again.
Adopt(shown) ==
  /\ run = Idle /\ theirs
  /\ record' = IF shown = "public" /\ mode = "public" THEN "public" ELSE "private"
  /\ last # [to |-> shown, at |-> 0] \/ record # mode
  /\ last' = [to |-> shown, at |-> 0] /\ chosen' = shown
  /\ UNCHANGED <<mode, rev, asked, done, aims, chooser, moving, run, elsewhere, leaked, theirs>>

First ==
  /\ ~theirs /\ run = Idle /\ mode = "private"
  /\ aims # {} => chooser = "first"
  /\ asked["b"] = None
  /\ LET move == [to |-> "public", at |-> rev]
     IN /\ last' = IF aims = {} \/ chooser = "first" THEN move ELSE last
        /\ Start("first", move, aims # {})
  /\ aims' = aims \cup {rev} /\ UNCHANGED asked

TakeFirst ==
  /\ rev \in aims
  /\ mode' = "public" /\ rev' = rev + 1
  /\ chosen' = IF last = [to |-> "public", at |-> rev] THEN "public" ELSE chosen
  /\ UNCHANGED <<last, asked, done, aims, chooser, record, moving, run, elsewhere, leaked, theirs>>

Ask(r) ==
  /\ ~theirs /\ run = Idle /\ asked[r] = None
  /\ r = "b" => asked["a"] # None /\ aims = {}
  /\ LET move == [to |-> IF mode = "public" THEN "private" ELSE "public", at |-> rev]
     IN /\ asked' = [asked EXCEPT ![r] = move] /\ last' = move
        /\ Start(r, move, FALSE) /\ UNCHANGED aims

\* An opening is sent again only while it is the one that is pending.
Repeat(r) ==
  /\ run = Idle /\ asked[r] # None
  /\ asked[r].to = "public" => moving = asked[r]
  /\ Start(r, asked[r], TRUE) /\ UNCHANGED <<asked, last, aims>>

\* The cloud takes a call, now or late.
Take(r) ==
  /\ asked[r] # None /\ ~done[r] /\ rev = asked[r].at
  /\ mode' = asked[r].to /\ rev' = rev + 1
  /\ chosen' = IF last = asked[r] THEN last.to ELSE chosen
  /\ done' = [done EXCEPT ![r] = TRUE]
  /\ UNCHANGED <<last, asked, aims, chooser, record, moving, run, elsewhere, leaked, theirs>>

\* An answer that the move was made. The first answer is about the page as it
\* is. An answer given again may be old, so the page is read.
Answered ==
  /\ run # Idle
  /\ IF run.r = "first" THEN rev > run.move.at ELSE done[run.r]
  /\ IF ~run.again \/ Made(run.move)
     THEN record' = run.move.to /\ moving' = None
     ELSE UNCHANGED <<record, moving>>
  /\ run' = Idle
  /\ chosen' = Chosen(run.move)
  /\ UNCHANGED <<mode, rev, last, asked, done, aims, chooser, elsewhere, leaked, theirs>>

\* No answer, a refusal, a call that never left, or a restart. A closing stays
\* in the record until the person says more.
Lost ==
  /\ run # Idle /\ run' = Idle
  /\ UNCHANGED <<mode, rev, chosen, last, asked, done, aims, chooser, record, moving, elsewhere, leaked, theirs>>

Elsewhere ==
  /\ elsewhere < MaxElsewhere /\ elsewhere' = elsewhere + 1
  /\ rev' = rev + 1 /\ mode' \in Modes
  /\ chosen' = IF last.to = "public" /\ mode' = "public" /\ last.at = rev
               THEN "public" ELSE chosen
  /\ UNCHANGED <<last, asked, done, aims, chooser, record, moving, run, leaked, theirs>>

\* The person asks for what the page already is: a first publish, or
\* page.setAccess. Nothing is sent, and what was pending no longer counts.
Choose ==
  /\ ~theirs /\ run = Idle /\ last # [to |-> mode, at |-> 0]
  /\ last' = [to |-> mode, at |-> 0] /\ chosen' = mode
  /\ record' = mode /\ moving' = None /\ chooser' = "other"
  /\ UNCHANGED <<mode, rev, asked, done, aims, run, elsewhere, leaked, theirs>>

\* An update. Files go out open only when the record says public and the page
\* is.
Known == IF Made(moving) THEN moving.to ELSE record
Settle ==
  /\ record' = Known
  /\ moving' = IF Made(moving) THEN None ELSE moving
  /\ chosen' = Chosen(moving)

\* Options and taking down change the page's revision too.
Change ==
  /\ record # "none" /\ run = Idle /\ Settle
  /\ elsewhere < MaxElsewhere /\ elsewhere' = elsewhere + 1
  /\ rev' = rev + 1
  /\ UNCHANGED <<mode, last, asked, done, aims, chooser, run, leaked, theirs>>

Publish ==
  /\ run = Idle /\ Known = mode /\ Settle
  /\ leaked' = (leaked \/ (mode = "public" /\ chosen' = "private"))
  /\ UNCHANGED <<mode, rev, last, asked, done, aims, chooser, run, elsewhere, theirs>>

Next ==
  \/ \E r \in Reqs : Ask(r) \/ Repeat(r) \/ Take(r)
  \/ \E shown \in Modes : Adopt(shown)
  \/ First \/ TakeFirst \/ Answered \/ Lost \/ Elsewhere \/ Choose \/ Change \/ Publish

Spec == Init /\ [][Next]_vars

OpenOnlyByChoice == ~leaked
====
