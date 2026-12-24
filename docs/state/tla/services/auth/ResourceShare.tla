---------------- MODULE ResourceShare ----------------
EXTENDS Naturals
\* Finite safety abstraction: B, who is not in the team that owns a channel,
\* reaching it through a share. A share names a subject (B, or a team G that
\* B may be in), a role (read, or drive: read, comment and use) and whether
\* it has an end time. Two share rows are followed: one naming B and one
\* naming G. A is in the owning team until A leaves it.
\*
\* Authorities, each read where it is used and never copied:
\* - the auth registry: whether A is in the owner, whether B is in G, whether
\*   G is live;
\* - the grant store: the share rows, written under the store's write guard;
\* - the one clock: `Expire` is the clock passing a share's end time;
\*
\* Use (drive) also needs the chat's agent to run on an API key. That fact
\* and its launch record are modelled on their own in
\* SharedUseCredential.tla; here the agent is taken to run on one, so each
\* model stays inside the checker's bound.
\*
\* A tool call is two steps, as the code does it: `Check` takes the grant
\* store's read guard and asks Cedar; `Start` begins the call and lets the
\* guard go. A share write waits for the guard, so it lands before the
\* decision or after the call has started, never in between. A call already
\* running when a share ends finishes; the end stops the turn and settles
\* its open question, so no later call is asked.

Roles == {"read", "drive"}
NoShare == [on |-> FALSE, role |-> "read", ends |-> FALSE, past |-> FALSE]
Made == [on : {TRUE}, role : Roles, ends : BOOLEAN, past : {FALSE}]
\* A team's share is followed without an end time; B's row carries it.
MadeG == [on : {TRUE}, role : Roles, ends : {FALSE}, past : {FALSE}]
Shares == {NoShare} \cup Made \cup [on : {TRUE}, role : Roles, ends : {TRUE}, past : {TRUE}]

VARIABLES aIn, bInG, gLive, shareB, shareG, gHold,
          turn, initiator, guard, asked, noting,
          accessBad, roleBad, shareBad, askBad, holdBad

vars == <<aIn, bInG, gLive, shareB, shareG, gHold, turn, initiator, guard, asked, noting,
          accessBad, roleBad, shareBad, askBad, holdBad>>

Covers(have, want) == have = "drive" \/ want = "read"

\* The rule: B may do `want` only while some share naming B, or a team B is
\* in, is not past its end and covers it.
Live(s, holds, want) == s.on /\ holds /\ Covers(s.role, want) /\ ~s.past
Truth(want) == Live(shareB, TRUE, want) \/ Live(shareG, bInG /\ gLive, want)

\* What the code asks Cedar, once per share row, with the person's closure
\* and the clock read at that moment: `principal in share.subject`, the
\* role and `now < share.endsAtMs`.
Asks(s, holds, want) ==
  /\ s.on
  /\ holds
  /\ Covers(s.role, want)
  /\ ~s.past

Decide(want) == Asks(shareB, TRUE, want) \/ Asks(shareG, bInG /\ gLive, want)

\* Cedar's `resource.share` permit, `principal in resource.owner` read now,
\* and the fact it must match.
MayShare(x) == x = "a" /\ aIn
InOwner(x) == x = "a" /\ aIn

Init ==
  /\ aIn = TRUE /\ bInG = FALSE /\ gLive = TRUE
  /\ shareB = NoShare /\ shareG = NoShare /\ gHold = NoShare
  /\ turn = "off" /\ initiator = "b" /\ guard = FALSE /\ asked = "none"
  /\ noting = FALSE
  /\ accessBad = FALSE /\ roleBad = FALSE /\ shareBad = FALSE
  /\ askBad = FALSE /\ holdBad = FALSE

Rows == <<shareB, shareG, gHold>>
Work == <<turn, initiator, guard, asked, noting>>
Flags == <<accessBad, roleBad, shareBad, askBad, holdBad>>

\* A share write stops, in the same write and under the conversation's
\* submission lock, a turn B started that nothing lets B use any more, and
\* settles its open question.
Cut ==
  /\ turn' = IF turn # "off" /\ initiator = "b" /\ ~(Decide("drive")') THEN "off" ELSE turn
  /\ asked' = IF asked = "b" /\ ~(Decide("drive")') THEN "none" ELSE asked

\* Registry changes wait for every admission hold, as in phase 4. A call's
\* check holds the registry's admission read side with the grant store's
\* guard, so no member change lands between the check and the call.
Registry == gHold = NoShare /\ ~guard

LeaveOwner ==
  /\ Registry /\ aIn /\ aIn' = FALSE
  /\ UNCHANGED <<bInG, gLive, Rows, Work, Flags>>

