---- MODULE OutputUnpublish ----
\* The owner's artifact.unpublish of a file a conversation holds, against
\* publishes of the same and other files
\* (crates/nessa-conversation/src/application/service/unpublish.rs,
\* crates/nessa-sdk/src/application/agent_execution/sessions/manager.rs,
\* crates/nessa-sdk/src/application/agent_execution/sessions/artifacts.rs,
\* crates/nessa-attachments/src/application/service.rs).
\* Two files: "a" is published under name "n" and again under name "m",
\* "b" under "n" as the newer version of the same name. An unpublish is
\* asked at most twice, of either file. A message of the person's may name "a".
EXTENDS Naturals, FiniteSets, TLC

Files == {"a", "b"}
Pubs == {1, 2, 3}
FileOf == [p \in Pubs |-> IF p = 2 THEN "b" ELSE "a"]
NameOf == [p \in Pubs |-> IF p = 3 THEN "m" ELSE "n"]
Tries == 2

VARIABLES held, records, named, lock, pub, un, tries, target, owed, taken, since

vars == <<held, records, named, lock, pub, un, tries, target, owed, taken, since>>

\* held: the files the conversation holds the bytes of (the attachment store).
\* records: the publishes the session snapshot records.
\* named: the files a prompt the person sent names (an upload kept as those
\*   very bytes), which share the hold.
\* lock: who holds the conversation's session lock: "none" or "un".
\* pub[p]: a publish's step: idle, kept (bytes held), done.
\* un: the unpublish's step: idle, removed (records gone, still under the
\*   lock), done. target: the file it was asked for.
\* owed: the removed files whose hold is still to be let go of, saved with
\*   the removal (SessionSnapshot::unreleased), so a release that failed is
\*   finished by the next unpublish.
\* taken: the names its removal took.
\* since: whether a record was committed since the last unpublish finished.

Init ==
    /\ held = {} /\ records = {} /\ named = {}
    /\ lock = "none"
    /\ pub = [p \in Pubs |-> "idle"]
    /\ un = "idle" /\ tries = 0 /\ target = "a" /\ owed = {} /\ taken = {}
    /\ since = FALSE

\* A person's message names a file: its upload is the same hold.
Name(f) ==
    /\ f \notin named /\ lock = "none"
    /\ named' = named \cup {f} /\ held' = held \cup {f}
    /\ UNCHANGED <<records, lock, pub, un, tries, target, owed, taken, since>>

\* keep_published: the bytes are held (an existing hold is found, or a new
\* one is written), outside the session lock.
Keep(p) ==
    /\ pub[p] = "idle"
    /\ held' = held \cup {FileOf[p]}
    /\ pub' = [pub EXCEPT ![p] = "kept"]
    /\ UNCHANGED <<records, named, lock, un, tries, target, owed, taken, since>>

\* record_artifact: under the session lock, the record is committed only
\* while the hold is still there; a hold let go in between is a refusal.
Record(p) ==
    /\ pub[p] = "kept" /\ lock = "none"
    /\ records' = IF FileOf[p] \in held THEN records \cup {p} ELSE records
    /\ since' = (since \/ FileOf[p] \in held)
    /\ pub' = [pub EXCEPT ![p] = "done"]
    /\ UNCHANGED <<held, named, lock, un, tries, target, owed, taken>>

\* The names the records of `f` were published under.
NamesOf(f) == {NameOf[p] : p \in {q \in records : FileOf[q] = f}}

\* The records an unpublish of `f` removes: every record of the file, and
\* every record under one of its names (the older versions it replaced).
Removed(f) == {p \in records : FileOf[p] = f \/ NameOf[p] \in NamesOf(f)}

\* Whether a prompt or a record holds `g`'s bytes, so no release is owed.
Owned(g) == g \in named \/ \E p \in records : FileOf[p] = g

\* artifact.unpublish, step one: under the session lock, the records are
\* removed and saved together with the files they leave owed: each removed
\* record's file, unless a prompt or a remaining record names it.
Remove(f) ==
    /\ un \in {"idle", "done"} /\ tries < Tries /\ lock = "none"
    /\ lock' = "un"
    /\ records' = records \ Removed(f)
    /\ taken' = {NameOf[p] : p \in Removed(f)}
    /\ owed' = owed \cup {g \in {FileOf[p] : p \in Removed(f)} :
                  g \notin named /\ \A p \in records \ Removed(f) : FileOf[p] # g}
    /\ un' = "removed" /\ tries' = tries + 1 /\ target' = f
    /\ UNCHANGED <<held, named, pub, since>>

\* Step two, still under the lock: each owed hold, and the asked file's when
\* nothing owns it, is let go of. On the first try one of them may fail and
\* stay owed, for the second to finish; the
\* rest, and each owed file a record or prompt owns again, are saved as
\* released. Then the lock is released.
Release ==
    /\ un = "removed" /\ lock = "un"
    /\ \E failed \in IF tries = 1 THEN {{}} \cup {{g} : g \in owed \cup {target}} ELSE {{}} :
        LET asked == {g \in owed \cup {target} : ~Owned(g)} \ failed
        IN /\ held' = held \ asked
           /\ owed' = (owed \cap failed) \ {g \in owed : Owned(g)}
    /\ lock' = "none"
    /\ un' = "done" /\ since' = FALSE
    /\ UNCHANGED <<records, named, pub, tries, target, taken>>

Next ==
    \/ Name("a") \/ \E f \in Files : Remove(f)
    \/ \E p \in Pubs : Keep(p) \/ Record(p)
    \/ Release

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ held \subseteq Files /\ named \subseteq Files /\ records \subseteq Pubs
    /\ since \in BOOLEAN /\ target \in Files /\ owed \subseteq Files
    /\ taken \subseteq {"n", "m"}
    /\ lock \in {"none", "un"}
    /\ pub \in [Pubs -> {"idle", "kept", "done"}]
    /\ un \in {"idle", "removed", "done"}

\* A file the conversation records is a file it holds: the view never lists
\* a file whose read would answer not held.
RecordedIsHeld == \A p \in records : FileOf[p] \in held

\* Unpublishing never takes bytes a message of the person's still shows.
NamedIsHeld == named \subseteq held

\* No hold leaks: a held file is owned by a prompt or a record, is on its
\* way to a record, or is owed a release that a later unpublish finishes.
NoHoldForgotten ==
    lock = "none" => \A g \in held :
        Owned(g) \/ g \in owed \/ \E p \in Pubs : pub[p] = "kept" /\ FileOf[p] = g

\* Once an unpublish finished, with no publish recorded or on its way
\* since, nothing records the file, no older version under a name it took
\* comes back, and, unless a prompt or another name's record shows it,
\* nothing holds it.
UnpublishLeavesNothing ==
    (un = "done" /\ lock = "none" /\ since = FALSE /\ \A p \in Pubs : pub[p] # "kept")
        => /\ \A p \in records : FileOf[p] # target /\ NameOf[p] \notin taken
           /\ target \in held => target \in named \/ target \in owed
====
