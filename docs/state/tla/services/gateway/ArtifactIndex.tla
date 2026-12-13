---- MODULE ArtifactIndex ----
\* The Library's listing of one chat's artifacts, kept in the metadata DB so
\* the Library can page artifacts without loading every chat's session. The
\* session snapshot owns every fact, read through the existing head owner
\* published_files; the listing is a copy written only by the drain, which
\* reads state, never events.
\* A save whose batch holds an artifact change (a publish, a new version, an
\* unpublish, or one retained from an earlier failed save) takes the
\* listing's own lock of the chat, marks the chat owed with a fresh token,
\* commits the snapshot while still holding the lock (in a task of its own,
\* so a caller that stops waiting does not let it go), and wakes the drain.
\* If the owed write fails, the save is refused and its change stays
\* pending for the next save; a commit can fail the same way. An erase of
\* the chat's history, or a discard of history this build cannot read, is
\* marked owed first in the same way. The drain reads the committed heads
\* and the owed token under that lock, then replaces the chat's listing
\* rows in one
\* metadata-DB transaction: an unchanged head keeps its seq, a changed one
\* takes the next seq, a removed artifact's row is deleted with its opened
\* marks, and the owed row is cleared only if it still holds the token read.
\* One drain of a chat runs at a time. The gateway can stop at any point;
\* the owed row survives, and at start the drain takes every owed chat. A
\* listing file that is new (first run, a restore, a reset, or another
\* version replaced) is created with every chat owed in the transaction
\* that creates it, while the gateway is stopped; a restore can bring any
\* snapshot.
\* One reader walks the listing newest first by seq, one row a page,
\* admitting the chat lazily with Cedar ArtifactRead once per request; the
\* reader opens an artifact and its opened mark is written; the share can
\* be revoked. The listing file can be made again between two pages (a
\* restart that finds it of another version or unreadable); its rows come
\* back with new seqs, so a cursor carries the file's incarnation and a page
\* asked with another file's cursor is refused, and the reader starts again.
EXTENDS Naturals, FiniteSets

CONSTANTS Arts, MaxV, MaxSaves, MaxFaults

VARIABLES mode, snap, obs, sv, tok, owed, erased, dr, again, row, seq, gone,
          up, faults, shared, mark, opening, badMark,
          wst, cur, seen, stable, dup, walkShared, leak, inc, walkInc
vars == <<mode, snap, obs, sv, tok, owed, erased, dr, again, row, seq, gone,
          up, faults, shared, mark, opening, badMark,
          wst, cur, seen, stable, dup, walkShared, leak, inc, walkInc>>

\* An artifact's head: 0 never published, 1..MaxV its newest version, Rm
\* removed. Heads of one artifact only move up; an id is never listed
\* again after it is removed.
Rm == MaxV + 1
\* The artifact the reader opens.
MarkArt == CHOOSE a \in Arts : \A b \in Arts : a <= b
Shown(h) == h \in 1..MaxV

\* snap[a]: its head in the committed snapshot, as published_files reads it.
\* obs[a]: its head in the SDK's observed conversation (snap plus the
\*   pending changes), held in memory.
\* sv: the write in progress after its owed mark: "idle" none; "owed" a
\*   save holding the listing's lock of the chat; "erase" an erase or a
\*   discard holding it; "loose" a save still running whose lock was let go
\*   (only when the guard is not held to the end, a control).
\* tok: the listing file's owed-token sequence.
\* owed: the chat's owed row: 0 none, else the token last written to it.
\* erased: the chat's history was erased; its identity is not used again.
\* dr: listing writes read but not yet written, in memory: [h |-> heads,
\*   t |-> owed token]. Only the drain makes them,
\*   unless the listing is fed from the heads a save emits (a control).
\* again: the walk's one repeated drain over a chat that owes nothing ran.
\* row[a]: the listing row: [h |-> head, s |-> seq]; head 0 is no row.
\* seq: the metadata DB's listing sequence.
\* gone[a]: the listing applied a's removed head (ghost).
\* shared: the reader holds a share of the chat. mark: the reader's
\*   opened mark of MarkArt. opening: an Open admitted, its mark not yet
\*   written. badMark: a mark was written while its row was not listed
\*   (ghost).
\* The reader's walk: wst ("idle", "walk", "done", "refused"), cur its seq cursor
\*   (0 before the first page), seen the rows given, stable the rows shown
\*   with one head since the walk began, dup a row given twice,
\*   walkShared the share as admitted when the walk began, leak a row
\*   given while the reader held no share (ghost).
\* inc: the listing file's incarnation; walkInc the incarnation the walk's
\*   cursor carries.

