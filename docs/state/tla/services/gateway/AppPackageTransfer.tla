---- MODULE AppPackageTransfer ----
\* An app package held by the gateway in parts, for plugins.createStarter, plugins.review,
\* plugins.install and plugins.getPackage past one socket frame
\* (crates/nessa-installed-apps/src/transfer.rs,
\* crates/nessa-installed-apps/src/application.rs,
\* crates/nessa-gateway-work/src/installed_apps/packages.rs).
\* A transfer belongs to the socket connection that made it. Two
\* connections, two transfer ids, room for one transfer at a time across the
\* gateway, a package of two parts. A client sends either the package the
\* owner reviewed or another one, and each part it sends is either the
\* declared bytes or not.
EXTENDS Naturals, FiniteSets, TLC

Conns == {"c1", "c2"}
Ids == {"t1", "t2"}
Parts == 2
Room == 1
NoConn == "none"

VARIABLES st, own, got, bad, content, installed, breach, uses, live

vars == <<st, own, got, bad, content, installed, breach, uses, live>>

\* st[t]: none (no such transfer, or it ended), receiving, complete.
\* own[t]: the connection that began it, or whose answer made it.
\* got[t]: how many parts are taken, in order.
\* bad[t]: some taken part was not the bytes the begin declared (its digest).
\* content[t]: what the declared bytes decode to: the package the owner
\*   reviewed, or another one (a part swapped after review, sent as its own
\*   whole upload).
\* installed: what plugins.install installed.
\* breach: a use the gateway must never answer happened: a read or a use of
\*   bytes that are not whole, or by a connection other than its own.
\* uses[t]: 1 once the transfer now under id t was used whole: by the
\*   method that names it, or by the read of its last range. Each transfer
\*   has one consumer, and that use ends it, so its room is free again
\*   without waiting for it to go idle.
\* live: the connections still open. A closed one never opens again.

Init ==
    /\ st = [t \in Ids |-> "none"]
    /\ own = [t \in Ids |-> NoConn]
    /\ got = [t \in Ids |-> 0]
    /\ bad = [t \in Ids |-> FALSE]
    /\ content = [t \in Ids |-> "reviewed"]
    /\ installed = "none"
    /\ breach = FALSE
    /\ uses = [t \in Ids |-> 0]
    /\ live = Conns

