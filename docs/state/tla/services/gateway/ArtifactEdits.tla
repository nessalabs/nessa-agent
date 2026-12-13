---- MODULE ArtifactEdits ----
\* What the versions of one artifact hold, and how the gateway decides a
\* write to it. The gateway decides only from facts it owns: the newest
\* version (its content and media type) and the request's own fields (its
\* base, `replace`, its edits); for a retry, its receipt (ArtifactVersions.tla).
\* It never asks which version the caller's bytes came from.
\*
\* Content is per block: two blocks, b1 and b2, each holding a value; a
\* deleted block holds the value "del" (a deletion is a value, so it can be
\* overwritten and lost like any other change). Version 1 is markdown
\* [b1: "x", b2: "y"]. Writers:
\*   - the person, once: artifact.revise at the newest (its draft was merged
\*     onto the newest on the desktop, ArtifactDraft.tla), writing "p" into a
\*     block or deleting one.
\*   - a1, the agent's publish_file: its folder copy (the content of the
\*     version it last read, with "a" in b1) or a png under the same name
\*     (a media-type change). Its base is any version label the agent knows
\*     (from an answer or an event, read or not) and it may set `replace`.
\*     Over a name whose newest is markdown or HTML it is a whole
\*     replacement: base must be the newest and `replace` set, and it is
\*     always recorded as an audited replacement listing the blocks it
\*     overrode, whatever type its extension gives. Over a plain output it is
\*     the plain republish (PUBLISH-001).
\*   - a2, the agent's edit_artifact: a list of {old, new} edits, applied in
\*     order to the newest; each old must occur exactly once in the text as
\*     it stands after the edits before it (edit_not_found, edit_ambiguous).
\*     It carries no base.
\* Retries and receipts (key chat, lease, tool call id, looked up first),
\* ids, delete and the chat cap are ArtifactVersions.tla; the version cap and
\* the person's draft are ArtifactDraft.tla. Each write is decided and
\* recorded in one change under the session lock.
EXTENDS Naturals, Sequences, FiniteSets, TLC

Blk == {"b1", "b2"}
Del == "del"
V1 == [b \in Blk |-> IF b = "b1" THEN "x" ELSE "y"]
Img == [b \in Blk |-> "img"]
DocTypes == {"md", "html"}

\* The patches the agent may send (built from whatever it read): one edit,
\* a deletion, and two edits whose second old is unique in the newest but
\* not in the text as it stands after the first.
Patches == { <<[old |-> "x", new |-> "a"]>>,
             <<[old |-> "y", new |-> Del]>>,
             <<[old |-> "x", new |-> "y"], [old |-> "y", new |-> "a"]>> }

VARIABLES log, rd, req, person
vars == <<log, rd, req, person>>

\* log: the versions, [ver, c, type, kind (first, person, publish, patch),
\*   edits (a patch's), repl (recorded as an audited replacement), over
\*   (the blocks its audit lists as overridden)].
\* rd: the version the agent last read (its folder copy).
\* req[r]: idle or done: each write is accepted at most once (a refusal
\*   changes nothing and the agent may send again; retries of an accepted
\*   one answer its receipt, ArtifactVersions.tla).
\* person: the person wrote their version.

Init ==
  /\ log = {[ver |-> 1, c |-> V1, type |-> "md", kind |-> "first",
             edits |-> <<>>, repl |-> FALSE, over |-> {}]}
  /\ rd = 1 /\ person = FALSE
  /\ req = [r \in {"a1", "a2"} |-> "idle"]

Newest == CHOOSE n \in {x.ver : x \in log} : \A y \in log : y.ver <= n
Rec(v) == CHOOSE x \in log : x.ver = v
C(v) == Rec(v).c
Doc(v) == Rec(v).type \in DocTypes
Diff(s, t) == {b \in Blk : s[b] # t[b]}

Record(v, c, type, kind, edits, repl, over) ==
  [ver |-> v, c |-> c, type |-> type, kind |-> kind, edits |-> edits,
   repl |-> repl, over |-> over]

\* The person's revise, built on the newest.
Person ==
  /\ ~person /\ Doc(Newest) /\ person' = TRUE
  /\ \E b \in Blk, v \in {"p", Del} :
       /\ C(Newest)[b] # v
       /\ log' = log \cup {Record(Newest + 1, [C(Newest) EXCEPT ![b] = v], "md",
                                  "person", <<>>, FALSE, {})}
  /\ UNCHANGED <<rd, req>>

\* read_artifact: the agent's folder copy becomes the newest version.
Read ==
  /\ rd # Newest /\ rd' = Newest
  /\ UNCHANGED <<log, req, person>>

\* publish_file. The rules for a Document or Page apply when the name's
\* newest is markdown or HTML, whatever type the new record declares.
Guarded(q) == Doc(Newest)