\* mode: which part of the world moves, chosen once, so each part is
\* followed in full within the state bound. "outbox": unpublish, failed
\* owed writes and commits, erase and discard, a gateway stop at any
\* point, a new listing file and the drain. "walk": a reader's walk over two artifacts with second
\* versions landing and a revoke during it. "marks": opened marks, a
\* revoke and an unpublish. "remake": a reader's walk over two artifacts'
\* first versions while the listing file is made again between pages.
Modes == {"outbox", "walk", "marks", "remake"}

Init ==
  /\ mode \in Modes
  /\ snap = [a \in Arts |-> 0] /\ obs = [a \in Arts |-> 0]
  /\ sv = "idle" /\ tok = 0 /\ owed = 0 /\ erased = FALSE
  /\ dr = {} /\ again = FALSE
  /\ row = [a \in Arts |-> [h |-> 0, s |-> 0]] /\ seq = 0
  /\ gone = [a \in Arts |-> FALSE]
  /\ up = TRUE /\ faults = 0
  /\ shared = TRUE /\ mark = FALSE /\ opening = FALSE /\ badMark = FALSE
  /\ wst = "idle" /\ cur = 0 /\ seen = {} /\ stable = {} /\ dup = FALSE
  /\ walkShared = FALSE /\ leak = FALSE
  /\ inc = 0 /\ walkInc = 0

Reader == <<wst, cur, seen, dup, walkShared, leak, walkInc>>
Marks == <<mark, opening, badMark>>
Store == <<snap, obs, sv, tok, owed, erased, dr, again, inc>>

Visible(a) == Shown(row[a].h)
RowExists(a) == row[a].h # 0

\* The listing as the Library reads it is the snapshot: the same
\* artifacts shown, each at its newest version.
Match == \A a \in Arts : /\ Visible(a) = Shown(snap[a])
                         /\ Shown(snap[a]) => row[a].h = snap[a]

\* A first version; in the walk a second version, elsewhere an unpublish.
NextHeads(h) ==
  IF mode = "walk" THEN (IF h < MaxV THEN {h + 1} ELSE {})
  ELSE IF mode = "remake" THEN (IF h = 0 THEN {1} ELSE {})
  ELSE (IF h = 0 THEN {1} ELSE {Rm})

\* The write marks the chat owed with a fresh token, under the listing's
\* lock of the chat, before it touches the snapshot.
OweRow == owed' = tok + 1

\* The owed write either lands and the write w goes on holding the lock,
\* or fails in the outbox and the write is refused: the lock is let go
\* and the snapshot is not touched.
Owe(w) ==
  /\ tok' = tok + 1
  /\ \/ OweRow /\ sv' = w
     \/ mode = "outbox" /\ sv' = "idle" /\ UNCHANGED owed

\* Outside the walk one artifact is followed: the rules there are about
\* one artifact's heads, and a second only multiplies the states.
OneArt(a) == mode \in {"walk", "remake"} \/ a = MarkArt

\* One drain of a chat at a time.
DrainOne == dr = {}

\* The drain reads under the listing's lock of the chat: no write of the
\* chat is between its owed mark and its end while the drain reads.
DrainLock == sv \in {"idle", "loose"}

\* A save's task holds the lock until the inner save ends, even when its
\* caller stops waiting.
HoldsGuard == TRUE

\* publish_file or unpublish records a change in the observed
\* conversation and saves it. A refused save leaves it pending.
Change(a) ==
  /\ up /\ sv = "idle" /\ tok < MaxSaves /\ obs[a] # Rm /\ OneArt(a)
  /\ ~erased
  /\ \E n \in NextHeads(obs[a]) : obs' = [obs EXCEPT ![a] = n]
  /\ Owe("owed")
  /\ UNCHANGED <<again, inc, snap, erased, dr, row, seq, gone, up, faults, shared,
                 Marks, stable, Reader>>

\* Any later save carries a change an earlier failed save left pending,
\* and marks the chat owed for it too.
SaveRetained ==
  /\ up /\ sv = "idle" /\ obs # snap /\ tok < MaxSaves
  /\ Owe("owed")
  /\ UNCHANGED <<again, inc, snap, obs, erased, dr, row, seq, gone, up, faults,
                 shared, Marks, stable, Reader>>

