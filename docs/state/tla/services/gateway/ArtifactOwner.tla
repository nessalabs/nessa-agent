---- MODULE ArtifactOwner ----
\* Whose an artifact is while the chat it was made in changes owner. The
\* chat's record and the artifact store are two databases, so a transfer is
\* two steps: the chat's owner, then the artifacts made in it. Either step
\* can fail and the gateway can stop between them. A change made from the chat
\* and the chat's deletion each tell the store who owns the chat, and the store
\* first gives that owner what was made in the chat. One chat, one name.
EXTENDS Naturals, TLC

Owners == {"ann", "team"}
Other(o) == IF o = "ann" THEN "team" ELSE "ann"

VARIABLES chat, del, arts, named, gone, moving, w, moves, writes, wrong
vars == <<chat, del, arts, named, gone, moving, w, moves, writes, wrong>>

\* chat: the chat's owner. del: its deletion (none, keep, drop).
\* arts[i]: the owner of the i-th artifact made in it, none before, removed
\* after. named: the artifact the chat's name leads to. gone: the store was
\* told of the deletion. moving: a transfer holds the owners still between its
\* two steps, and to whom. w: a change that read the chat's owner. wrong: a
\* change or a deletion ended with an artifact that is not the chat owner's.
Init ==
  /\ chat = "ann" /\ del = "none" /\ arts = <<"ann", "none">> /\ named = 1
  /\ gone = FALSE /\ moving = "no" /\ w = "none" /\ moves = 0 /\ writes = 0
  /\ wrong = FALSE

\* Controls replace these.
WriterWaits == moving # "no"
MoverWaits == w # "none"
Follow(a, o) == [i \in DOMAIN a |-> IF a[i] \in Owners THEN o ELSE a[i]]
WriteSettles(o) == Follow(arts, o)
UnpublishSettles(o) == Follow(arts, o)
DeletionSettles(o) == Follow(arts, o)
AfterDeletion(a) == IF gone THEN a ELSE Follow(a, moving)

MoveChat ==
  /\ moves < 3 /\ moving = "no" /\ ~MoverWaits /\ del = "none"
  /\ chat' = Other(chat) /\ moving' = chat' /\ moves' = moves + 1
  /\ UNCHANGED <<del, arts, named, gone, w, writes, wrong>>

\* A transfer asked again to the owner the chat already has.
MoveAgain ==
  /\ moves < 3 /\ moving = "no" /\ ~MoverWaits /\ del = "none"
  /\ moving' = chat /\ moves' = moves + 1
  /\ UNCHANGED <<chat, del, arts, named, gone, w, writes, wrong>>

MoveArtifacts ==
  /\ moving # "no" /\ arts' = AfterDeletion(arts) /\ moving' = "no"
  /\ UNCHANGED <<chat, del, named, gone, w, moves, writes, wrong>>

\* The second step fails, or the gateway stops.
Stop ==
  /\ moving # "no" \/ w # "none"
  /\ moving' = "no" /\ w' = "none"
  /\ UNCHANGED <<chat, del, arts, named, gone, moves, writes, wrong>>

ReadOwner ==
  /\ writes < 2 /\ w = "none" /\ ~WriterWaits /\ del = "none"
  /\ w' = chat /\ writes' = writes + 1
  /\ UNCHANGED <<chat, del, arts, named, gone, moving, moves, wrong>>

Amiss(a) == \E i \in DOMAIN a : a[i] \in Owners /\ a[i] # chat

Write ==
  /\ w # "none" /\ w' = "none"
  /\ IF gone THEN UNCHANGED <<arts, named, wrong>>
     ELSE LET a == WriteSettles(w)
          IN IF a[named] = w
             THEN arts' = a /\ named' = named /\ wrong' = (wrong \/ Amiss(a))
             ELSE /\ named' = 2 /\ arts' = [a EXCEPT ![2] = w]
                  /\ wrong' = (wrong \/ Amiss(arts'))
  /\ UNCHANGED <<chat, del, gone, moving, moves, writes>>

\* A person takes the artifact out of the chat. It is deleted when it is the
\* chat owner's, and otherwise only leaves the chat.
Unpublish ==
  /\ w # "none" /\ ~gone /\ arts[named] \in Owners /\ w' = "none"
  /\ LET a == UnpublishSettles(w)
     IN /\ arts' = IF a[named] = w THEN [a EXCEPT ![named] = "removed"] ELSE a
        /\ wrong' = (wrong \/ Amiss(arts'))
  /\ UNCHANGED <<chat, del, named, gone, moving, moves, writes>>

AskDelete(how) ==
  /\ del = "none" /\ del' = how
  /\ UNCHANGED <<chat, arts, named, gone, moving, w, moves, writes, wrong>>

Release ==
  /\ del # "none" /\ ~gone /\ gone' = TRUE
  /\ LET a == DeletionSettles(chat)
     IN arts' = [i \in DOMAIN a |->
          IF del = "drop" /\ a[i] = chat THEN "removed" ELSE a[i]]
  /\ wrong' = (wrong \/ Amiss(arts'))
  /\ UNCHANGED <<chat, del, named, moving, w, moves, writes>>

Next ==
  \/ MoveChat \/ MoveAgain \/ MoveArtifacts \/ Stop \/ ReadOwner \/ Write \/ Unpublish
  \/ Release
  \/ \E how \in {"keep", "drop"} : AskDelete(how)

Spec == Init /\ [][Next]_vars

\* A new version by name never becomes a second artifact beside the first.
OneDocument == arts[2] # "none" => arts[1] = "removed"

\* Artifacts that were to go with the chat are gone once the store was told.
AskedToGoGoes ==
  gone /\ del = "drop" => \A i \in DOMAIN arts : arts[i] \notin Owners

\* After a change or a deletion the chat's owner has what was made in it.
OwnerFollowsChat == ~wrong
====
