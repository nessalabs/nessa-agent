---- MODULE ArtifactDraft ----
\* The person's draft of one markdown artifact on one desktop, merged onto
\* versions the agent writes meanwhile. The draft has one owner, the
\* ArtifactDrafts store keyed (gateway, conversation, artifactId). Only the
\* main window edits (a window of its own is view-only), so the draft has
\* one writer. The owner is the only sender of commits and owns their
\* request ids; views only read (ArtifactView.tla). How a commit travels
\* (the autosave, a lost answer, the retry and its request id) is
\* ArtifactDraftSave.tla; here a commit is decided and answered in one step.
\* The gateway's side is taken inline: stale, the version cap, append.
\*
\* Content is per block: b1 and b2, each holding a value; a deleted block
\* holds "del" (a deletion is a value, merged like any other). Version 1 is
\* [b1: "x", b2: "y"]. The person types "t1", "t2" into b1 or deletes it;
\* the agent publishes versions that change one block ("o1", "o2") or
\* delete b1, but never both delete b1 and change b2 in one artifact: the
\* desktop finds blocks by their text, so a deleted block beside a changed
\* one is a single run it cannot split, and any typing in that run is a
\* conflict for the person (never a silent merge), which per-block content
\* here cannot express. The merge's property test covers that run. (b2 is the block only the agent changes: what a clean merge
\* must take from the agent.) A draft is [base, c, kept]: the version it is built on, its
\* content, and the blocks where the person chose "Keep mine" over the
\* agent's change. A commit (Done, close, switching file, the timer) sends
\* [base, c, kept]: replace is kept # {}, and the gateway records the kept
\* blocks as an audited replacement. Stale is a block-level three-way merge
\* of (base, draft, newest): clean blocks merge, the person's deletions
\* too; a block both sides changed differently is a conflict the person
\* settles block by block ("Keep mine" or "Take theirs"). A stale answer
\* never loads the newest over the draft. "Keep mine" stands for a block
\* only until the agent changes that block again (then it is a conflict
\* again); for a block the agent did not touch again it is still a
\* replacement and is still audited. Typing while a conflict is open is
\* left out (as typing while editing).
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS VerCap, MaxTypes, MaxAgent

Blk == {"b1", "b2"}
Del == "del"
V1 == [b \in Blk |-> IF b = "b1" THEN "x" ELSE "y"]
NoC == [b \in Blk |-> "none"]
NoDraft == [base |-> 0, c |-> NoC, kept |-> {}]
Typed(k) == IF k = 1 THEN "t1" ELSE "t2"
Theirs(k) == IF k = 1 THEN "o1" ELSE "o2"

VARIABLES vers, mem, dst, conf, sent, typed, ever, agent
vars == <<vers, mem, dst, conf, sent, typed, ever, agent>>

\* vers: the versions, [c, src (agent, person), repl, over (the blocks its
\*   audit lists)].
\* mem: the owner's draft (its autosave is ArtifactDraftSave.tla).
\* dst: none (no draft), editing, conflict, cap.
\* conf: the blocks of an open conflict (they hold the person's text until
\*   settled).
\* sent: the content of the last commit sent for this draft (NoC once it
\*   was committed and the draft is done).
\* typed: the person's typing still standing, [b, v, on, at] (on: what
\*   the block held when typed, at: the draft's base then), one per block; typing over it or choosing
\*   "Take theirs" for its block drops it. ever: all of it, kept.
\* agent: how many versions the agent published.

Init ==
  /\ vers = <<[c |-> V1, src |-> "agent", repl |-> FALSE, over |-> {}]>>
  /\ mem = NoDraft /\ dst = "none" /\ conf = {} /\ sent = NoC
  /\ typed = {} /\ ever = {} /\ agent = 0

Newest == Len(vers)
C(v) == vers[v].c

\* The person types into a block (or deletes it). The first change starts
\* the draft on the newest version.
Type ==
  /\ dst \in {"none", "editing", "cap"}
  /\ Cardinality(ever) < MaxTypes
  /\ LET m == IF dst = "none" THEN [base |-> Newest, c |-> C(Newest), kept |-> {}] ELSE mem
     IN \E b \in {"b1"}, v \in {Typed(Cardinality(ever) + 1), Del} :
          /\ m.c[b] # Del /\ m.c[b] # v
          /\ LET e == [b |-> b, v |-> v, on |-> m.c[b], at |-> m.base]
             IN /\ typed' = {x \in typed : x.b # b} \cup {e}
                /\ ever' = ever \cup {e}
          /\ mem' = [m EXCEPT !.c[b] = v]
          /\ dst' = IF dst = "none" THEN "editing" ELSE dst
  /\ UNCHANGED <<vers, conf, sent, agent>>

\* The commit rule: only when the draft differs from the version it is
\* built on.
Changed == mem.c # C(mem.base)

\* The block-level three-way merge of (base a, draft d, newest n), with
\* kept the blocks the person already kept over the agent.
MergeBlock(a, d, n, kept, b) ==
  IF d[b] = a[b] THEN [v |-> n[b], conf |-> FALSE, keep |-> FALSE]
  ELSE IF n[b] = a[b] THEN [v |-> d[b], conf |-> FALSE, keep |-> b \in kept]
  ELSE IF n[b] = d[b] THEN [v |-> d[b], conf |-> FALSE, keep |-> FALSE]
  ELSE [v |-> d[b], conf |-> TRUE, keep |-> FALSE]

