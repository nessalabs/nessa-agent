---- MODULE PageAccess ----
\* Who can open a page, when answers get lost, old answers are given again and
\* another computer changes the page too: everyone, whoever has its link, or
\* only the people on its list. The gateway sends a public page's files open,
\* a link page's files locked with the key that is in its link, and a private
\* page's files locked with the key of its room. It goes by its own record,
\* never by the cloud's word alone.
\*
\* Closing counts in the record from the moment it is asked for. Opening counts
\* once the page is read and is what this move, and only this move, makes it.
\* A move to the link is both: what was public is closed at once, and the link
\* counts once it is seen.
\*
\* Requests "a" and "b" each move the page once, or "a" and a first publish do. The person decides on the
\* page as it is, and may repeat a request with its own id at any time, also
\* after the other one. A first publish opens the page as it finds it, so a
\* repeat of it can be a new move: it acts only while nothing asked for later
\* chose the access. To keep the model small, a first publish comes before "a",
\* and only closing the page follows it. The cloud makes a move only on the revision it names,
\* and answers a repeat of a finished one with the old answer.
\*
\* Somebody else's page is built on from here too. It has no record until it is
\* taken in, and then the person says whether they see it public or private.
\* What they saw may be old. They can take it in again and say it again. Only
\* its owner moves it.
EXTENDS Naturals

Reqs == {"a", "b"}
Modes == {"public", "link", "private"}
Openings == Modes \ {"private"}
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
\* aims: the moves by which the first publish asked the cloud to open it, and
\*   which of them the cloud made.
\* chooser: saved. Whether the first publish chose the access last.
\* record: saved. The gateway's own private or public.
\*   "none" until a page of somebody else is taken in.
\* moving: saved. The opening whose end is not known.
\* run: in memory. The request at work, and whether it was asked before.
\* theirs: the page is somebody else's.
\* leaked: files went out for more people than the last choice here allows.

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
  /\ record' = IF move.to = "public" THEN record ELSE "private"
  /\ moving' = IF move.to = "private" THEN None ELSE move
  /\ run' = [r |-> r, again |-> again, move |-> move]
  /\ chooser' = IF r = "first" THEN r ELSE "other"
  /\ UNCHANGED <<mode, rev, chosen, done, elsewhere, leaked, theirs>>

\* A page of somebody else is taken in, for the first time or again.
Adopt(shown) ==
  /\ run = Idle /\ theirs
  /\ record' = IF shown = mode THEN mode ELSE "private"
  /\ chosen # shown \/ record # mode
  /\ last' = None /\ chosen' = shown
  /\ UNCHANGED <<mode, rev, asked, done, aims, chooser, moving, run, elsewhere, leaked, theirs>>

Aim(move, made) == [to |-> move.to, at |-> move.at, made |-> made]

First ==
  /\ ~theirs /\ run = Idle /\ mode = "private"
  /\ aims # {} => chooser = "first"
  /\ asked["b"] = None /\ (aims = {} => asked["a"] = None)
  /\ \E to \in Openings :
       LET move == [to |-> to, at |-> rev]
       IN /\ \A aim \in aims : aim.to = to
          /\ last' = IF aims = {} \/ chooser = "first" THEN move ELSE last
          /\ Start("first", move, aims # {})
          /\ aims' = aims \cup {Aim(move, FALSE)}
  /\ UNCHANGED asked

TakeFirst ==
  /\ \E move \in [to : Openings, at : {rev}] :
       /\ Aim(move, FALSE) \in aims /\ mode' = move.to
       /\ aims' = (aims \ {Aim(move, FALSE)}) \cup {Aim(move, TRUE)}
       /\ chosen' = IF last = move THEN move.to ELSE chosen
  /\ rev' = rev + 1
  /\ UNCHANGED <<last, asked, done, chooser, record, moving, run, elsewhere, leaked, theirs>>

Ask(r) ==
  /\ ~theirs /\ run = Idle /\ asked[r] = None
  /\ r = "b" => asked["a"] # None /\ aims = {}
  /\ \E to \in IF aims = {} THEN Modes \ {mode} ELSE {"private"} \ {mode} :
       LET move == [to |-> to, at |-> rev]
       IN /\ asked' = [asked EXCEPT ![r] = move] /\ last' = move
          /\ Start(r, move, FALSE)
  /\ UNCHANGED aims

\* An opening is sent again only while it is the one that is pending.
Repeat(r) ==
  /\ run = Idle /\ asked[r] # None
  /\ asked[r].to \in Openings => moving = asked[r]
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
  /\ IF run.r = "first" THEN Aim(run.move, TRUE) \in aims ELSE done[run.r]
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
  /\ chosen' = IF last.to = mode' /\ mode' \in Openings /\ last.at = rev
               THEN mode' ELSE chosen
  /\ UNCHANGED <<last, asked, done, aims, chooser, record, moving, run, leaked, theirs>>

\* The person asks for what the page already is: a first publish, or
\* pages.setAccess. Nothing is sent, and what was pending no longer counts.
Choose ==
  /\ ~theirs /\ run = Idle /\ asked["b"] = None
  /\ <<record, chosen, moving, chooser, last>> # <<mode, mode, None, "other", None>>
  /\ last' = None /\ chosen' = mode
  /\ record' = mode /\ moving' = None /\ chooser' = "other"
  /\ UNCHANGED <<mode, rev, asked, done, aims, run, elsewhere, leaked, theirs>>

\* An update. Files go out open only when the record says public and the page
\* is, and with the key that is in the link only when both say so.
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
  /\ leaked' = (leaked \/ (mode = "public" /\ chosen' # "public")
                      \/ (mode = "link" /\ chosen' = "private"))
  /\ UNCHANGED <<mode, rev, last, asked, done, aims, chooser, run, elsewhere, theirs>>

Next ==
  \/ \E r \in Reqs : Ask(r) \/ Repeat(r) \/ Take(r)
  \/ \E shown \in Modes : Adopt(shown)
  \/ First \/ TakeFirst \/ Answered \/ Lost \/ Elsewhere \/ Choose \/ Change \/ Publish

Spec == Init /\ [][Next]_vars

OpenOnlyByChoice == ~leaked
====