SetBG(b) ==
  /\ Registry /\ gLive /\ bInG # b /\ bInG' = b
  /\ UNCHANGED <<aIn, gLive, Rows, Work, Flags>>

\* groups.delete is refused (`group_has_shares`) while the grant store names
\* G, asked under the registry's admission like `group_owns_resources`.
DeleteG ==
  /\ Registry /\ gLive /\ ~shareG.on
  /\ gLive' = FALSE /\ bInG' = FALSE
  /\ UNCHANGED <<aIn, Rows, Work, Flags>>

\* resource.share naming B: Cedar admits it for someone in the owner, and
\* the write waits for the grant store's guard.
ShareB(x, s) ==
  /\ ~guard /\ MayShare(x)
  /\ shareB' = s
  /\ shareBad' = (shareBad \/ ~InOwner(x))
  /\ UNCHANGED <<aIn, bInG, gLive, shareG, gHold, initiator, guard, noting,
                 accessBad, roleBad, askBad, holdBad>>
  /\ Cut

\* resource.share naming G, first step: the registry's admission hold sees
\* G live and the actor in the owner.
HoldG(x, s) ==
  /\ gHold = NoShare /\ MayShare(x) /\ gLive
  /\ gHold' = s
  /\ shareBad' = (shareBad \/ ~InOwner(x))
  /\ UNCHANGED <<aIn, bInG, gLive, shareB, shareG, Work, accessBad, roleBad, askBad, holdBad>>

\* Second step: the grant store writes the row the hold admitted, then the
\* hold ends.
WriteG ==
  /\ gHold # NoShare /\ ~guard
  /\ shareG' = gHold /\ gHold' = NoShare
  /\ holdBad' = (holdBad \/ ~gLive)
  /\ UNCHANGED <<aIn, bInG, gLive, shareB, initiator, guard, noting, accessBad, roleBad, shareBad, askBad>>
  /\ Cut

RevokeB(x) ==
  /\ ~guard /\ MayShare(x) /\ shareB.on /\ shareB' = NoShare
  /\ shareBad' = (shareBad \/ ~InOwner(x))
  /\ UNCHANGED <<aIn, bInG, gLive, shareG, gHold, initiator, guard, noting,
                 accessBad, roleBad, askBad, holdBad>>
  /\ Cut

RevokeG(x) ==
  /\ ~guard /\ MayShare(x) /\ shareG.on /\ shareG' = NoShare
  /\ shareBad' = (shareBad \/ ~InOwner(x))
  /\ UNCHANGED <<aIn, bInG, gLive, shareB, gHold, initiator, guard, noting,
                 accessBad, roleBad, askBad, holdBad>>
  /\ Cut

\* The clock passes B's share's end time. Nothing is written: the next check
\* refuses, and the turn wakes at the end time to settle (`Settle`).
ExpireB ==
  /\ ~guard /\ shareB.on /\ shareB.ends /\ ~shareB.past
  /\ shareB' = [shareB EXCEPT !.past = TRUE]
  /\ UNCHANGED <<aIn, bInG, gLive, shareG, gHold, Work, Flags>>

\* B starts a turn. Starting one is using the channel: a use share.
StartTurnB ==
  /\ turn = "off" /\ Decide("drive")
  /\ turn' = "on" /\ initiator' = "b"
  /\ roleBad' = (roleBad \/ ~Truth("drive"))
  /\ UNCHANGED <<aIn, bInG, gLive, shareB, shareG, gHold, guard, asked, noting,
                 accessBad, shareBad, askBad, holdBad>>

\* A call of B's turn takes the read guard and asks Cedar again. A refused
\* call stops the turn.
Check ==
  /\ turn = "on" /\ initiator = "b" /\ ~guard
  /\ IF Decide("drive")
       THEN guard' = TRUE /\ turn' = turn
       ELSE turn' = "off" /\ guard' = guard
  /\ UNCHANGED <<aIn, bInG, gLive, Rows, initiator, asked, noting, Flags>>

\* The call starts under the guard, then lets it go.
Start ==
  /\ guard /\ ~noting
  /\ accessBad' = (accessBad \/ ~Truth("drive"))
  /\ guard' = FALSE
  /\ UNCHANGED <<aIn, bInG, gLive, Rows, turn, initiator, asked, noting,
                 roleBad, shareBad, askBad, holdBad>>

\* The turn asks a question. It goes to the person who started the turn,
\* and stays open after the turn ends, until it is answered or withdrawn.
AskTarget == initiator