Open == {t \in Ids : st[t] # "none"}

\* A transfer that ends keeps nothing: its id is free again.
Ended(t) ==
    /\ st' = [st EXCEPT ![t] = "none"]
    /\ own' = [own EXCEPT ![t] = NoConn]
    /\ got' = [got EXCEPT ![t] = 0]
    /\ bad' = [bad EXCEPT ![t] = FALSE]
    /\ content' = [content EXCEPT ![t] = "reviewed"]

\* plugins.beginTransfer {size, digest}: room is taken for the declared size.
Begin(o, t, c) ==
    /\ o \in live
    /\ st[t] = "none"
    /\ Cardinality(Open) < Room
    /\ st' = [st EXCEPT ![t] = "receiving"]
    /\ own' = [own EXCEPT ![t] = o]
    /\ got' = [got EXCEPT ![t] = 0]
    /\ bad' = [bad EXCEPT ![t] = FALSE]
    /\ content' = [content EXCEPT ![t] = c]
    /\ uses' = [uses EXCEPT ![t] = 0]
    /\ UNCHANGED <<installed, breach, live>>

\* An answer too large for one frame: the gateway holds the package it made
\* as a complete transfer its connection reads back.
Hold(o, t) ==
    /\ o \in live
    /\ st[t] = "none"
    /\ Cardinality(Open) < Room
    /\ st' = [st EXCEPT ![t] = "complete"]
    /\ own' = [own EXCEPT ![t] = o]
    /\ got' = [got EXCEPT ![t] = Parts]
    /\ bad' = [bad EXCEPT ![t] = FALSE]
    /\ content' = [content EXCEPT ![t] = "reviewed"]
    /\ uses' = [uses EXCEPT ![t] = 0]
    /\ UNCHANGED <<installed, breach, live>>

\* plugins.writeTransfer at the offset the transfer stands at. The last part
\* checks the size and the digest: a mismatch ends the transfer.
Write(o, t, good) ==
    /\ st[t] = "receiving" /\ own[t] = o /\ got[t] < Parts
    /\ LET n == got[t] + 1
           b == bad[t] \/ ~good
       IN IF n = Parts /\ b
          THEN Ended(t)
          ELSE /\ got' = [got EXCEPT ![t] = n]
               /\ bad' = [bad EXCEPT ![t] = b]
               /\ st' = [st EXCEPT ![t] = IF n < Parts THEN "receiving" ELSE "complete"]
               /\ UNCHANGED <<own, content>>
    /\ UNCHANGED <<installed, breach, uses, live>>

\* A part at any other offset, a repeat or a gap, ends the transfer.
WriteOutOfOrder(o, t) ==
    /\ st[t] = "receiving" /\ own[t] = o
    /\ Ended(t)
    /\ UNCHANGED <<installed, breach, uses, live>>

\* Whether connection `o` may use transfer `t` now: the connection that
\* holds it, and only whole. Another connection cannot name it.
Usable(o, t) == st[t] = "complete" /\ own[t] = o

\* The manifest digest of the held package is the one the owner reviewed.
Verified(t) == content[t] = "reviewed"

\* The facts a use must never be answered without: its own connection asks,
\* and the bytes are whole.
Sound(o, t) == own[t] = o /\ st[t] = "complete" /\ got[t] = Parts /\ ~bad[t]

\* plugins.readTransfer: a range of a transfer, answered only when usable.
\* A range short of the end leaves it held.
Read(o, t) ==
    /\ st[t] # "none"
    /\ breach' = (breach \/ (Usable(o, t) /\ ~Sound(o, t)))
    /\ UNCHANGED <<st, own, got, bad, content, installed, uses, live>>

\* Using a transfer whole: the read of its last range, or the method that
\* names it. A usable one is used once and ends.
Use(o, t) ==
    /\ uses' = [uses EXCEPT ![t] = 1]
    /\ Ended(t)

\* plugins.readTransfer of the last range.
ReadToEnd(o, t) ==
    /\ st[t] # "none"
    /\ breach' = (breach \/ (Usable(o, t) /\ ~Sound(o, t)))
    /\ IF Usable(o, t)
       THEN Use(o, t)
       ELSE UNCHANGED <<st, own, got, bad, content, uses>>
    /\ UNCHANGED <<installed, live>>

\* plugins.install {transfer, reviewedDigest}: a usable transfer's bytes are
\* verified again and installed only when their manifest digest is the
\* reviewed one. The transfer ends either way: a retry sends the bytes again.
Install(o, t) ==
    /\ st[t] # "none"
    /\ installed' = IF Usable(o, t) /\ Verified(t) THEN content[t] ELSE installed
    /\ breach' = (breach \/ (Usable(o, t) /\ ~Sound(o, t)))
    /\ IF Usable(o, t)
       THEN Use(o, t)
       ELSE UNCHANGED <<st, own, got, bad, content, uses>>
    /\ UNCHANGED live

\* A transfer untouched for its time ends; so does any one, at any moment,
\* when the gateway restarts (it is held in memory only).
Expire(t) ==
    /\ st[t] # "none"
    /\ Ended(t)
    /\ UNCHANGED <<installed, breach, uses, live>>

\* A connection closes: every transfer it holds ends with it, and the room
\* they took is the gateway's again.
Close(o) ==
    /\ o \in live
    /\ live' = live \ {o}
    /\ st' = [t \in Ids |-> IF own[t] = o THEN "none" ELSE st[t]]
    /\ own' = [t \in Ids |-> IF own[t] = o THEN NoConn ELSE own[t]]
    /\ got' = [t \in Ids |-> IF own[t] = o THEN 0 ELSE got[t]]
    /\ bad' = [t \in Ids |-> IF own[t] = o THEN FALSE ELSE bad[t]]
    /\ content' = [t \in Ids |-> IF own[t] = o THEN "reviewed" ELSE content[t]]
    /\ UNCHANGED <<installed, breach, uses>>

Next ==
    \/ \E o \in Conns : Close(o)
    \/ \E o \in Conns, t \in Ids, c \in {"reviewed", "other"} : Begin(o, t, c)
    \/ \E o \in Conns, t \in Ids : Hold(o, t)
    \/ \E o \in Conns, t \in Ids, g \in BOOLEAN : Write(o, t, g)
    \/ \E o \in Conns, t \in Ids : WriteOutOfOrder(o, t)
    \/ \E o \in Conns, t \in Ids : Read(o, t)
    \/ \E o \in Conns, t \in Ids : ReadToEnd(o, t)
    \/ \E o \in Conns, t \in Ids : Install(o, t)
    \/ \E t \in Ids : Expire(t)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ st \in [Ids -> {"none", "receiving", "complete"}]
    /\ own \in [Ids -> Conns \cup {NoConn}]
    /\ got \in [Ids -> 0..Parts]
    /\ bad \in [Ids -> BOOLEAN]
    /\ content \in [Ids -> {"reviewed", "other"}]
    /\ installed \in {"none", "reviewed", "other"}
    /\ breach \in BOOLEAN
    /\ uses \in [Ids -> 0..1]
    /\ live \subseteq Conns

\* A complete transfer holds exactly the declared bytes, every part of them.
CompleteIsWhole ==
    \A t \in Ids : st[t] = "complete" => got[t] = Parts /\ ~bad[t]

\* Never more transfers held than there is room for.
WithinRoom == Cardinality(Open) <= Room

\* Only the package the owner reviewed is ever installed.
OnlyReviewedInstalled == installed \in {"none", "reviewed"}

\* No read or use of bytes that are not whole, nor by another connection.
NoBreach == ~breach

\* Each transfer is used whole at most once: its use ends it.
UsedOnce == \A t \in Ids : uses[t] = 1 => st[t] = "none"

\* Every transfer still held belongs to a connection still open: a closed
\* connection holds nothing.
HeldByOpenConnection == \A t \in Ids : st[t] # "none" => own[t] \in live
====
