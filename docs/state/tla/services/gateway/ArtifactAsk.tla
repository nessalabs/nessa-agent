---- MODULE ArtifactAsk ----
\* Ask agent and the agent's artifact tools, for one artifact of one chat.
\* A person's send names the artifact (id, version, an optional quote or
\* comment). The ask is stored on the turn exactly as sent and is rendered
\* into the prompt each time the turn is given to the agent (its first
\* dispatch, and again after a restart), from what the chat lists at that
\* moment: the version asked, the newest version, or that it was removed.
\* The agent reads a version in pages: a read without a version answers
\* the newest and its number, and the agent names that number for the
\* next pages. It replies to a comment as the agent, for the person who
\* started its turn, only while its turn runs and the artifact is listed.
\*
\* Asking from a comment thread (plan item E, proposed): the ask may name a
\* thread, refused unless the comment store holds it. Each delivery of the
\* turn opens a lease (its delivery number) that a restart or the end
\* closes. Every write for the turn, a reply in the thread or an edit that
\* names the thread as its cause, carries the lease of the delivery that
\* made it, and lands under the session lock only while that lease is live
\* and the store holds the thread. The thread's own life (replies, resolve,
\* removal with its artifact or chat) is ArtifactComments.tla's; which
\* turn runs next is the chat's turn queue, not this model's.
EXTENDS Naturals

CONSTANTS MaxVer, MaxDeliveries

VARIABLES listed, newest, asked, turn, deliveries, shown, given, read, replies, bad,
          thread, lease, badWrite
vars == <<listed, newest, asked, turn, deliveries, shown, given, read, replies, bad,
          thread, lease, badWrite>>

\* listed, newest: what the chat's session lists for the artifact.
\* asked: the ask stored on the turn (0 = none sent yet), its version.
\* turn: "none", "queued", "running", "ended".
\* deliveries: how many times the turn was given to the agent.
\* shown: what the last delivery rendered: [asked, gone, newest].
\* given: what the chat listed when the turn was last given to the agent.
\* read: the agent's paged read: [st, ver] with st "none", "first", "more".
\* replies: replies the agent wrote, each [author, for, listed, running].
\* bad: a page of a read came from another version than its first page.
\* thread: the comment thread the ask names, "present" or "removed".
\* lease: the chat's live lease, the number of the delivery that opened
\*   it, or 0 when none is live.
\* badWrite: a write for the turn landed from a delivery that was not the
\*   turn's current running one, or into a thread the store no longer held.

None == [asked |-> 0, gone |-> FALSE, newest |-> 0]

Cardinality(s) == IF s = {} THEN 0 ELSE IF \E x, y \in s : x # y THEN 2 ELSE 1

Init ==
  /\ listed = TRUE /\ newest = 1
  /\ asked = 0 /\ turn = "none"
  /\ deliveries = 0 /\ shown = None
  /\ given = [listed |-> TRUE, newest |-> 0]
  /\ read = [st |-> "none", ver |-> 0]
  /\ replies = {} /\ bad = FALSE
  /\ thread = "present" /\ lease = 0 /\ badWrite = FALSE

Send ==
  /\ turn = "none" /\ listed /\ thread = "present"
  /\ \E v \in 1..newest : asked' = v
  /\ turn' = "queued"
  /\ UNCHANGED <<given, listed, newest, deliveries, shown, read, replies, bad, thread, lease, badWrite>>

Render == [asked |-> asked, gone |-> ~listed, newest |-> IF listed THEN newest ELSE 0]

Deliver ==
  /\ turn = "queued" /\ deliveries < MaxDeliveries
  /\ turn' = "running"
  /\ deliveries' = deliveries + 1
  /\ shown' = Render
  /\ given' = [listed |-> listed, newest |-> newest]
  /\ lease' = deliveries + 1
  /\ UNCHANGED <<listed, newest, asked, read, replies, bad, thread, badWrite>>

Restart ==
  /\ turn = "running"
  /\ turn' = "queued"
  /\ read' = [st |-> "none", ver |-> 0]
  /\ lease' = 0
  /\ UNCHANGED <<given, listed, newest, asked, deliveries, shown, replies, bad, thread, badWrite>>

