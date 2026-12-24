---- MODULE ArtifactDraftSave ----
\* How the person's draft of one markdown artifact reaches the gateway: the
\* local autosave, the commit and its answer, a lost answer and the retry.
\* Split from ArtifactDraft.tla (the merge) to stay under the state bound;
\* the draft has the same one owner, ArtifactDrafts, the only sender of
\* commits and the owner of their request ids, and one writer (the main
\* window).
\*
\* Content is per block as in ArtifactDraft.tla. Here the person types
\* only into b1 ("t1", "t2" or a deletion) and the agent changes only b2
\* ("o1"), so every merge is clean (conflicts are ArtifactDraft.tla).
\* Every change to the draft is written to the autosave at once; the write
\* can fail, and the draft then stays in memory and the window shows "Not
\* saved on this device". A commit (Done, close, switching file, the timer)
\* sends [rid, base, c]. It may never reach the gateway, or be decided and
\* its answer lost: the owner sees only that no answer came, and may send
\* again: the same request id only with the same bytes on the same base,
\* anything else a new id. The gateway answers a known request id with its
\* receipt first, then stale, the version cap, append. While a commit is on
\* its way the person keeps typing.
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS VerCap, MaxTypes, MaxRids

Blk == {"b1", "b2"}
Del == "del"
V1 == [b \in Blk |-> IF b = "b1" THEN "x" ELSE "y"]
NoC == [b \in Blk |-> "none"]
NoDraft == [base |-> 0, c |-> NoC]
NoReq == [rid |-> 0, base |-> 0, c |-> NoC]
Typed(k) == IF k = 1 THEN "t1" ELSE "t2"
NoAns == [kind |-> "none", ver |-> 0]

VARIABLES vers, mem, disk, unsaved, dst, sent, ans, nextRid, receipt, typed, ntyped, agent
vars == <<vers, mem, disk, unsaved, dst, sent, ans, nextRid, receipt, typed, ntyped, agent>>

\* vers: the versions' contents. mem, disk: the draft in memory and in the
\*   autosave; unsaved: the last autosave write failed (shown).
\* dst: none, editing, committing, failed (no answer came), cap.
\* sent: the last commit sent; ans: its answer on its way.
\* nextRid: the owner's next request id. receipt: the gateway's, [rid, ver].
\* typed: the person's typing still standing, [v, at] (at: the draft's base
\*   when typed); typing over it drops it. ntyped: how often the person
\*   typed. agent: the agent published.

Init ==
  /\ vers = <<V1>> /\ mem = NoDraft /\ disk = NoDraft /\ unsaved = FALSE
  /\ dst = "none" /\ sent = NoReq /\ ans = NoAns
  /\ nextRid = 1 /\ receipt = {} /\ typed = {} /\ ntyped = 0 /\ agent = FALSE

Newest == Len(vers)

Persist(m) ==
  /\ mem' = m
  /\ \/ disk' = m /\ unsaved' = FALSE
     \/ unsaved' = TRUE /\ UNCHANGED disk

Save(m) == mem' = m /\ disk' = m /\ unsaved' = FALSE
Clear == mem' = NoDraft /\ disk' = NoDraft /\ unsaved' = FALSE /\ dst' = "none"

\* The person types into b1 (or deletes it); the first change starts the
\* draft on the newest version.
Type ==
  /\ dst \in {"none", "editing", "committing", "failed", "cap"}
  /\ ntyped < MaxTypes /\ ntyped' = ntyped + 1
  /\ LET m == IF dst = "none" THEN [base |-> Newest, c |-> vers[Newest]] ELSE mem
     IN \E v \in {Typed(ntyped + 1), Del} :
          /\ m.c.b1 # Del /\ m.c.b1 # v
          /\ typed' = {[v |-> v, at |-> m.base]}
          /\ Persist([m EXCEPT !.c.b1 = v])
          /\ dst' = IF dst = "none" THEN "editing" ELSE dst
  /\ UNCHANGED <<vers, sent, ans, nextRid, receipt, agent>>

