---- MODULE ArtifactVersions ----
\* Writing a new version of an artifact, for one name in one chat: ids,
\* version numbers, retries, delete and the record caps. What a version
\* holds (edits, patches, replacement, who wrote it) is ArtifactEdits.tla.
\* Two writes, each sent at most twice:
\*   - a1: the agent's publish_file, a whole replacement: its base must be
\*     the newest version, or none for a first publish of the name.
\*   - a2: the agent's edit_artifact, a patch: it names the artifact and no
\*     base (its edits are applied to the newest, ArtifactEdits.tla); its
\*     receipt key is (chat, lease, tool call id).
\* A person's artifact.revise is decided as a1 is (its base must be the
\* newest); who wrote a version changes nothing here, so a1 stands for both.
\* `replace` and what a version holds are ArtifactEdits.tla; the
\* per-artifact version cap is ArtifactDraft.tla.
\* Leases and the read order of one call are PublishFile.tla; what is kept is
\* PublishHold.tla; delete is OutputUnpublish.tla, abstracted here to "the
\* artifact is no longer listed and its id is retired".
\* The gateway decides under the session lock, in order: a receipt it
\* already has for the request id, not_found, stale, (the version cap and
\* edit_not_found, ArtifactEdits.tla), the chat's record cap (typed
\* outputs_full), then append or mint. The check, the record and the
\* receipt are one change. An answer can be lost and the same request sent
\* again.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS MaxIds, ChatCap, MaxRetries, MaxDeletes

Pub == {"a1"}
Ed == {"a2"}
Reqs == Pub \cup Ed

VARIABLES nextId, art, retired, log, others, req, receipt, answers, deletes
vars == <<nextId, art, retired, log, others, req, receipt, answers, deletes>>

\* art: the listed ArtifactId of the name, 0 when none. retired: deleted ids.
\* log: every record ever written, [id, ver, req], kept after delete so a
\*   second record of one request is seen across delete.
\* others: plain outputs already in the chat, counted by its record cap.
\* req[r]: st (idle, sent, done), base (the [id, ver] it names; ver 0 for a
\*   patch), tries.
\* receipt[r]: the saved answer of an accepted request (outlives delete).
\* answers: every answer the gateway gave from a request's first accepted
\*   one on, [req, try, out], delivered or lost (earlier refusals are left
\*   out: nothing is promised about them).

None == [id |-> 0, ver |-> 0]
NoOut == [kind |-> "none", id |-> 0, ver |-> 0]

Init ==
  /\ nextId = 2 /\ art = 1 /\ retired = {} /\ others \in 0..1
  /\ log = {[id |-> 1, ver |-> 1, req |-> "first"]}
  /\ req = [r \in Reqs |-> [st |-> "idle", base |-> None, tries |-> 0]]
  /\ receipt = [r \in Reqs |-> NoOut]
  /\ answers = {} /\ deletes = 0

Recs(id) == {x \in log : x.id = id}
Newest(id) == IF Recs(id) = {} THEN 0
              ELSE CHOOSE n \in {x.ver : x \in Recs(id)} :
                     \A y \in Recs(id) : y.ver <= n
Current == IF art = 0 THEN None ELSE [id |-> art, ver |-> Newest(art)]

\* The writer builds its request once; a retry sends the same request with
\* the same id. A patch names the listed artifact and no version.
Send(r) ==
  /\ req[r].st = "idle"
  /\ \/ /\ r \in Pub
        /\ req' = [req EXCEPT ![r].st = "sent", ![r].base = Current]
     \/ /\ r \in Ed /\ art # 0
        /\ req' = [req EXCEPT ![r].st = "sent", ![r].base = [id |-> art, ver |-> 0]]
  /\ UNCHANGED <<nextId, art, retired, log, others, receipt, answers, deletes>>

Out(k) == [kind |-> k, id |-> 0, ver |-> 0]

\* The chat's record cap (after the version cap, ArtifactEdits.tla).
Caps(ok) == IF Newest(art) + others >= ChatCap THEN Out("outputs_full") ELSE ok

Append == [kind |-> "append", id |-> art, ver |-> Newest(art) + 1]

\* The gateway's decision for a request it holds no receipt for. A base
\* that names an artifact no longer listed is not_found, never a new one.
Decide(r) ==
  LET b == req[r].base
  IN IF b.id # 0 /\ b.id # art THEN Out("artifact_not_found")
     ELSE IF art = 0
          THEN IF r \in Pub /\ nextId <= MaxIds
               THEN Caps([kind |-> "mint", id |-> nextId, ver |-> 1])
               ELSE Out("artifact_not_found")
     ELSE IF b.id = 0 THEN Out("stale_version")
     ELSE IF r \notin Ed /\ b.ver # Newest(art) THEN Out("stale_version")
     ELSE Caps(Append)

Accepted(o) == o.kind \in {"mint", "append"}

\* Under the session lock: a known request id answers its first receipt;
\* otherwise decide, record, and save the receipt in the same change.
Apply(r) ==
  /\ req[r].st = "sent"
  /\ LET known == receipt[r].kind # "none"
         o == IF known THEN receipt[r] ELSE Decide(r)
         adds == Accepted(o) /\ ~known
     IN /\ log' = IF adds THEN log \cup {[id |-> o.id, ver |-> o.ver, req |-> r]} ELSE log
        /\ art' = IF adds /\ o.kind = "mint" THEN o.id ELSE art
        /\ nextId' = IF adds /\ o.kind = "mint" THEN nextId + 1 ELSE nextId
        /\ receipt' = IF adds THEN [receipt EXCEPT ![r] = o] ELSE receipt
        /\ answers' = IF Accepted(o) \/ \E a \in answers : a.req = r
                      THEN answers \cup {[req |-> r, try |-> req[r].tries, out |-> o]}
                      ELSE answers
        \* The answer reaches the caller, or is lost and the request is
        \* sent again.
        /\ \/ req' = [req EXCEPT ![r].st = "done"]
           \/ /\ req[r].tries < MaxRetries
              /\ req' = [req EXCEPT ![r].tries = @ + 1]
  /\ UNCHANGED <<retired, others, deletes>>

\* artifact.unpublish of this artifact (OutputUnpublish.tla).
Unpublish ==
  /\ art # 0 /\ deletes < MaxDeletes
  /\ retired' = retired \cup {art}
  /\ art' = 0 /\ deletes' = deletes + 1
  /\ UNCHANGED <<nextId, log, others, req, receipt, answers>>

Next ==
  \/ Unpublish
  \/ \E r \in Reqs : Send(r) \/ Apply(r)

Spec == Init /\ [][Next]_vars

\* Versions of the listed artifact are 1..n, one record each.
VersionsDense ==
  /\ \A x, y \in log : x.id = y.id /\ x.ver = y.ver => x = y
  /\ art # 0 => {x.ver : x \in Recs(art)} = 1..Newest(art)

\* A request id adds at most one record, ever (across delete too).
RetryNoDuplicate == \A x, y \in log : x.req = y.req => x = y

\* Once a request was answered accepted, every later answer to it is that
\* same answer.
RetryAnswersFirst ==
  \A x, y \in answers :
    (x.req = y.req /\ Accepted(x.out) /\ x.try < y.try) => y.out = x.out

\* Ids are never reused after delete.
IdNeverReused == art \notin retired /\ art < nextId

\* The chat's records (this artifact's versions and other outputs) stay
\* within the chat's cap.
ChatCapHolds == Newest(art) + others <= ChatCap
====
