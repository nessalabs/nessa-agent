---- MODULE IssueAgentWrites ----
\* One thread's tool call on an issue through the nessa-issues tools, as
\* the issues store decides it (crates/nessa-issues) and the tool answers
\* it (crates/nessa-server/src/composition/issue_tools.rs).
\*
\* The service reads the issue when the call arrives (`thread_issue`) and
\* refuses a thread it finds off the issue; that read is advice. The store
\* decides the write in the transaction that writes it: an open assignment
\* for a post or a question, the lead and the version read for a move. The
\* thread's conversation owns a question's Decision; the entry points at it.
\* No call is sent twice by the system: a model's new call is a new write.
EXTENDS Naturals, TLC
VARIABLES version, role, seenV, call, kind, posts, moved, asked, question,
          reported, offIssue, staleMove, misreport
vars == <<version, role, seenV, call, kind, posts, moved, asked, question,
          reported, offIssue, staleMove, misreport>>

MaxVersion == 3
Kinds == {"post", "move", "ask"}
\* The thread has not read the issue yet.
NotRead == 100

Init ==
    /\ version = 0 /\ role = "helper" /\ seenV = NotRead
    /\ call = "idle" /\ kind = "post"
    /\ posts = 0 /\ moved = FALSE /\ asked = FALSE /\ question = FALSE
    /\ reported = "none"
    /\ offIssue = FALSE /\ staleMove = FALSE /\ misreport = FALSE

Bump == version' = version + 1

\* The person changes who works the issue, or edits it: every such change
\* moves the version on.
Remove ==
    /\ role # "none" /\ version < MaxVersion
    /\ role' = "none" /\ Bump
    /\ UNCHANGED <<seenV, call, kind, posts, moved, asked, question, reported, offIssue, staleMove, misreport>>

HandLead ==
    /\ role # "lead" /\ version < MaxVersion
    /\ role' = "lead" /\ Bump
    /\ UNCHANGED <<seenV, call, kind, posts, moved, asked, question, reported, offIssue, staleMove, misreport>>

Edit ==
    /\ version < MaxVersion
    /\ Bump
    /\ UNCHANGED <<role, seenV, call, kind, posts, moved, asked, question, reported, offIssue, staleMove, misreport>>

\* The thread reads the issue (my_issues or read_issue).
Read ==
    /\ call = "idle"
    /\ seenV' = version
    /\ UNCHANGED <<version, role, call, kind, posts, moved, asked, question, reported, offIssue, staleMove, misreport>>

\* The thread calls a tool once. Admission against its live turn is the
\* agent-thread-tools owner's. The service's read finds the thread on the
\* issue, or answers `issue_not_found` before anything is written.
Send(k) ==
    /\ call = "idle" /\ seenV # NotRead
    /\ kind' = k
    /\ IF role # "none"
       THEN /\ call' = "sent" /\ UNCHANGED reported
       ELSE /\ call' = "answered" /\ reported' = "refused"
    /\ UNCHANGED <<version, role, seenV, posts, moved, asked, question, offIssue, staleMove, misreport>>

\* The store's transaction for a post: the thread still holds an open
\* assignment, read in that transaction.
CommitPost ==
    /\ call = "sent" /\ kind = "post"
    /\ IF role # "none"
       THEN posts' = posts + 1
       ELSE UNCHANGED posts
    /\ offIssue' = (offIssue \/ (posts' > posts /\ role = "none"))
    /\ call' = "decided"
    /\ UNCHANGED <<version, role, seenV, kind, moved, asked, question, reported, staleMove, misreport>>

\* The lead moves status only from the version it read.
CommitMove ==
    /\ call = "sent" /\ kind = "move"
    /\ IF role = "lead" /\ seenV = version /\ version < MaxVersion
       THEN /\ Bump /\ moved' = TRUE
       ELSE UNCHANGED <<version, moved>>
    /\ staleMove' = (staleMove \/ (moved' /\ ~moved /\ seenV # version))
    /\ call' = "decided"
    /\ UNCHANGED <<role, seenV, kind, posts, asked, question, reported, offIssue, misreport>>

\* A question: the conversation keeps the Decision first, then the store
\* appends the entry pointing at it while the thread holds an assignment.
\* A refused append leaves an ordinary chat Decision, and the answer says
\* so with the Decision's id.
KeepAsk ==
    /\ call = "sent" /\ kind = "ask" /\ ~asked
    /\ asked' = TRUE
    /\ UNCHANGED <<version, role, seenV, call, kind, posts, moved, question, reported, offIssue, staleMove, misreport>>

CommitQuestion ==
    /\ call = "sent" /\ kind = "ask" /\ asked
    /\ IF role # "none"
       THEN question' = TRUE
       ELSE UNCHANGED question
    /\ offIssue' = (offIssue \/ (question' /\ ~question /\ role = "none"))
    /\ call' = "decided"
    /\ UNCHANGED <<version, role, seenV, kind, posts, moved, asked, reported, staleMove, misreport>>

\* The gateway stops mid-call (after the Decision, before the entry, or
\* before the answer): the call is over and its answer lost.
Lose ==
    /\ call \in {"sent", "decided"}
    /\ call' = "answered" /\ reported' = "lost"
    /\ UNCHANGED <<version, role, seenV, kind, posts, moved, asked, question, offIssue, staleMove, misreport>>

\* What the store holds from this call.
Wrote ==
    CASE kind = "post" -> posts > 0
      [] kind = "ask" -> question
      [] OTHER -> moved

\* The tool answers with an acknowledgement built from fixed-size parts,
\* so it always fits; `fits` is whether the whole entry would.
Answer(fits) ==
    /\ call = "decided"
    /\ LET r == IF Wrote THEN "ok" ELSE "refused" IN
       /\ reported' = r
       /\ misreport' = (misreport \/ (Wrote /\ r # "ok"))
    /\ call' = "answered"
    /\ UNCHANGED <<version, role, seenV, kind, posts, moved, asked, question, offIssue, staleMove>>

Next ==
    \/ Remove \/ HandLead \/ Edit \/ Read
    \/ \E k \in Kinds : Send(k)
    \/ CommitPost \/ CommitMove \/ KeepAsk \/ CommitQuestion \/ Lose
    \/ \E fits \in BOOLEAN : Answer(fits)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ version \in 0..MaxVersion
    /\ role \in {"lead", "helper", "none"}
    /\ seenV \in (0..MaxVersion) \cup {NotRead}
    /\ call \in {"idle", "sent", "decided", "answered"}
    /\ kind \in Kinds
    /\ posts \in 0..1
    /\ moved \in BOOLEAN
    /\ reported \in {"none", "ok", "refused", "lost"}

\* No entry lands for a thread that is not on the issue when it lands.
NoWriteOffIssue == ~offIssue

\* No move lands from a version that is no longer current.
NoStaleMove == ~staleMove

\* A write the store took is never answered as failed.
CommittedIsReported == ~misreport

\* A question on the issue always points at a Decision that was kept.
QuestionPointsAtAsk == question => asked
====