Ask ==
  /\ turn = "on" /\ ~guard /\ asked = "none"
  /\ asked' = AskTarget
  /\ askBad' = (askBad \/ AskTarget # initiator)
  /\ UNCHANGED <<aIn, bInG, gLive, Rows, turn, initiator, guard, noting,
                 accessBad, roleBad, shareBad, holdBad>>

\* B answers. Answering uses the channel, so Cedar is asked again.
Answer ==
  /\ asked = "b"
  /\ Decide("drive")
  /\ asked' = "none"
  /\ accessBad' = (accessBad \/ ~Truth("drive"))
  /\ UNCHANGED <<aIn, bInG, gLive, Rows, turn, initiator, guard, noting,
                 roleBad, shareBad, askBad, holdBad>>

\* What nothing lets B use any more is settled in one pass, woken by the end
\* time or by the registry's change notice, so it does not wait on B: B's
\* turn stops, and B's open question is withdrawn whether or not the turn
\* that asked it still runs.
Settle ==
  /\ ~guard /\ ~Decide("drive")
  /\ \/ turn # "off" /\ initiator = "b"
     \/ asked = "b"
  /\ turn' = IF initiator = "b" THEN "off" ELSE turn
  /\ asked' = IF asked = "b" THEN "none" ELSE asked
  /\ UNCHANGED <<aIn, bInG, gLive, Rows, initiator, guard, noting, Flags>>

\* A turn ends. Its open question does not end with it.
EndTurn ==
  /\ turn # "off" /\ ~guard /\ turn' = "off"
  /\ UNCHANGED <<aIn, bInG, gLive, Rows, initiator, guard, asked, noting, Flags>>

\* B leaves a note, in two steps as the code does it: `NoteCheck` takes the
\* grant store's read guard and asks Cedar; `NoteWrite` writes the note and
\* lets the guard go. A revoke waits for the guard, so it lands before the
\* check or after the note, never between them.
NoteCheck ==
  /\ ~guard /\ Decide("comment")
  /\ guard' = TRUE /\ noting' = TRUE
  /\ UNCHANGED <<aIn, bInG, gLive, Rows, turn, initiator, asked, Flags>>

NoteWrite ==
  /\ noting
  /\ accessBad' = (accessBad \/ ~Truth("comment"))
  /\ guard' = FALSE /\ noting' = FALSE
  /\ UNCHANGED <<aIn, bInG, gLive, Rows, turn, initiator, asked,
                 roleBad, shareBad, askBad, holdBad>>

\* B reads: a read, a list row or a stream page. Each asks Cedar again before
\* it is sent; a stream whose next page would be refused ends (the route
\* wakes at the earliest end time it rests on).
Read ==
  /\ Decide("read")
  /\ accessBad' = (accessBad \/ ~Truth("read"))
  /\ UNCHANGED <<aIn, bInG, gLive, Rows, Work, roleBad, shareBad, askBad, holdBad>>

\* A run stops at its first broken rule, so a negative control checks the
\* remaining rules on the healthy states only.
Healthy == ~accessBad /\ ~roleBad /\ ~shareBad /\ ~askBad /\ ~holdBad

Next ==
  /\ Healthy
  /\ \/ LeaveOwner \/ DeleteG \/ WriteG \/ ExpireB
     \/ \E b \in BOOLEAN : SetBG(b)
     \/ \E x \in {"a", "b"} :
          \/ RevokeB(x) \/ RevokeG(x)
          \/ \E s \in Made : ShareB(x, s)
          \/ \E s \in MadeG : HoldG(x, s)
     \/ StartTurnB \/ Check \/ Start \/ Ask \/ Answer \/ Settle \/ EndTurn
     \/ NoteCheck \/ NoteWrite \/ Read

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ aIn \in BOOLEAN /\ bInG \in BOOLEAN /\ gLive \in BOOLEAN
  /\ shareB \in Shares /\ shareG \in Shares /\ gHold \in {NoShare} \cup Made
  /\ turn \in {"off", "on"} /\ initiator \in {"a", "b"} /\ asked \in {"none", "a", "b"}
  /\ guard \in BOOLEAN /\ noting \in BOOLEAN
  /\ accessBad \in BOOLEAN /\ roleBad \in BOOLEAN /\ shareBad \in BOOLEAN
  /\ askBad \in BOOLEAN /\ holdBad \in BOOLEAN

NoAccessAfterShareEnds == ~accessBad

RoleRespected == ~roleBad

SharedByOwner == ~shareBad

NoShareToDeletedTeam == (shareG.on => gLive) /\ ~holdBad

AskToInitiator == ~askBad

=============================================================================
