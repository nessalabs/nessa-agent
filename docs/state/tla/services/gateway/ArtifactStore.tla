---- MODULE ArtifactStore ----
\* One artifact's versions and their bytes. The bytes are a file, the record
\* is a row, and no transaction covers both. A write first puts a file under
\* a name no other write ever uses, then one store transaction names it. The
\* gateway can stop between any two steps and start again. Files left by a
\* stop are ArtifactSweep.tla.
EXTENDS Naturals, Sequences, FiniteSets, TLC

Reqs == {"r1", "r2"}
\* r1 publishes by name, reads no version first and is sent again once. r2
\* builds on the version it read, beside it.
Tries(r) == IF r = "r1" THEN 1 ELSE 0

VARIABLES files, rows, removed, receipt, w, dead, left
vars == <<files, rows, removed, receipt, w, dead, left>>

\* files: files on disk. rows: the file each version names, in order.
\* receipt[r]: the version r made (0: none). w[r]: st (idle, put, spare,
\* done), t the try, base the version it was built on, ans the answer (0:
\* none, refused or unknown). spare: decided, its own file still to be removed.
\* dead: files of the deleted artifact still to be removed, named in
\* the database since the transaction that deleted it. left: files a
\* stop or an unknown outcome left with nobody to remove them.

Init ==
  /\ files = {} /\ rows = <<>> /\ removed = FALSE
  /\ receipt = [r \in Reqs |-> 0]
  /\ w = [r \in Reqs |-> [st |-> "idle", t |-> 0, base |-> 0, ans |-> 0]]
  /\ dead = {} /\ left = {}

Named == {rows[i] : i \in 1..Len(rows)}

\* Controls replace these.
Blob(r) == <<r, w[r].t>>
Answered(r) == receipt[r] # 0
Gone == removed
Based(r) == r = "r2"
OnNewest(r) == ~Based(r) \/ w[r].base = Len(rows)

\* The file is written and flushed before anything names it. The
\* base is read once, at the first try.
Put(r) ==
  /\ w[r].st = "idle"
  /\ files' = files \cup {Blob(r)}
  /\ w' = [w EXCEPT ![r].st = "put", ![r].base = IF w[r].t = 0 THEN Len(rows) ELSE @]
  /\ UNCHANGED <<rows, removed, receipt, dead, left>>

\* One store transaction: the receipt first, then the artifact, then the
\* base. It adds the version and its receipt together.
Commit(r) ==
  /\ w[r].st = "put"
  /\ IF ~Answered(r) /\ ~Gone /\ OnNewest(r)
     THEN /\ rows' = Append(rows, Blob(r))
          /\ receipt' = [receipt EXCEPT ![r] = Len(rows) + 1]
          /\ w' = [w EXCEPT ![r].st = "done", ![r].ans = Len(rows) + 1]
     ELSE /\ w' = [w EXCEPT ![r].st = "spare", ![r].ans = receipt[r]]
          /\ UNCHANGED <<rows, receipt>>
  /\ UNCHANGED <<files, removed, dead, left>>

\* The database never said what became of the transaction. The writer cannot
\* tell, so it leaves the file for the sweep at the next start.
Unsure(r) ==
  /\ w[r].st = "put"
  /\ \/ /\ ~Answered(r) /\ ~Gone /\ OnNewest(r)
        /\ rows' = Append(rows, Blob(r))
        /\ receipt' = [receipt EXCEPT ![r] = Len(rows) + 1]
     \/ UNCHANGED <<rows, receipt>>
  /\ w' = [w EXCEPT ![r].st = "done"]
  /\ left' = left \cup {Blob(r)} /\ files' = files
  /\ UNCHANGED <<removed, dead>>

\* A write that made no version removes its own file.
Discard(r) ==
  /\ w[r].st = "spare"
  /\ files' = files \ {Blob(r)}
  /\ w' = [w EXCEPT ![r].st = "done"]
  /\ UNCHANGED <<rows, removed, receipt, dead, left>>

\* The answer was lost: the same request again.
Retry(r) ==
  /\ w[r].st = "done" /\ w[r].t < Tries(r)
  /\ w' = [w EXCEPT ![r].st = "idle", ![r].t = @ + 1]
  /\ UNCHANGED <<files, rows, removed, receipt, dead, left>>

\* The rows go in one transaction, which keeps the names of their files. The
\* files go after it, now or at any later deletion or start.
Delete ==
  /\ ~removed /\ rows # <<>>
  /\ removed' = TRUE /\ rows' = <<>> /\ dead' = dead \cup Named
  /\ UNCHANGED <<files, receipt, w, left>>

Unlink ==
  /\ dead # {} /\ files' = files \ dead /\ dead' = {}
  /\ UNCHANGED <<rows, removed, receipt, w, left>>

Held(r) == w[r].st \in {"put", "spare"}

Stop ==
  /\ \E r \in Reqs : Held(r)
  /\ left' = left \cup {Blob(r) : r \in {q \in Reqs : Held(q)}}
  /\ w' = [r \in Reqs |-> IF Held(r) THEN [w[r] EXCEPT !.st = "done", !.ans = 0] ELSE w[r]]
  /\ UNCHANGED <<files, rows, removed, receipt, dead>>

Next ==
  \/ \E r \in Reqs : Put(r) \/ Commit(r) \/ Unsure(r) \/ Discard(r) \/ Retry(r)
  \/ Delete \/ Unlink \/ Stop

Spec == Init /\ [][Next]_vars

\* Every version's bytes are there.
VersionHasBytes == Named \subseteq files

\* However often a request is sent, it makes one version, and an answer
\* names the version it made.
OneVersionPerRequest ==
  /\ \A i, j \in 1..Len(rows) : rows[i][1] = rows[j][1] => i = j
  /\ \A r \in Reqs : w[r].ans # 0 => w[r].ans = receipt[r]

\* No version is written over one its writer did not read.
NoneOverwritten ==
  \A r \in Reqs : Based(r) /\ receipt[r] # 0 => receipt[r] = w[r].base + 1

DeletedStaysDeleted == removed => rows = <<>>

\* A file no version names is being written or removed, or was left for the sweep.
NoStrayBytes ==
  \A b \in files : \/ b \in Named \/ b \in dead \/ b \in left
                   \/ \E r \in Reqs : Held(r) /\ b = Blob(r)
====