Merged ==
  LET r == [b \in Blk |-> MergeBlock(C(mem.base), mem.c, C(Newest), mem.kept, b)]
  IN [c |-> [b \in Blk |-> r[b].v], conf |-> {b \in Blk : r[b].conf},
      kept |-> {b \in Blk : r[b].keep}]

\* Done, close, switching file or the timer. The gateway decides and the
\* owner takes the answer: committed (the draft is done), stale (merge),
\* version_limit_reached (the draft stays, "keep editing locally").
Commit ==
  /\ dst = "editing" /\ Changed
  /\ IF mem.base # Newest
     THEN \* stale: the owner reads the newest and merges.
          /\ mem' = [base |-> Newest, c |-> Merged.c, kept |-> Merged.kept]
          /\ conf' = Merged.conf
          /\ dst' = IF Merged.conf = {} THEN "editing" ELSE "conflict"
          /\ sent' = mem.c
          /\ UNCHANGED vers
     ELSE IF Newest >= VerCap
     THEN dst' = "cap" /\ sent' = mem.c /\ UNCHANGED <<vers, mem, conf>>
     ELSE /\ vers' = Append(vers, [c |-> mem.c, src |-> "person",
                                   repl |-> mem.kept # {}, over |-> mem.kept])
          /\ mem' = NoDraft /\ dst' = "none" /\ sent' = NoC
          /\ UNCHANGED conf
  /\ UNCHANGED <<typed, ever, agent>>

\* The person settles one conflicting block.
KeepMine ==
  /\ dst = "conflict"
  /\ \E b \in conf :
       /\ mem' = [mem EXCEPT !.kept = @ \cup {b}]
       /\ conf' = conf \ {b}
       /\ dst' = IF conf' = {} THEN "editing" ELSE "conflict"
  /\ UNCHANGED <<vers, sent, typed, ever, agent>>

TakeTheirs ==
  /\ dst = "conflict"
  /\ \E b \in conf :
       \* theirs: the version the conflict was found against.
       /\ mem' = [mem EXCEPT !.c[b] = C(mem.base)[b]]
       /\ typed' = {e \in typed : e.b # b}
       /\ conf' = conf \ {b}
       /\ dst' = IF conf' = {} THEN "editing" ELSE "conflict"
  /\ UNCHANGED <<vers, sent, ever, agent>>

\* The agent publishes a version changing one block (edit_artifact).
Publish ==
  /\ agent < MaxAgent /\ Newest < VerCap
  /\ \E b \in Blk, v \in {Theirs(agent + 1), Del} :
       /\ C(Newest)[b] # v /\ (b = "b2" => v # Del)
       /\ v = Del => C(Newest)["b2"] = V1["b2"]
       /\ b = "b2" => C(Newest)["b1"] # Del
       /\ vers' = Append(vers, [c |-> [C(Newest) EXCEPT ![b] = v], src |-> "agent",
                                repl |-> FALSE, over |-> {}])
  /\ agent' = agent + 1
  /\ UNCHANGED <<mem, dst, conf, sent, typed, ever>>

Next == Type \/ Commit \/ KeepMine \/ TakeTheirs \/ Publish

Spec == Init /\ [][Next]_vars

\* ---- Rules ----

PersonVer == {i \in 2..Newest : vers[i].src = "person"}

\* The person's typing took block b from `on` to v (in one step, or two:
\* MaxTypes is 2).
TypedOver(b, on, v) ==
  \E e \in ever : /\ e.b = b /\ e.v = v
                 /\ \/ e.on = on
                    \/ \E f \in ever : f.b = b /\ f.on = on /\ f.v = e.on
PersonsText(b, v) == \E e \in ever : e.b = b /\ e.v = v

\* A version from the draft's base on holds the same text in the block (the
\* agent made the same change, or the person committed it).
InAVersion(e) == \E i \in e.at..Newest : vers[i].c[e.b] = e.v

\* Everything the person typed and did not drop by choice (typing over it,
\* "Take theirs") is in the draft, or in a version that made the same
\* change.
DraftNeverDroppedSilently ==
  \A e \in typed :
    \/ mem.base # 0 /\ mem.c[e.b] = e.v
    \/ InAVersion(e)

\* A version the person committed changes a block of the version before it
\* only where the person typed over exactly what that version held, or as
\* an audited replacement of that block. Deletions on either side count.
NoSilentRebase ==
  \A i \in PersonVer : \A b \in Blk :
    vers[i].c[b] # vers[i - 1].c[b] =>
      \/ vers[i].repl /\ b \in vers[i].over
      \/ TypedOver(b, vers[i - 1].c[b], vers[i].c[b])

\* A replacement lists only conflicting blocks: blocks that hold the
\* person's own text, typed over something other than what the version
\* before held (the agent changed it meanwhile).
KeepMineOnlyConflicts ==
  \A i \in PersonVer :
    /\ vers[i].repl = (vers[i].over # {})
    /\ \A b \in vers[i].over :
         /\ vers[i].c[b] # vers[i - 1].c[b]
         /\ PersonsText(b, vers[i].c[b])
         /\ ~TypedOver(b, vers[i - 1].c[b], vers[i].c[b])

\* The gateway's per-artifact version cap (version_limit_reached) holds.
VersionCapHolds == Newest <= VerCap

\* No commit makes a version with the same content as the one before it.
CommitsOnlyChanges == \A i \in PersonVer : vers[i].c # vers[i - 1].c
====