End ==
  /\ turn = "running"
  /\ turn' = "ended"
  /\ lease' = 0
  /\ UNCHANGED <<given, listed, newest, asked, deliveries, shown, read, replies, bad, thread, badWrite>>

NewVersion ==
  /\ listed /\ newest < MaxVer
  /\ newest' = newest + 1
  /\ UNCHANGED <<given, listed, asked, turn, deliveries, shown, read, replies, bad, thread, lease, badWrite>>

\* The store removes the artifact's threads with it.
Unpublish ==
  /\ listed /\ listed' = FALSE
  /\ thread' = "removed"
  /\ UNCHANGED <<given, newest, asked, turn, deliveries, shown, read, replies, bad, lease, badWrite>>

\* The thread goes on its own, as when its chat is deleted.
ThreadGone ==
  /\ thread = "present" /\ thread' = "removed"
  /\ UNCHANGED <<given, listed, newest, asked, turn, deliveries, shown, read, replies, bad, lease, badWrite>>

\* The version a page is read at: the one named, else the newest.
PageOf(named) == IF named > 0 THEN named ELSE newest

ReadFirst ==
  /\ turn = "running" /\ listed /\ read.st = "none"
  /\ read' = [st |-> "first", ver |-> PageOf(0)]
  /\ UNCHANGED <<given, listed, newest, asked, turn, deliveries, shown, replies, bad, thread, lease, badWrite>>

ReadMore ==
  /\ turn = "running" /\ listed /\ read.st \in {"first", "more"}
  /\ LET v == PageOf(read.ver)
     IN /\ bad' = (bad \/ v # read.ver)
        /\ read' = [st |-> "more", ver |-> read.ver]
  /\ UNCHANGED <<given, listed, newest, asked, turn, deliveries, shown, replies, thread, lease, badWrite>>

\* Delivery d is current while it is the turn's newest and the turn runs;
\* a process left from an earlier delivery may still try to write.
Current(d) == turn = "running" /\ d = deliveries

\* Whether a write from delivery d lands, under the session lock.
Admit(d) == lease = d /\ thread = "present"

\* A reply in the thread from delivery d.
Reply(d) ==
  /\ d \in 1..deliveries /\ listed /\ Admit(d)
  /\ Cardinality(replies) < 2
  /\ replies' = replies \cup {[author |-> "agent", for |-> "person", listed |-> listed, running |-> turn = "running"]}
  /\ badWrite' = (badWrite \/ ~Current(d) \/ thread # "present")
  /\ UNCHANGED <<given, listed, newest, asked, turn, deliveries, shown, read, bad, thread, lease>>

\* An edit from delivery d that names the thread as its cause.
CausedEdit(d) ==
  /\ d \in 1..deliveries /\ listed /\ newest < MaxVer /\ Admit(d)
  /\ newest' = newest + 1
  /\ badWrite' = (badWrite \/ ~Current(d) \/ thread # "present")
  /\ UNCHANGED <<given, listed, asked, turn, deliveries, shown, read, replies, bad, thread, lease>>

Next == Send \/ Deliver \/ Restart \/ End \/ NewVersion \/ Unpublish \/ ThreadGone
        \/ ReadFirst \/ ReadMore
        \/ \E d \in 1..MaxDeliveries : Reply(d) \/ CausedEdit(d)

Spec == Init /\ [][Next]_vars

\* What the running turn was shown names the version that was asked.
AskedVersionShown == turn = "running" => shown.asked = asked

\* A delivery renders the chat as it is when the turn is given: a removed
\* artifact is said to be gone, a listed one names its newest version.
RenderedWhenGiven ==
  turn = "running" =>
    /\ shown.gone = ~given.listed
    /\ shown.newest = (IF given.listed THEN given.newest ELSE 0)

\* Every page of one read is of the version its first page answered.
PagesOneVersion == ~bad

\* The agent's replies are the agent's, for the person, on a listed artifact.
RepliesAreTheAgents ==
  \A r \in replies : r.author = "agent" /\ r.for = "person" /\ r.listed /\ r.running

\* A reply or caused edit lands only from the turn's current, running
\* delivery, into a thread the store still holds.
WritesFromLiveDelivery == ~badWrite

\* The live lease is always the current delivery of a running turn.
LeaseIsCurrent == lease # 0 => (turn = "running" /\ lease = deliveries)
====
