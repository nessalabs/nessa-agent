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
\* - the gateway's agent credentials: whether the credential stored for the
\*   chat's agent is an API key (`stored`) or its owner's personal
\*   subscription;
\* - the launch record: whether the chat's agent process is running (`proc`)
\*   and what it started with (`running`), written by each start and never
\*   by a change of the stored credential.
\*
\* Use (drive) needs the agent to run on an API key as well as a use share,
\* so a teammate never prompts on someone else's subscription. Read and
\* comment do not. What it runs on is what the running process started
\* with; with none running, what its next start would read.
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

VARIABLES aIn, bInG, gLive, stored, proc, running, shareB, shareG, gHold,
          turn, initiator, guard,
          accessBad, roleBad, shareBad, askBad, holdBad

vars == <<aIn, bInG, gLive, stored, proc, running, shareB, shareG, gHold, turn, initiator, guard,
          accessBad, roleBad, shareBad, askBad, holdBad>>

Covers(have, want) == have = "drive" \/ want = "read"

\* What the chat's agent runs on: the running process's start, else the
\* next start's read.
KeyNow == IF proc THEN running ELSE stored

\* Driving also needs the chat's agent to run on an API key.
Billed(want) == want = "read" \/ KeyNow

\* The rule: B may do `want` only while some share naming B, or a team B is
\* in, is not past its end and covers it.
Live(s, holds, want) == s.on /\ holds /\ Covers(s.role, want) /\ ~s.past
Truth(want) == Billed(want) /\ (Live(shareB, TRUE, want) \/ Live(shareG, bInG /\ gLive, want))

\* What the code asks Cedar, once per share row, with the person's closure
\* and the clock read at that moment: `principal in share.subject`, the
\* role, `now < share.endsAtMs`, and for drive `agentCredential == "api_key"`.
Asks(s, holds, want) ==
  /\ s.on
  /\ holds
  /\ Covers(s.role, want)
  /\ ~s.past
  /\ (want = "read" \/ KeyNow)

Decide(want) == Asks(shareB, TRUE, want) \/ Asks(shareG, bInG /\ gLive, want)

\* Cedar's `resource.share` permit, `principal in resource.owner` read now,
\* and the fact it must match.
MayShare(x) == x = "a" /\ aIn
InOwner(x) == x = "a" /\ aIn

Init ==
  /\ aIn = TRUE /\ bInG = FALSE /\ gLive = TRUE /\ stored \in BOOLEAN
  /\ proc = FALSE /\ running = FALSE
  /\ shareB = NoShare /\ shareG = NoShare /\ gHold = NoShare
  /\ turn = "off" /\ initiator = "b" /\ guard = FALSE
  /\ accessBad = FALSE /\ roleBad = FALSE /\ shareBad = FALSE
  /\ askBad = FALSE /\ holdBad = FALSE

Rows == <<stored, proc, running, shareB, shareG, gHold>>
Work == <<turn, initiator, guard>>
Flags == <<accessBad, roleBad, shareBad, askBad, holdBad>>

\* A share write stops, in the same write and under the conversation's
\* submission lock, a turn B started that nothing lets B use any more, and
\* settles its open question.
Cut ==
  /\ turn' = IF turn # "off" /\ initiator = "b" /\ ~(Decide("drive")') THEN "off" ELSE turn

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

\* group.delete is refused (`group_has_shares`) while the grant store names
\* G, asked under the registry's admission like `group_owns_resources`.
DeleteG ==
  /\ Registry /\ gLive /\ ~shareG.on
  /\ gLive' = FALSE /\ bInG' = FALSE
  /\ UNCHANGED <<aIn, Rows, Work, Flags>>

\* The owner stores an API key for the agent, or signs it in with their own
\* subscription. A running process keeps what it started with; the next
\* start reads this.
SetKey(k) ==
  /\ stored # k /\ stored' = k
  /\ UNCHANGED <<aIn, bInG, gLive, proc, running, shareB, shareG, gHold, Work, Flags>>

\* The owner's own work starts the chat's agent: the start records what it
\* read.
Launch ==
  /\ ~proc /\ proc' = TRUE /\ running' = stored
  /\ UNCHANGED <<aIn, bInG, gLive, stored, shareB, shareG, gHold, Work, Flags>>

\* An idle agent is parked; its process ends.
Park ==
  /\ proc /\ turn = "off" /\ ~guard /\ proc' = FALSE /\ running' = FALSE
  /\ UNCHANGED <<aIn, bInG, gLive, stored, shareB, shareG, gHold, Work, Flags>>

\* resource.share naming B: Cedar admits it for someone in the owner, and
\* the write waits for the grant store's guard.
ShareB(x, s) ==
  /\ ~guard /\ MayShare(x)
  /\ shareB' = s
  /\ shareBad' = (shareBad \/ ~InOwner(x))
  /\ UNCHANGED <<aIn, bInG, gLive, stored, proc, running, shareG, gHold, initiator, guard,
                 accessBad, roleBad, askBad, holdBad>>
  /\ Cut

\* resource.share naming G, first step: the registry's admission hold sees
\* G live and the actor in the owner.
HoldG(x, s) ==
  /\ gHold = NoShare /\ MayShare(x) /\ gLive
  /\ gHold' = s
  /\ shareBad' = (shareBad \/ ~InOwner(x))
  /\ UNCHANGED <<aIn, bInG, gLive, stored, proc, running, shareB, shareG, Work, accessBad, roleBad, askBad, holdBad>>