Changed == mem.c # vers[mem.base]

Known(rid) == {x \in receipt : x.rid = rid}
Decide(q) ==
  IF Known(q.rid) # {} THEN [kind |-> "ok", ver |-> (CHOOSE x \in Known(q.rid) : TRUE).ver]
  ELSE IF q.base # Newest THEN [kind |-> "stale", ver |-> 0]
  ELSE IF Newest >= VerCap THEN [kind |-> "version_limit_reached", ver |-> 0]
  ELSE [kind |-> "ok", ver |-> Newest + 1]

Commit ==
  /\ dst \in {"editing", "failed"} /\ Changed
  /\ LET same == dst = "failed" /\ mem.c = sent.c /\ mem.base = sent.base
         rid == IF same THEN sent.rid ELSE nextRid
         q == [rid |-> rid, base |-> mem.base, c |-> mem.c]
         g == Decide(q)
         adds == g.kind = "ok" /\ Known(rid) = {}
     IN /\ same \/ nextRid <= MaxRids
        /\ sent' = q
        /\ nextRid' = IF same THEN nextRid ELSE nextRid + 1
        /\ dst' = "committing"
        /\ \/ /\ vers' = IF adds THEN Append(vers, q.c) ELSE vers
              /\ receipt' = IF adds THEN receipt \cup {[rid |-> rid, ver |-> g.ver]} ELSE receipt
              /\ ans' \in {g, [kind |-> "lost", ver |-> 0]}
           \/ /\ ans' = [kind |-> "lost", ver |-> 0]
              /\ UNCHANGED <<vers, receipt>>
  /\ UNCHANGED <<mem, disk, unsaved, typed, ntyped, agent>>

\* Clean merge of (base, draft, newest): the person's b1, the newest's b2.
Merged == [base |-> Newest, c |-> [b \in Blk |-> IF mem.c[b] # vers[mem.base][b]
                                               THEN mem.c[b] ELSE vers[Newest][b]]]

Answer ==
  /\ dst = "committing" /\ ans.kind # "none"
  /\ ans' = NoAns
  /\ CASE ans.kind = "ok" ->
            IF mem.c = sent.c
            THEN Clear
            ELSE Save([base |-> ans.ver, c |-> mem.c]) /\ dst' = "editing"
       [] ans.kind = "stale" ->
            Save(Merged) /\ dst' = "editing"
       [] ans.kind = "lost" ->
            dst' = "failed" /\ UNCHANGED <<mem, disk, unsaved>>
       [] ans.kind = "version_limit_reached" ->
            dst' = "cap" /\ UNCHANGED <<mem, disk, unsaved>>
  /\ UNCHANGED <<vers, sent, nextRid, receipt, typed, ntyped, agent>>

SaveAgain ==
  /\ unsaved /\ disk' = mem /\ unsaved' = FALSE
  /\ UNCHANGED <<vers, mem, dst, sent, ans, nextRid, receipt, typed, ntyped, agent>>

\* The agent publishes a version changing b2.
Publish ==
  /\ ~agent /\ Newest < VerCap /\ agent' = TRUE
  /\ vers' = Append(vers, [vers[Newest] EXCEPT !.b2 = "o1"])
  /\ UNCHANGED <<mem, disk, unsaved, dst, sent, ans, nextRid, receipt, typed, ntyped>>

Next ==
  \/ Type
  \/ Commit \/ Answer \/ SaveAgain \/ Publish

Spec == Init /\ [][Next]_vars

\* Everything the person typed and did not type over is in the autosave, in
\* memory with "Not saved on this device" showing, or in a version from the
\* draft's base on.
DraftNeverDroppedSilently ==
  \A e \in typed :
    \/ disk.base # 0 /\ disk.c.b1 = e.v
    \/ mem.c.b1 = e.v /\ unsaved
    \/ \E i \in e.at..Newest : vers[i].b1 = e.v
====
