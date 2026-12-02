---- MODULE AppPackageTransfer ----
\* An app package held by the gateway in parts, for apps.starter, apps.review,
\* apps.install and apps.read past one socket frame
\* (crates/nessa-gateway/src/installed_apps/transfer.rs,
\* crates/nessa-gateway/src/installed_apps/application.rs,
\* crates/nessa-gateway/src/product/installed_apps.rs).
\* Two owners, two transfer ids, room for one transfer at a time, a package
\* of two parts. A client sends either the package the owner reviewed or
\* another one, and each part it sends is either the declared bytes or not.
EXTENDS Naturals, FiniteSets, TLC

Owners == {"a", "b"}
Ids == {"t1", "t2"}
Parts == 2
Room == 1
NoOwner == "none"

VARIABLES st, own, got, bad, content, installed, breach, uses

vars == <<st, own, got, bad, content, installed, breach, uses>>

\* st[t]: none (no such transfer, or it ended), receiving, complete.
\* own[t]: the principal that began it.
\* got[t]: how many parts are taken, in order.
\* bad[t]: some taken part was not the bytes the begin declared (its digest).
\* content[t]: what the declared bytes decode to: the package the owner
\*   reviewed, or another one (a part swapped after review, sent as its own
\*   whole upload).
\* installed: what apps.install installed.
\* breach: a use the gateway must never answer happened: a read or a use of
\*   bytes that are not whole, or by someone other than the owner.
\* uses[t]: 1 once the transfer now under id t was used whole: by the
\*   method that names it, or by the read of its last range. Each transfer
\*   has one consumer, and that use ends it, so its room is free again
\*   without waiting for it to go idle.

Init ==
    /\ st = [t \in Ids |-> "none"]
    /\ own = [t \in Ids |-> NoOwner]
    /\ got = [t \in Ids |-> 0]
    /\ bad = [t \in Ids |-> FALSE]
    /\ content = [t \in Ids |-> "reviewed"]
    /\ installed = "none"
    /\ breach = FALSE
    /\ uses = [t \in Ids |-> 0]