\* Second step: the grant store writes the row the hold admitted, then the
\* hold ends.
WriteG ==
  /\ gHold # NoShare /\ ~guard
  /\ shareG' = gHold /\ gHold' = NoShare
  /\ holdBad' = (holdBad \/ ~gLive)
  /\ UNCHANGED <<aIn, bInG, gLive, stored, proc, running, shareB, initiator, guard, accessBad, roleBad, shareBad, askBad>>
  /\ Cut

RevokeB(x) ==
  /\ ~guard /\ MayShare(x) /\ shareB.on /\ shareB' = NoShare
  /\ shareBad' = (shareBad \/ ~InOwner(x))
  /\ UNCHANGED <<aIn, bInG, gLive, stored, proc, running, shareG, gHold, initiator, guard,
                 accessBad, roleBad, askBad, holdBad>>
  /\ Cut

RevokeG(x) ==
  /\ ~guard /\ MayShare(x) /\ shareG.on /\ shareG' = NoShare
  /\ shareBad' = (shareBad \/ ~InOwner(x))
  /\ UNCHANGED <<aIn, bInG, gLive, stored, proc, running, shareB, gHold, initiator, guard,
                 accessBad, roleBad, askBad, holdBad>>
  /\ Cut

\* The clock passes B's share's end time. Nothing is written: the next check
\* refuses, and the turn wakes at the end time to settle (`Settle`).
ExpireB ==
  /\ ~guard /\ shareB.on /\ shareB.ends /\ ~shareB.past
  /\ shareB' = [shareB EXCEPT !.past = TRUE]
  /\ UNCHANGED <<aIn, bInG, gLive, stored, proc, running, shareG, gHold, Work, Flags>>

\* B starts a turn. Starting one is using the channel: a use share. A parked
\* agent is started for it, with what the start reads.
StartTurnB ==
  /\ turn = "off" /\ Decide("drive")
  /\ turn' = "on" /\ initiator' = "b"
  /\ proc' = TRUE /\ running' = KeyNow
  /\ roleBad' = (roleBad \/ ~Truth("drive"))
  /\ UNCHANGED <<aIn, bInG, gLive, stored, shareB, shareG, gHold, guard,
                 accessBad, shareBad, askBad, holdBad>>

\* A call of B's turn takes the read guard and asks Cedar again. A refused
\* call stops the turn.
Check ==
  /\ turn = "on" /\ initiator = "b" /\ ~guard
  /\ IF Decide("drive")
       THEN guard' = TRUE /\ turn' = turn
       ELSE turn' = "off" /\ guard' = guard
  /\ UNCHANGED <<aIn, bInG, gLive, Rows, initiator, Flags>>

\* The call starts under the guard, then lets it go.
Start ==
  /\ guard
  /\ accessBad' = (accessBad \/ ~Truth("drive"))
  /\ guard' = FALSE
  /\ UNCHANGED <<aIn, bInG, gLive, Rows, turn, initiator,
                 roleBad, shareBad, askBad, holdBad>>

\* The turn asks a question. It goes to the person who started the turn.
AskTarget == initiator

Ask ==
  /\ turn = "on" /\ ~guard
  /\ turn' = "asking"
  /\ askBad' = (askBad \/ AskTarget # initiator)
  /\ UNCHANGED <<aIn, bInG, gLive, Rows, initiator, guard,
                 accessBad, roleBad, shareBad, holdBad>>

\* B answers. Answering uses the channel, so Cedar is asked again.
Answer ==
  /\ turn = "asking"
  /\ Decide("drive")
  /\ turn' = "on"
  /\ accessBad' = (accessBad \/ ~Truth("drive"))
  /\ UNCHANGED <<aIn, bInG, gLive, Rows, initiator, guard,
                 roleBad, shareBad, askBad, holdBad>>

\* A turn B started that nothing lets B use any more stops and its open
\* question is settled: woken by the end time or by the registry's change
\* notice, so it does not wait on B.
Settle ==
  /\ turn # "off" /\ initiator = "b" /\ ~guard /\ ~Decide("drive")
  /\ turn' = "off"
  /\ UNCHANGED <<aIn, bInG, gLive, Rows, initiator, guard, Flags>>

EndTurn ==
  /\ turn # "off" /\ ~guard /\ turn' = "off"
  /\ UNCHANGED <<aIn, bInG, gLive, Rows, initiator, guard, Flags>>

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
     \/ \E k \in BOOLEAN : SetKey(k)
     \/ Launch \/ Park
     \/ \E x \in {"a", "b"} :
          \/ RevokeB(x) \/ RevokeG(x)
          \/ \E s \in Made : ShareB(x, s)
          \/ \E s \in MadeG : HoldG(x, s)
     \/ StartTurnB \/ Check \/ Start \/ Ask \/ Answer \/ Settle \/ EndTurn
     \/ Read

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ aIn \in BOOLEAN /\ bInG \in BOOLEAN /\ gLive \in BOOLEAN /\ stored \in BOOLEAN
  /\ proc \in BOOLEAN /\ running \in BOOLEAN
  /\ shareB \in Shares /\ shareG \in Shares /\ gHold \in {NoShare} \cup Made
  /\ turn \in {"off", "on", "asking"} /\ initiator \in {"a", "b"}
  /\ guard \in BOOLEAN
  /\ accessBad \in BOOLEAN /\ roleBad \in BOOLEAN /\ shareBad \in BOOLEAN
  /\ askBad \in BOOLEAN /\ holdBad \in BOOLEAN

NoAccessAfterShareEnds == ~accessBad

RoleRespected == ~roleBad

SharedByOwner == ~shareBad

NoShareToDeletedTeam == (shareG.on => gLive) /\ ~holdBad

AskToInitiator == ~askBad

=============================================================================
