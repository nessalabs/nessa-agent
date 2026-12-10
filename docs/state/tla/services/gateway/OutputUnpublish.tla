---- MODULE OutputUnpublish ----
\* The owner's artifact.unpublish of one artifact, by ArtifactId, against
\* publishes of the same and other artifacts and against comments.
\* Two artifacts: artifact 1 has two versions, publish 1 with bytes "a" and
\* publish 2 with bytes "b"; artifact 2 has publish 3, also bytes "a" (same
\* bytes, another artifact). An unpublish of artifact 1 is asked at most
\* twice (artifact 2 is the one that must stay; deleting it is the same
\* step with the roles swapped), and a person may comment on artifact 1.
\* A message of the person's may name "a". Ids are never reused:
\* a publish of a deleted artifact's id is refused (a publish after delete
\* mints a new id, ArtifactVersions.tla), and lets go of a hold only it claimed.
\* Comments are abstracted to "this artifact has comments"; their own store
\* and its races are ArtifactComments.tla.
EXTENDS Naturals, FiniteSets, TLC

Files == {"a", "b"}
Arts == {1, 2}
Pubs == {1, 2, 3}
FileOf == [p \in Pubs |-> IF p = 2 THEN "b" ELSE "a"]
ArtOf == [p \in Pubs |-> IF p = 3 THEN 2 ELSE 1]
Tries == 2

VARIABLES held, records, named, lock, pub, claim, un, tries, target, owed,
          gone, comments, cowed, since, wrong
vars == <<held, records, named, lock, pub, claim, un, tries, target, owed,
          gone, comments, cowed, since, wrong>>

\* held: the files the conversation holds the bytes of (the attachment store).
\* records: the publishes the session snapshot records.
\* named: the files a prompt the person sent names, which share the hold.
\* lock: who holds the conversation's session lock: "none" or "un".
\* pub[p]: a publish's step: idle, kept (bytes held), done. claim[p]: the
\*   publish wrote the hold itself (the bytes were not held before).
\* un: the unpublish's step: idle, removed (records gone, still under the
\*   lock), done. target: the artifact it was asked for.
\* owed: removed files whose hold is still to be let go of, saved with the
\*   removal, so a release that failed is finished by the next unpublish.
\* gone: unpublished artifact ids (never listed again).
\* comments: artifacts with at least one comment (the comment store).
\* cowed: artifacts whose comments are owed a removal, saved in the same
\*   session change as the records' removal (SessionSnapshot).
\* since: whether a record was committed since the last unpublish finished.
\* wrong: an unpublish removed a record of another artifact.

Init ==
    /\ held = {} /\ records = {} /\ named = {}
    /\ lock = "none"
    /\ pub = [p \in Pubs |-> "idle"] /\ claim = [p \in Pubs |-> FALSE]
    /\ un = "idle" /\ tries = 0 /\ target = 1 /\ owed = {}
    /\ gone = {} /\ comments = {} /\ cowed = {}
    /\ since = FALSE /\ wrong = FALSE

Listed(a) == \E p \in records : ArtOf[p] = a

\* Whether a prompt, a record or a publish on its way holds `g`'s bytes.
Owned(g) == g \in named \/ \E p \in records : FileOf[p] = g
InFlight(g, but) == \E q \in Pubs \ {but} : pub[q] = "kept" /\ FileOf[q] = g

\* A person's message names a file: its upload is the same hold.
Name(f) ==
    /\ f \notin named /\ lock = "none"
    /\ named' = named \cup {f} /\ held' = held \cup {f}
    /\ UNCHANGED <<records, lock, pub, claim, un, tries, target, owed, gone,
                   comments, cowed, since, wrong>>

\* keep_published: the bytes are held (an existing hold is shared, or a new
\* one is written and claimed), outside the session lock.
Keep(p) ==
    /\ pub[p] = "idle"
    /\ held' = held \cup {FileOf[p]}
    /\ claim' = [claim EXCEPT ![p] = FileOf[p] \notin held]
    /\ pub' = [pub EXCEPT ![p] = "kept"]
    /\ UNCHANGED <<records, named, lock, un, tries, target, owed, gone,
                   comments, cowed, since, wrong>>

\* record_artifact, under the session lock: committed only while the hold is
\* still there and the artifact was not deleted. A record refused because
\* its artifact is gone lets go of the hold it claimed, unless something
\* else holds those bytes (an owed file is left to its unpublish).
Record(p) ==
    /\ pub[p] = "kept" /\ lock = "none"
    /\ LET ok == FileOf[p] \in held /\ ArtOf[p] \notin gone
           f == FileOf[p]
       IN /\ records' = IF ok THEN records \cup {p} ELSE records
          /\ since' = (since \/ ok)
          /\ held' = IF ~ok /\ claim[p] /\ ~Owned(f) /\ f \notin owed
                     THEN held \ {f} ELSE held
    /\ pub' = [pub EXCEPT ![p] = "done"]
    /\ UNCHANGED <<named, lock, claim, un, tries, target, owed, gone, comments,
                   cowed, wrong>>