\* The save's caller stops waiting. Only a guard not held to the end lets
\* the lock go with it while the inner save still runs.
CallerLeaves ==
  /\ up /\ sv = "owed" /\ ~HoldsGuard
  /\ sv' = "loose"
  /\ UNCHANGED <<again, inc, snap, obs, tok, owed, erased, dr, row, seq, gone, up,
                 faults, shared, Marks, stable, Reader>>

\* The listing is fed from the state the drain reads, not from the heads a
\* save emits. Only the outbox, where a removal races its own event, is
\* followed fed that way (a control).
EventFed == FALSE

\* The snapshot commit.
SaveCommit ==
  /\ up /\ sv \in {"owed", "loose"}
  /\ snap' = obs /\ sv' = "idle"
  /\ dr' = IF EventFed /\ mode = "outbox" THEN dr \cup {[h |-> obs, t |-> tok]} ELSE dr
  /\ UNCHANGED <<again, inc, obs, tok, owed, erased, row, seq, gone, up, faults,
                 shared, Marks, stable, Reader>>

\* The commit fails: the snapshot is unchanged; the change stays pending.
SaveFails ==
  /\ up /\ sv \in {"owed", "loose"} /\ mode = "outbox"
  /\ sv' = "idle"
  /\ UNCHANGED <<again, inc, snap, obs, tok, owed, erased, dr, row, seq, gone, up,
                 faults, shared, Marks, stable, Reader>>

\* An erase, or a discard of unreadable history, is marked owed first.
EraseMarks == TRUE

EraseStart ==
  /\ up /\ sv = "idle" /\ mode = "outbox" /\ ~erased /\ tok < MaxSaves
  /\ IF EraseMarks THEN Owe("erase")
     ELSE sv' = "erase" /\ UNCHANGED <<tok, owed>>
  /\ UNCHANGED <<again, inc, snap, obs, erased, dr, row, seq, gone, up, faults,
                 shared, Marks, stable, Reader>>

\* The erase empties the history; pending changes go with it.
Empty == [a \in Arts |-> 0]

EraseCommit ==
  /\ up /\ sv = "erase"
  /\ snap' = Empty /\ obs' = Empty /\ erased' = TRUE /\ sv' = "idle"
  /\ UNCHANGED <<again, inc, tok, owed, dr, row, seq, gone, up, faults, shared,
                 Marks, stable, Reader>>

\* An erase that fails may have reset the history already, or not.
EraseFails ==
  /\ up /\ sv = "erase"
  /\ sv' = "idle"
  /\ \/ UNCHANGED <<snap, obs>>
     \/ snap' = Empty /\ obs' = Empty
  /\ UNCHANGED <<again, inc, tok, owed, erased, dr, row, seq, gone, up, faults,
                 shared, Marks, stable, Reader>>

\* An unchanged head keeps its row and seq.
KeepsSeq(a, e) == row[a].h = e.h[a]
\* A removed artifact's row is deleted; state-based, so nothing brings it
\* back.
RowOf(x) == IF Shown(x) THEN x ELSE 0
\* The owed row is cleared only when it still holds the token read.
Clears(e) == owed = e.t
\* The opened marks of an artifact go with its listing row.
MarkStays(e) == RowOf(e.h[MarkArt]) # 0

Ch(e) == {a \in Arts : Shown(e.h[a]) /\ ~KeepsSeq(a, e)}
Rank(a, C) == Cardinality({b \in C : b <= a})

\* One metadata-DB transaction replacing the chat's rows with e's heads.
Replace(e) ==
  /\ row' = [a \in Arts |-> IF a \in Ch(e)
                            THEN [h |-> e.h[a], s |-> seq + Rank(a, Ch(e))]
                            ELSE IF Shown(e.h[a]) THEN row[a]
                            ELSE [h |-> RowOf(e.h[a]), s |-> 0]]
  /\ seq' = seq + Cardinality(Ch(e))
  /\ owed' = IF Clears(e) THEN 0 ELSE owed
  /\ gone' = [a \in Arts |-> gone[a] \/ e.h[a] = Rm]
  /\ mark' = (mark /\ MarkStays(e))
  /\ stable' = stable \ {a \in Arts : row'[a].h # row[a].h}

DrainRead ==
  /\ up /\ owed > 0 /\ DrainOne /\ DrainLock /\ mode = "outbox"
  /\ dr' = dr \cup {[h |-> snap, t |-> owed]}
  /\ UNCHANGED <<again, inc, snap, obs, sv, tok, owed, erased, row, seq, gone, up,
                 faults, shared, Marks, stable, Reader>>

