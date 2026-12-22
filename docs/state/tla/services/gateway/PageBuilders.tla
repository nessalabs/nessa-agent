---- MODULE PageBuilders ----
\* One app, me with an artifact of my own, and another builder. I edit,
\* publish, and take the live version in, one step at a time, and can stop
\* between any two steps. Of the other builder only their publishes show, each
\* made over what is live. Content is the set of edits in it, and two things
\* with the same content are the same bytes.
EXTENDS Naturals, Sequences, TLC

CONSTANTS MaxVersions, MaxTheirs, MaxMine, MaxStops

VARIABLES page, vers, known, taken, op, count, once, hid
vars == <<page, vers, known, taken, op, count, once, hid>>

\* page.rels: each release's content c, and whether it is mine. page.live: the
\* one visitors get. page.was: those that were ever live, which the service
\* keeps. page.rev: the change number. vers: my artifact's versions. known:
\* the releases whose bytes I wrote down. taken: those of them I took in from
\* someone else. op: the one thing I am doing, with the version, release and
\* change number it began with. Ghosts: once: every edit that was ever live.
\* hid: the live version was taken in, unasked, over work nobody published.

Idle == [k |-> "idle", v |-> 0, r |-> 0, n |-> 0]

Init ==
  /\ page = [rels |-> <<[c |-> {1}, mine |-> TRUE]>>, live |-> 1, was |-> {1}, rev |-> 1]
  /\ vers = <<{1}>> /\ known = {1} /\ taken = {} /\ op = Idle
  /\ count = [mine |-> 0, theirs |-> 0, stops |-> 0] /\ once = {1} /\ hid = FALSE

Newest == Len(vers)
Content(r) == page.rels[r].c

\* Controls replace these.
Floor(v) == \E r \in taken : vers[v] = Content(r)
Has(v, r) ==
  /\ r \in known
  /\ \E w \in 1..v : vers[w] = Content(r) /\ \A x \in (w + 1)..v : ~Floor(x)
WasLive == \E r \in known \cap page.was : vers[Newest] = Content(r)
SwitchTakes == op.n = page.rev
TakesOver == op.v = Newest

Publish(pg, r) == [pg EXCEPT !.live = r, !.was = @ \cup {r}, !.rev = @ + 1]

Theirs ==
  /\ count.theirs < MaxTheirs /\ count' = [count EXCEPT !.theirs = @ + 1]
  /\ LET e == 10 + count.theirs
         made == [page EXCEPT !.rels = Append(@, [c |-> Content(page.live) \cup {e}, mine |-> FALSE])]
     IN page' = Publish(made, Len(made.rels)) /\ once' = once \cup {e}
  /\ UNCHANGED <<vers, known, taken, op, hid>>

Edit ==
  /\ count.mine < MaxMine /\ Newest < MaxVersions
  /\ count' = [count EXCEPT !.mine = @ + 1]
  /\ vers' = Append(vers, vers[Newest] \cup {20 + count.mine})
  /\ UNCHANGED <<page, known, taken, op, once, hid>>

\* Read the page, and go on only when my version has what is live in it.
Look ==
  /\ op.k = "idle" /\ Has(Newest, page.live) /\ ~WasLive
  /\ op' = [k |-> "make", v |-> Newest, r |-> 0, n |-> page.rev]
  /\ UNCHANGED <<page, vers, known, taken, count, once, hid>>

\* The release is made, and written down before anything can go live.
Make ==
  /\ op.k = "make"
  /\ LET r == Len(page.rels) + 1 IN
     /\ page' = [page EXCEPT !.rels = Append(@, [c |-> vers[op.v], mine |-> TRUE])]
     /\ op' = [op EXCEPT !.k = "switch", !.r = r]
     /\ known' = known \cup {r}
  /\ UNCHANGED <<vers, taken, count, once, hid>>

\* A lost answer is the same as stopping right after this step.
Switch ==
  /\ op.k = "switch" /\ op' = Idle
  /\ IF SwitchTakes
     THEN page' = Publish(page, op.r) /\ once' = once \cup Content(op.r)
     ELSE UNCHANGED <<page, once>>
  /\ UNCHANGED <<vers, known, taken, count, hid>>

\* Take the live version in: unasked when my newest version was live, else
\* over the version I name. What is coming is written down first.
Fetch ==
  /\ op.k = "idle" /\ ~Has(Newest, page.live) /\ Newest < MaxVersions
  /\ op' = [k |-> IF WasLive THEN "take" ELSE "over",
            v |-> Newest, r |-> page.live, n |-> 0]
  /\ known' = known \cup {page.live} /\ taken' = taken \cup {page.live}
  /\ UNCHANGED <<page, vers, count, once, hid>>

Take ==
  /\ op.k \in {"take", "over"} /\ Newest < MaxVersions
  /\ IF TakesOver
     THEN /\ vers' = Append(vers, Content(op.r))
          /\ hid' = (hid \/ (op.k = "take" /\ ~(vers[Newest] \subseteq once)))
          /\ op' = IF op.k = "over" THEN [op EXCEPT !.k = "merge"] ELSE Idle
     ELSE op' = Idle /\ UNCHANGED <<vers, hid>>
  /\ UNCHANGED <<page, known, taken, count, once>>

\* My agent writes both changes into a new version.
Merge ==
  /\ op.k = "merge" /\ Newest < MaxVersions /\ op' = Idle
  /\ vers' = Append(vers, vers[Newest] \cup vers[op.v])
  /\ UNCHANGED <<page, known, taken, count, once, hid>>

Stop ==
  /\ op.k # "idle" /\ count.stops < MaxStops
  /\ count' = [count EXCEPT !.stops = @ + 1] /\ op' = Idle
  /\ UNCHANGED <<page, vers, known, taken, once, hid>>

NobodyOverwritten == once \subseteq Content(page.live)

\* A control that breaks a rule stops there, so the other rules stay checkable.
Next ==
  /\ NobodyOverwritten /\ ~hid
  /\ \/ Theirs \/ Edit \/ Look \/ Make \/ Switch
     \/ Fetch \/ Take \/ Merge \/ Stop

Spec == Init /\ [][Next]_vars

HasIsTrue ==
  \A r \in known : \A v \in 1..Newest : Has(v, r) => Content(r) \subseteq vers[v]

NothingHidden == ~hid

\* Whatever stopped, a release of mine that went live is known as mine.
MineIsKnown == \A r \in page.was : page.rels[r].mine => r \in known
====