Open == {t \in Ids : st[t] # "none"}

\* A transfer that ends keeps nothing: its id is free again.
Ended(t) ==
    /\ st' = [st EXCEPT ![t] = "none"]
    /\ own' = [own EXCEPT ![t] = NoOwner]
    /\ got' = [got EXCEPT ![t] = 0]
    /\ bad' = [bad EXCEPT ![t] = FALSE]
    /\ content' = [content EXCEPT ![t] = "reviewed"]

\* apps.transferBegin {size, digest}: room is taken for the declared size.
Begin(o, t, c) ==
    /\ st[t] = "none"
    /\ Cardinality(Open) < Room
    /\ st' = [st EXCEPT ![t] = "receiving"]
    /\ own' = [own EXCEPT ![t] = o]
    /\ got' = [got EXCEPT ![t] = 0]
    /\ bad' = [bad EXCEPT ![t] = FALSE]
    /\ content' = [content EXCEPT ![t] = c]
    /\ uses' = [uses EXCEPT ![t] = 0]
    /\ UNCHANGED <<installed, breach>>

\* An answer too large for one frame: the gateway holds the package it made
\* as a complete transfer the owner reads back.
Hold(o, t) ==
    /\ st[t] = "none"
    /\ Cardinality(Open) < Room
    /\ st' = [st EXCEPT ![t] = "complete"]
    /\ own' = [own EXCEPT ![t] = o]
    /\ got' = [got EXCEPT ![t] = Parts]
    /\ bad' = [bad EXCEPT ![t] = FALSE]
    /\ content' = [content EXCEPT ![t] = "reviewed"]
    /\ uses' = [uses EXCEPT ![t] = 0]
    /\ UNCHANGED <<installed, breach>>

\* apps.transferWrite at the offset the transfer stands at. The last part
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
    /\ UNCHANGED <<installed, breach, uses>>

\* A part at any other offset, a repeat or a gap, ends the transfer.
WriteOutOfOrder(o, t) ==
    /\ st[t] = "receiving" /\ own[t] = o
    /\ Ended(t)
    /\ UNCHANGED <<installed, breach, uses>>

\* Whether user `o` may use transfer `t` now: its owner, and only whole.
Usable(o, t) == st[t] = "complete" /\ own[t] = o

\* The manifest digest of the held package is the one the owner reviewed.
Verified(t) == content[t] = "reviewed"

\* The facts a use must never be answered without: the owner asks, and the
\* bytes are whole.
Sound(o, t) == own[t] = o /\ st[t] = "complete" /\ got[t] = Parts /\ ~bad[t]

\* apps.transferRead: a range of a transfer, answered only when usable.
\* A range short of the end leaves it held.
Read(o, t) ==
    /\ st[t] # "none"
    /\ breach' = (breach \/ (Usable(o, t) /\ ~Sound(o, t)))
    /\ UNCHANGED <<st, own, got, bad, content, installed, uses>>

\* Using a transfer whole: the read of its last range, or the method that
\* names it. A usable one is used once and ends.
Use(o, t) ==
    /\ uses' = [uses EXCEPT ![t] = 1]
    /\ Ended(t)

\* apps.transferRead of the last range.
ReadToEnd(o, t) ==
    /\ st[t] # "none"
    /\ breach' = (breach \/ (Usable(o, t) /\ ~Sound(o, t)))
    /\ IF Usable(o, t)
       THEN Use(o, t)
       ELSE UNCHANGED <<st, own, got, bad, content, uses>>
    /\ UNCHANGED installed

\* apps.install {transfer, reviewedDigest}: a usable transfer's bytes are
\* verified again and installed only when their manifest digest is the
\* reviewed one. The transfer ends either way: a retry sends the bytes again.
Install(o, t) ==
    /\ st[t] # "none"
    /\ installed' = IF Usable(o, t) /\ Verified(t) THEN content[t] ELSE installed
    /\ breach' = (breach \/ (Usable(o, t) /\ ~Sound(o, t)))
    /\ IF Usable(o, t)
       THEN Use(o, t)
       ELSE UNCHANGED <<st, own, got, bad, content, uses>>

\* A transfer untouched for its time ends; so does any one, at any moment,
\* when the gateway restarts (it is held in memory only).
Expire(t) ==
    /\ st[t] # "none"
    /\ Ended(t)
    /\ UNCHANGED <<installed, breach, uses>>

Next ==
    \/ \E o \in Owners, t \in Ids, c \in {"reviewed", "other"} : Begin(o, t, c)
    \/ \E o \in Owners, t \in Ids : Hold(o, t)
    \/ \E o \in Owners, t \in Ids, g \in BOOLEAN : Write(o, t, g)
    \/ \E o \in Owners, t \in Ids : WriteOutOfOrder(o, t)
    \/ \E o \in Owners, t \in Ids : Read(o, t)
    \/ \E o \in Owners, t \in Ids : ReadToEnd(o, t)
    \/ \E o \in Owners, t \in Ids : Install(o, t)
    \/ \E t \in Ids : Expire(t)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ st \in [Ids -> {"none", "receiving", "complete"}]
    /\ own \in [Ids -> Owners \cup {NoOwner}]
    /\ got \in [Ids -> 0..Parts]
    /\ bad \in [Ids -> BOOLEAN]
    /\ content \in [Ids -> {"reviewed", "other"}]
    /\ installed \in {"none", "reviewed", "other"}
    /\ breach \in BOOLEAN
    /\ uses \in [Ids -> 0..1]

\* A complete transfer holds exactly the declared bytes, every part of them.
CompleteIsWhole ==
    \A t \in Ids : st[t] = "complete" => got[t] = Parts /\ ~bad[t]

\* Never more transfers held than there is room for.
WithinRoom == Cardinality(Open) <= Room

\* Only the package the owner reviewed is ever installed.
OnlyReviewedInstalled == installed \in {"none", "reviewed"}

\* No read or use of bytes that are not whole, nor by another principal.
NoBreach == ~breach

\* Each transfer is used whole at most once: its use ends it.
UsedOnce == \A t \in Ids : uses[t] = 1 => st[t] = "none"

\* Every transfer still held has the owner that began it.
HeldHasOwner == \A t \in Ids : st[t] # "none" => own[t] \in Owners
====
