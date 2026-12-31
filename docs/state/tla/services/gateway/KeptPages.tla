---- MODULE KeptPages ----
\* The pages one person keeps in the panel's strip, and one panel that shows
\* them. The gateway's artifact store holds the list. The person's windows
\* change it, and deletes of artifacts take pages out of it, at any time. The
\* panel learns the list from the one follow it opened, whose pictures come in
\* order, and from nowhere else: the answer to its own call says only whether
\* the change was made. An artifact is never made again under the same id.
EXTENDS Naturals, FiniteSets

CONSTANTS Arts, Limit, MaxBreaks

VARIABLES there, kept, known, told, dirty, viewed, breaks
vars == <<there, kept, known, told, dirty, viewed, breaks>>

\* there: the artifacts of the store. kept: the gateway's list.
\* known: the list the panel shows.
\* told: the follow's picture on its way, <<list>>, or <<>>.
\* dirty: the follow has yet to read the list as it is now.
\* viewed: the kept page on screen, or 0.

Init ==
  /\ there = Arts /\ kept = {}
  /\ known = {} /\ told = <<>> /\ dirty = TRUE
  /\ viewed = 0 /\ breaks = 0

\* A change commits, and the follow has to read again.
Commit(set) == kept' = set /\ dirty' = TRUE

\* Any window of the person. The limit is checked in the same transaction.
Keepable(a) == a \in there /\ Cardinality(kept \cup {a}) <= Limit
Keep(a) ==
  /\ Keepable(a) /\ a \notin kept /\ Commit(kept \cup {a})
  /\ UNCHANGED <<there, known, told, viewed, breaks>>
Remove(a) ==
  /\ a \in kept /\ Commit(kept \ {a})
  /\ UNCHANGED <<there, known, told, viewed, breaks>>

\* The delete takes the kept rows of every person in the same transaction.
Delete(a) ==
  /\ a \in there /\ there' = there \ {a} /\ Commit(kept \ {a})
  /\ UNCHANGED <<known, told, viewed, breaks>>

\* The follow reads the list as it is now, once its last picture is taken.
Tell ==
  /\ dirty /\ told = <<>>
  /\ told' = <<kept>> /\ dirty' = FALSE
  /\ UNCHANGED <<there, kept, known, viewed, breaks>>

\* The panel takes the picture. A page that lost its dot leaves the screen.
Still(list) == IF viewed \in list THEN viewed ELSE 0
Hear ==
  /\ told # <<>> /\ known' = told[1] /\ told' = <<>>
  /\ viewed' = Still(told[1])
  /\ UNCHANGED <<there, kept, dirty, breaks>>

View(a) ==
  /\ a \in known /\ viewed # a /\ viewed' = a
  /\ UNCHANGED <<there, kept, known, told, dirty, breaks>>
Leave ==
  /\ viewed # 0 /\ viewed' = 0
  /\ UNCHANGED <<there, kept, known, told, dirty, breaks>>

\* The connection ends: the picture on its way is lost, and the next follow
\* begins with the whole list. The dots stay as they were until then.
Lost == breaks < MaxBreaks /\ breaks' = breaks + 1 /\ told' = <<>> /\ dirty' = TRUE
Break == Lost /\ UNCHANGED <<there, kept, known, viewed>>
\* The store comes back from a backup whole: its artifacts and its lists are
\* of one moment, whichever that was.
Whole(artifacts, list) == list \subseteq artifacts /\ Cardinality(list) <= Limit
Restore ==
  /\ Lost /\ UNCHANGED <<known, viewed>>
  /\ \E artifacts, list \in SUBSET Arts :
       Whole(artifacts, list) /\ there' = artifacts /\ kept' = list

Next ==
  \/ Tell \/ Hear \/ Leave \/ Break \/ Restore
  \/ \E a \in Arts : Keep(a) \/ Remove(a) \/ Delete(a) \/ View(a)

Spec == Init /\ [][Next]_vars

\* What is kept is there to be opened.
KeptIsThere == kept \subseteq there
\* Never more than the limit.
WithinLimit == Cardinality(kept) <= Limit
\* The page on screen has a dot.
OnScreenIsKept == viewed = 0 \/ viewed \in known
\* With nothing on its way, the panel shows the gateway's list.
Settled == (~dirty /\ told = <<>>) => known = kept
====