\* Outside the outbox the drain runs whole at once, under the lock. In the
\* walk it can also run once over a chat that owes nothing, as a repeated
\* wake does; it must then change nothing.
DrainNow ==
  /\ up /\ sv = "idle" /\ dr = {} /\ mode # "outbox"
  /\ \/ owed > 0 /\ UNCHANGED again
     \/ owed = 0 /\ mode = "walk" /\ ~again /\ again' = TRUE
  /\ Replace([h |-> snap, t |-> owed])
  /\ UNCHANGED <<snap, obs, sv, tok, erased, dr, inc, up, faults, shared,
                 opening, badMark, Reader>>

DrainWrite(e) ==
  /\ up /\ e \in dr
  /\ Replace(e)
  /\ dr' = dr \ {e}
  /\ UNCHANGED <<again, inc, snap, obs, sv, tok, erased, up, faults, shared,
                 opening, badMark, Reader>>

\* The gateway stops: everything in memory is lost, pending changes too.
Stop ==
  /\ up /\ faults < MaxFaults /\ mode = "outbox"
  /\ up' = FALSE /\ faults' = faults + 1
  /\ obs' = snap /\ sv' = "idle" /\ dr' = {}
  /\ opening' = FALSE
  /\ UNCHANGED <<again, inc, snap, tok, owed, erased, row, seq, gone, shared, mark,
                 badMark, stable, Reader>>

\* At start the drain takes every owed chat; the drain actions above are
\* enabled by the owed row alone.
Start ==
  /\ ~up /\ up' = TRUE
  /\ UNCHANGED <<again, inc, snap, obs, sv, tok, owed, erased, dr, row, seq, gone,
                 faults, shared, Marks, stable, Reader>>

\* While the gateway is stopped the listing file is new: first run, a
\* restore (which can bring any snapshot back), a store reset, or a file of
\* another version replaced. The file is created empty with every chat
\* owed, in the transaction that creates it.
RebuildMarks == TRUE

Rebuild ==
  /\ ~up /\ mode = "outbox" /\ tok < MaxSaves
  /\ \E s \in [Arts -> 0..Rm] :
       /\ \A a \in Arts : ~OneArt(a) => s[a] = 0
       /\ snap' = s /\ obs' = s
  /\ row' = [a \in Arts |-> [h |-> 0, s |-> 0]] /\ seq' = 0
  /\ gone' = [a \in Arts |-> FALSE] /\ erased' = FALSE
  /\ IF RebuildMarks THEN owed' = tok + 1 /\ tok' = tok + 1
     ELSE UNCHANGED <<owed, tok>>
  /\ UNCHANGED <<again, inc, sv, dr, up, faults, shared, Marks, stable, Reader>>

\* The share is revoked. The reader's marks stay; they are shown only
\* through the listing join and the admission.
Revoke ==
  /\ up /\ shared /\ mode \in {"walk", "marks"}
  /\ shared' = FALSE
  /\ UNCHANGED <<Store, row, seq, gone, up, faults, Marks, stable, Reader>>

\* artifact.opened: Cedar ArtifactRead admits the reader on a shown row.
OpenAdmit ==
  /\ up /\ shared /\ mode = "marks" /\ Visible(MarkArt) /\ ~opening /\ ~mark
  /\ opening' = TRUE
  /\ UNCHANGED <<Store, row, seq, gone, up, faults, shared, mark, badMark,
                 stable, Reader>>

\* The mark write checks in its own listing transaction that the row is
\* still listed. The share lives in another store, so a revoke can land
\* between the admission and the write: the mark is then written but, as
\* every mark, shown only through the reader's admission.
Listed == Visible(MarkArt)

MarkWrite ==
  /\ up /\ opening
  /\ mark' = (mark \/ Listed)
  /\ badMark' = (badMark \/ (Listed /\ ~Visible(MarkArt)))
  /\ opening' = FALSE
  /\ UNCHANGED <<Store, row, seq, gone, up, faults, shared, stable, Reader>>

\* A mark is shown only through the join with its listing row and the
\* reader's admission.
MarkJoin == Visible(MarkArt)
MarkAdmit == shared
MarkShown == mark /\ MarkJoin /\ MarkAdmit

