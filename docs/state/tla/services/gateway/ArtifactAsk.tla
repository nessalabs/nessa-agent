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
EXTENDS Naturals

CONSTANTS MaxVer, MaxDeliveries

VARIABLES listed, newest, asked, turn, deliveries, shown, given, read, replies, bad
vars == <<listed, newest, asked, turn, deliveries, shown, given, read, replies, bad>>

\* listed, newest: what the chat's session lists for the artifact.
\* asked: the ask stored on the turn (0 = none sent yet), its version.
\* turn: "none", "queued", "running", "ended".
\* deliveries: how many times the turn was given to the agent.
\* shown: what the last delivery rendered: [asked, gone, newest].
\* given: what the chat listed when the turn was last given to the agent.
\* read: the agent's paged read: [st, ver] with st "none", "first", "more".
\* replies: replies the agent wrote, each [author, for, listed, running].
\* bad: a page of a read came from another version than its first page.

None == [asked |-> 0, gone |-> FALSE, newest |-> 0]

Cardinality(s) == IF s = {} THEN 0 ELSE IF \E x, y \in s : x # y THEN 2 ELSE 1

Init ==
  /\ listed = TRUE /\ newest = 1
  /\ asked = 0 /\ turn = "none"
  /\ deliveries = 0 /\ shown = None
  /\ given = [listed |-> TRUE, newest |-> 0]
  /\ read = [st |-> "none", ver |-> 0]
  /\ replies = {} /\ bad = FALSE

Send ==
  /\ turn = "none" /\ listed
  /\ \E v \in 1..newest : asked' = v
  /\ turn' = "queued"
  /\ UNCHANGED <<given, listed, newest, deliveries, shown, read, replies, bad>>

Render == [asked |-> asked, gone |-> ~listed, newest |-> IF listed THEN newest ELSE 0]

Deliver ==
  /\ turn = "queued" /\ deliveries < MaxDeliveries
  /\ turn' = "running"
  /\ deliveries' = deliveries + 1
  /\ shown' = Render
  /\ given' = [listed |-> listed, newest |-> newest]
  /\ UNCHANGED <<listed, newest, asked, read, replies, bad>>

Restart ==
  /\ turn = "running"
  /\ turn' = "queued"
  /\ read' = [st |-> "none", ver |-> 0]
  /\ UNCHANGED <<given, listed, newest, asked, deliveries, shown, replies, bad>>

End ==
  /\ turn = "running"
  /\ turn' = "ended"
  /\ UNCHANGED <<given, listed, newest, asked, deliveries, shown, read, replies, bad>>

NewVersion ==
  /\ listed /\ newest < MaxVer
  /\ newest' = newest + 1
  /\ UNCHANGED <<given, listed, asked, turn, deliveries, shown, read, replies, bad>>

Unpublish ==
  /\ listed /\ listed' = FALSE
  /\ UNCHANGED <<given, newest, asked, turn, deliveries, shown, read, replies, bad>>

\* The version a page is read at: the one named, else the newest.
PageOf(named) == IF named > 0 THEN named ELSE newest

ReadFirst ==
  /\ turn = "running" /\ listed /\ read.st = "none"
  /\ read' = [st |-> "first", ver |-> PageOf(0)]
  /\ UNCHANGED <<given, listed, newest, asked, turn, deliveries, shown, replies, bad>>

ReadMore ==
  /\ turn = "running" /\ listed /\ read.st \in {"first", "more"}
  /\ LET v == PageOf(read.ver)
     IN /\ bad' = (bad \/ v # read.ver)
        /\ read' = [st |-> "more", ver |-> read.ver]
  /\ UNCHANGED <<given, listed, newest, asked, turn, deliveries, shown, replies>>

Reply ==
  /\ turn = "running" /\ listed
  /\ Cardinality(replies) < 2
  /\ replies' = replies \cup {[author |-> "agent", for |-> "person", listed |-> listed, running |-> turn = "running"]}
  /\ UNCHANGED <<given, listed, newest, asked, turn, deliveries, shown, read, bad>>

Next == Send \/ Deliver \/ Restart \/ End \/ NewVersion \/ Unpublish
        \/ ReadFirst \/ ReadMore \/ Reply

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
====
