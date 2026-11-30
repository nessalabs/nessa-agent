---- MODULE OutputUnpublish ----
\* The owner's artifact.unpublish of one file a conversation holds, against
\* a publish of the same file and a read of it
\* (crates/nessa-conversation/src/application/service/unpublish.rs,
\* crates/nessa-sdk/src/application/agent_execution/sessions/manager.rs,
\* crates/nessa-attachments/src/application/service.rs).
\* One file, two publishes, one unpublish request retried once, one read.
EXTENDS Naturals, TLC

Pubs == {1, 2}
Tries == 2

VARIABLES held, records, named, lock, pub, un, tries, read, since

vars == <<held, records, named, lock, pub, un, tries, read, since>>

\* held: the conversation's hold on the file's bytes (the attachment store).
\* records: how many artifact records name the file (the session snapshot).
\* named: whether a prompt the person sent names the same file (an upload
\*   kept as these very bytes), which shares the hold.
\* lock: who holds the conversation's session lock: "none", a publish, "un".
\* pub[p]: a publish's step: idle, kept (bytes held), done.
\* un: the unpublish's step: idle, removed (records gone, still under the
\*   lock), done.
\* read: an artifact.read's last answer: none, bytes, notHeld.
\* since: records committed since the last unpublish finished.

Init ==
    /\ held = FALSE /\ records = 0 /\ named = FALSE
    /\ lock = "none"
    /\ pub = [p \in Pubs |-> "idle"]
    /\ un = "idle" /\ tries = 0
    /\ read = "none" /\ since = 0

\* A person's message names the file: its upload is the same hold.
Name ==
    /\ ~named /\ lock = "none"
    /\ named' = TRUE /\ held' = TRUE
    /\ UNCHANGED <<records, lock, pub, un, tries, read, since>>

\* keep_published: the bytes are held (an existing hold is found, or a new
\* one is written), outside the session lock.
Keep(p) ==
    /\ pub[p] = "idle"
    /\ held' = TRUE
    /\ pub' = [pub EXCEPT ![p] = "kept"]
    /\ UNCHANGED <<records, named, lock, un, tries, read, since>>

\* record_artifact: under the session lock, the record is committed only
\* while the hold is still there; a hold let go in between is a refusal.
Record(p) ==
    /\ pub[p] = "kept" /\ lock = "none"
    /\ records' = IF held THEN records + 1 ELSE records
    /\ since' = IF held THEN since + 1 ELSE since
    /\ pub' = [pub EXCEPT ![p] = "done"]
    /\ UNCHANGED <<held, named, lock, un, tries, read>>

\* artifact.unpublish, step one: under the session lock, every record of the
\* file is removed and saved.
Remove ==
    /\ un \in {"idle", "done"} /\ tries < Tries /\ lock = "none"
    /\ lock' = "un"
    /\ records' = 0
    /\ un' = "removed" /\ tries' = tries + 1
    /\ UNCHANGED <<held, named, pub, read, since>>

\* Step two, still under the lock: the hold is let go unless a prompt names
\* the same bytes. Then the lock is released.
Release ==
    /\ un = "removed" /\ lock = "un"
    /\ held' = (held /\ named)
    /\ lock' = "none"
    /\ un' = "done" /\ since' = 0
    /\ UNCHANGED <<records, named, pub, tries, read>>

\* artifact.read answers the bytes while the hold is there.
Read ==
    /\ read' = IF held THEN "bytes" ELSE "notHeld"
    /\ UNCHANGED <<held, records, named, lock, pub, un, tries, since>>

Next ==
    \/ Name
    \/ \E p \in Pubs : Keep(p) \/ Record(p)
    \/ Remove \/ Release \/ Read

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ held \in BOOLEAN /\ named \in BOOLEAN
    /\ records \in 0..2 /\ since \in 0..2
    /\ lock \in {"none", "un"}
    /\ pub \in [Pubs -> {"idle", "kept", "done"}]
    /\ un \in {"idle", "removed", "done"}
    /\ read \in {"none", "bytes", "notHeld"}

\* A file the conversation records is a file it holds: the view never lists
\* a file whose read would answer not held.
RecordedIsHeld == records > 0 => held

\* Unpublishing never takes bytes a message of the person's still shows.
NamedIsHeld == named => held

\* Once an unpublish finished, with no publish recorded or on its way
\* since, nothing records the file and, unless a prompt names it, nothing
\* holds it.
UnpublishLeavesNothing ==
    (un = "done" /\ lock = "none" /\ since = 0 /\ \A p \in Pubs : pub[p] # "kept")
        => (records = 0 /\ (held => named))
====