\* The page's order and cursor: seq, newest first.
Key(a) == row[a].s
After(k) == cur = 0 \/ k < cur
\* Each request admits the chat lazily with Cedar ArtifactRead, memoised
\* for that request only.
PageAdmit == shared
\* whole: no admitted chat is owed.
Whole == owed = 0
\* A cursor is taken only in the file whose incarnation it carries.
CursorFresh == cur = 0 \/ walkInc = inc

StartWalk ==
  /\ up /\ wst = "idle" /\ mode \in {"walk", "remake"}
  /\ wst' = "walk" /\ cur' = 0 /\ seen' = {} /\ walkShared' = shared
  /\ walkInc' = inc
  /\ stable' = {a \in Arts : Visible(a)}
  /\ UNCHANGED <<Store, row, seq, gone, up, faults, shared, Marks, dup, leak>>

\* A page asked with another file's cursor is refused; the reader starts
\* again from the first page.
Refused ==
  /\ up /\ wst = "walk" /\ ~CursorFresh
  /\ wst' = "refused"
  /\ UNCHANGED <<Store, row, seq, gone, up, faults, shared, Marks, stable,
                 cur, seen, dup, walkShared, leak, walkInc>>

Page ==
  /\ up /\ wst = "walk" /\ CursorFresh
  /\ LET rows == {a \in Arts : Visible(a) /\ After(Key(a))}
     IN IF rows = {} \/ ~PageAdmit
        THEN /\ wst' = "done"
             /\ UNCHANGED <<cur, seen, dup, leak>>
        ELSE \E r \in rows :
               /\ \A s \in rows : Key(s) <= Key(r)
               /\ dup' = (dup \/ r \in seen)
               /\ leak' = (leak \/ ~shared)
               /\ seen' = seen \cup {r}
               /\ cur' = Key(r)
               /\ UNCHANGED wst
  /\ UNCHANGED <<Store, row, seq, gone, up, faults, shared, Marks, stable,
                 walkShared, walkInc>>

\* In the remake part, once, the listing file is made again between two pages (a
\* restart found it of another version or unreadable): a new incarnation,
\* no rows, seq from 0, the chat owed until the drain lists it again.
Remake ==
  /\ up /\ mode = "remake" /\ inc = 0 /\ sv = "idle" /\ wst = "walk" /\ cur # 0
  /\ inc' = 1
  /\ row' = [a \in Arts |-> [h |-> 0, s |-> 0]] /\ seq' = 0
  /\ owed' = tok + 1 /\ tok' = tok + 1
  /\ stable' = {}
  /\ UNCHANGED <<snap, obs, sv, erased, dr, again, gone, up, faults, shared,
                 Marks, Reader>>

Next ==
  /\ UNCHANGED mode
  /\ \/ SaveRetained \/ CallerLeaves \/ SaveCommit \/ SaveFails
     \/ EraseStart \/ EraseCommit \/ EraseFails
     \/ DrainRead \/ DrainNow \/ Stop \/ Start \/ Rebuild
     \/ Revoke \/ OpenAdmit \/ MarkWrite \/ StartWalk \/ Page
     \/ Refused \/ Remake
     \/ \E a \in Arts : Change(a)
     \/ \E e \in dr : DrainWrite(e)

Spec == Init /\ [][Next]_vars

Quiet == up /\ sv = "idle" /\ dr = {}

\* Once nothing is owed and nothing is in flight, the listing is the
\* snapshot, whatever stopped, failed or landed before.
Converges == (Quiet /\ Whole) => Match

\* A page says whole only while the listing is the snapshot.
WholeOnlyWhenNothingOwed == up /\ Whole => Match

\* Once the listing deleted a removed artifact's row, it never shows it
\* again.
RemovedStaysRemoved == \A a \in Arts : gone[a] => ~Visible(a)

\* A walk never gives one row twice.
WalkNoRepeat == ~dup

\* A finished walk, by a reader still holding the share, gave every row
\* shown with one head for the whole walk.
WalkMissesNone == (wst = "done" /\ shared) => stable \subseteq seen

\* A page gives a row only while the reader holds a share of its chat.
PagesOnlyWhileShared == ~leak

\* An opened mark is shown only while the reader holds the share and the
\* artifact is listed.
MarkShownOnlyWhileReadable == MarkShown => shared /\ Visible(MarkArt)

\* An opened mark goes with its listing row.
MarkGoesWithItsRow == mark => RowExists(MarkArt)

\* A mark is written only while its row is listed.
MarkWrittenOnlyWhileListed == ~badMark
====