PublishRefusal(q) ==
  IF Guarded(q)
  THEN IF q.base # Newest THEN "stale_version"
       ELSE IF ~q.replace THEN "replace_required"
       ELSE "none"
  ELSE "none"

Overridden(q) == IF Guarded(q) THEN Diff(C(Newest), q.c) ELSE {}

ApplyPublish(q) ==
  /\ IF PublishRefusal(q) = "none"
     THEN /\ log' = log \cup {Record(Newest + 1, q.c, q.type, "publish",
                                     <<>>, Guarded(q), Overridden(q))}
          /\ req' = [req EXCEPT !.a1 = "done"]
     \* A refusal changes nothing; the agent may send again.
     ELSE FALSE

\* Sending and deciding are one step: the request's fields are chosen from
\* what the agent holds at that moment (its folder copy, any label it
\* knows), so a label that went stale on the way is the same as an older one.
Publish ==
  /\ req.a1 = "idle"
  /\ \E base \in 1..Newest, replace \in BOOLEAN, type \in {"md", "png"} :
       LET c == IF type = "png" THEN Img ELSE [C(rd) EXCEPT !.b1 = "a"]
       IN ApplyPublish([base |-> base, replace |-> replace, type |-> type, c |-> c])
  /\ UNCHANGED <<rd, person>>

\* edit_artifact, as the gateway runs it: each edit in order on the text as
\* it stands. Answer [ok, t] (t the text after all edits when ok).
Found(t, old) == {b \in Blk : t[b] = old}
Step(s, e) ==
  IF ~s.ok THEN s
  ELSE LET m == Found(s.t, e.old)
       IN IF Cardinality(m) # 1 THEN [ok |-> FALSE, t |-> s.t]
          ELSE [ok |-> TRUE, t |-> [s.t EXCEPT ![CHOOSE b \in m : TRUE] = e.new]]
RECURSIVE Run(_, _)
Run(s, es) == IF es = <<>> THEN s ELSE Run(Step(s, Head(es)), Tail(es))
Patched(p) == Run([ok |-> TRUE, t |-> C(Newest)], p)

\* A patch to a name whose newest is not a Document or Page is refused (the
\* plan names no refusal for it).
Patch ==
  /\ req.a2 = "idle"
  /\ \E p \in Patches :
       IF Doc(Newest) /\ Patched(p).ok
       THEN /\ log' = log \cup {Record(Newest + 1, Patched(p).t, Rec(Newest).type, "patch",
                                       p, FALSE, {})}
            /\ req' = [req EXCEPT !.a2 = "done"]
       ELSE FALSE
  /\ UNCHANGED <<rd, person>>

Next == Person \/ Read \/ Publish \/ Patch

Spec == Init /\ [][Next]_vars

\* ---- Rules ----

\* A later version y took over block b knowingly: a person's revise (built on
\* the newest), a patch one of whose edits named the text b held, or an
\* audited replacement that lists b.
Explained(y, b) ==
  \/ y.kind = "person"
  \/ y.kind = "patch" /\ \E i \in 1..Len(y.edits) : y.edits[i].old = C(y.ver - 1)[b]
  \/ y.repl /\ b \in y.over

\* Every change accepted into a Document version (deletions included) is in
\* the newest, or the first later write that changed that block did so
\* knowingly: content is lost only through an audited replacement.
NewestKeepsAcceptedEdits ==
  \A x \in log : (x.ver > 1 /\ Doc(x.ver)) =>
    \A b \in Diff(C(x.ver - 1), x.c) :
      \/ C(Newest)[b] = x.c[b]
      \/ \E y \in log : /\ y.ver > x.ver
                        /\ C(y.ver - 1)[b] = x.c[b] /\ y.c[b] # x.c[b]
                        /\ Explained(y, b)

\* The rule for edits, stated on its own: applied in order, each old found
\* exactly once in the text as it stands, and the version is the result.
Once(s, e) ==
  IF ~s.ok THEN s
  ELSE LET m == {b \in Blk : s.t[b] = e.old}
       IN IF Cardinality(m) = 1
          THEN [ok |-> TRUE, t |-> [b \in Blk |-> IF b \in m THEN e.new ELSE s.t[b]]]
          ELSE [ok |-> FALSE, t |-> s.t]
RECURSIVE InOrder(_, _)
InOrder(s, es) == IF es = <<>> THEN s ELSE InOrder(Once(s, Head(es)), Tail(es))

PatchFindsItsText ==
  \A x \in log : x.kind = "patch" =>
    LET r == InOrder([ok |-> TRUE, t |-> C(x.ver - 1)], x.edits)
    IN r.ok /\ r.t = x.c

\* Every publish_file over a Document or Page is recorded as an audited
\* replacement whose audit lists exactly the blocks it overrode.
ReplacementAudited ==
  \A y \in log : (y.kind = "publish" /\ Doc(y.ver - 1)) =>
    y.repl /\ y.over = Diff(C(y.ver - 1), y.c)
====