\* A person comments on a listed artifact (one step here; the comment
\* store's own check is ArtifactComments.tla).
Comment(a) ==
    /\ Listed(a) /\ a \notin comments /\ lock = "none"
    /\ comments' = comments \cup {a}
    /\ UNCHANGED <<held, records, named, lock, pub, claim, un, tries, target,
                   owed, gone, cowed, since, wrong>>

\* The records an unpublish of artifact `a` removes: every version of it,
\* and nothing of another artifact, even with the same bytes.
Removed(a) == {p \in records : ArtOf[p] = a}

\* artifact.unpublish, step one: under the session lock, the artifact's
\* records are removed and saved together with the files they leave owed
\* (each removed record's file unless a prompt or a remaining record shows
\* it) and the artifact's comments owed a removal.
Remove(a) ==
    /\ un \in {"idle", "done"} /\ tries < Tries /\ lock = "none"
    /\ lock' = "un"
    /\ records' = records \ Removed(a)
    /\ wrong' = (wrong \/ \E p \in Removed(a) : ArtOf[p] # a)
    /\ owed' = owed \cup {g \in {FileOf[p] : p \in Removed(a)} :
                  g \notin named /\ \A p \in records \ Removed(a) : FileOf[p] # g}
    /\ gone' = gone \cup {a}
    /\ cowed' = cowed \cup ({a} \cap comments)
    /\ un' = "removed" /\ tries' = tries + 1 /\ target' = a
    /\ UNCHANGED <<held, named, pub, claim, comments, since>>

\* Step two, still under the lock: each owed hold is let go of unless a
\* record or prompt owns it again. On the first try one may fail and stay
\* owed, for the second to finish. Then the lock is released.
Release ==
    /\ un = "removed" /\ lock = "un"
    /\ \E failed \in IF tries = 1 THEN {{}} \cup {{g} : g \in owed} ELSE {{}} :
        LET asked == {g \in owed : ~Owned(g)} \ failed
        IN /\ held' = held \ asked
           /\ owed' = (owed \cap failed) \ {g \in owed : Owned(g)}
    /\ lock' = "none"
    /\ un' = "done" /\ since' = FALSE
    /\ UNCHANGED <<records, named, pub, claim, tries, target, gone, comments,
                   cowed, wrong>>

\* The comment store removes an owed artifact's comments, at any later
\* time: a crash after the session save leaves them owed, not forgotten.
\* It shares no variable with Release, so it is taken outside the lock only.
DrainComments(a) ==
    /\ a \in cowed /\ lock = "none"
    /\ comments' = comments \ {a} /\ cowed' = cowed \ {a}
    /\ UNCHANGED <<held, records, named, lock, pub, claim, un, tries, target,
                   owed, gone, since, wrong>>

Next ==
    \/ Name("a")
    \/ Remove(1) \/ DrainComments(1) \/ Comment(1)
    \/ \E p \in Pubs : Keep(p) \/ Record(p)
    \/ Release

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ held \subseteq Files /\ named \subseteq Files /\ records \subseteq Pubs
    /\ since \in BOOLEAN /\ target \in Arts /\ owed \subseteq Files
    /\ gone \subseteq Arts /\ comments \subseteq Arts /\ cowed \subseteq Arts
    /\ lock \in {"none", "un"}
    /\ pub \in [Pubs -> {"idle", "kept", "done"}]
    /\ claim \in [Pubs -> BOOLEAN]
    /\ un \in {"idle", "removed", "done"}

\* A file the conversation records is a file it holds.
RecordedIsHeld == \A p \in records : FileOf[p] \in held

\* Unpublishing never takes bytes a message of the person's still shows.
NamedIsHeld == named \subseteq held

\* No hold leaks: a held file is owned by a prompt or a record, is on its
\* way to a record, or is owed a release that a later unpublish finishes.
NoHoldForgotten ==
    lock = "none" => \A g \in held : Owned(g) \/ g \in owed \/ InFlight(g, 0)

\* An unpublish removes the asked artifact's versions only.
OnlyItsArtifact == ~wrong

\* A deleted artifact's id is never listed again.
GoneNeverListed == \A a \in gone : ~Listed(a)

\* Every comment is on a listed artifact, or owed a removal saved with the
\* artifact's removal (so it goes, even after a crash).
CommentsFollowArtifact == \A a \in comments : Listed(a) \/ a \in cowed

\* Once an unpublish finished, with no publish recorded or on its way since,
\* no version of the artifact is recorded, its id is never listed again,
\* and each of its files is held only while a prompt or another artifact's
\* record shows it, or it is owed.
UnpublishLeavesNothing ==
    (un = "done" /\ lock = "none" /\ since = FALSE /\ \A p \in Pubs : pub[p] # "kept")
        => /\ ~Listed(target)
           /\ \A g \in {FileOf[p] : p \in {q \in Pubs : ArtOf[q] = target}} :
                g \in held => Owned(g) \/ g \in owed
====
