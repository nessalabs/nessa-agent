---- MODULE HostedTokenHolder ---------------------------------------------------
\* A client's hosted tokens for one gateway (P2-4, Codex round 3). Two kinds
\* of continuation run while something else can change what they act for:
\*
\*   1. A refresh: two CLI processes on one machine each read the stored
\*      tokens, spend the refresh token at the provider (single use: the
\*      provider rotates it), and write the answer. The person may sign out
\*      or sign in again meanwhile.
\*   2. A desktop sign-in attempt: it awaits the provider's code exchange and
\*      then adds the gateway. The person may cancel while it waits.
\*
\* Owners (one per fact):
\*   store        the token file for the gateway: the refresh token it holds
\*                (0 = signed out).
\*   holder       who holds the gateway's tokens: one process, the person, or
\*                nobody. Whoever holds them is their only reader-and-writer.
\*   valid, next  the provider: which refresh tokens it still accepts.
\*   pc, seen, got
\*                each process, for itself: where its refresh is, what it read,
\*                and what the provider answered (-1 = refused: the grant
\*                is dead). Busy is a rate limit or an outage: it says
\*                nothing about the grant and ends the refresh unwritten.
\*   attempt, current, waiting, added
\*                the desktop: how many attempts began, the one still current
\*                (0 = none: cancelled or finished), the attempts whose code
\*                exchange is out, and the attempts that added a gateway.
\*   Ghost: out (the person's last word was "sign out"); cancelled (attempts
\*   the person cancelled).
EXTENDS Integers, FiniteSets

CONSTANTS
  MaxRefreshes,  \* refreshes each process starts
  MaxTokens,     \* refresh tokens the provider issues in all
  MaxAttempts    \* desktop attempts

Procs == {"a", "b"}

\* Design choices; a negative control is one edit
\* (scripts/state-docs/probes/hosted-token-holder.mjs).
SingleFlight == TRUE    \* a refresh holds the tokens from its read through its write
PersonHolds == TRUE     \* a sign-in or sign-out holds the tokens to write them
CompareOnWrite == FALSE \* a write lands only over what its writer read
AttemptChecked == TRUE  \* every await in an attempt checks it is still current
ForgetOnlyDeadGrant == TRUE \* only the provider's "this grant is dead" forgets the sign-in

VARIABLES store, holder, valid, next, pc, seen, got, starts,
          attempt, current, waiting, added, out, cancelled
vars == <<store, holder, valid, next, pc, seen, got, starts,
          attempt, current, waiting, added, out, cancelled>>

Witness == TRUE         \* replaced by a reachability claim in controls
ControlScope == TRUE    \* narrows a control's state space

Init ==
  /\ store = 1
  /\ holder = "none"
  /\ valid = {1}
  /\ next = 2
  /\ pc = [p \in Procs |-> "idle"]
  /\ seen = [p \in Procs |-> 0]
  /\ got = [p \in Procs |-> 0]
  /\ starts = [p \in Procs |-> 0]
  /\ attempt = 0
  /\ current = 0
  /\ waiting = {}
  /\ added = {}
  /\ out = FALSE
  /\ cancelled = {}

Free(who) == holder = "none" \/ holder = who

Read(p) ==
  /\ pc[p] = "idle"
  /\ starts[p] < MaxRefreshes
  /\ store # 0
  /\ ~SingleFlight \/ holder = "none"
  /\ holder' = IF SingleFlight THEN p ELSE holder
  /\ seen' = [seen EXCEPT ![p] = store]
  /\ pc' = [pc EXCEPT ![p] = "read"]
  /\ starts' = [starts EXCEPT ![p] = @ + 1]
  /\ UNCHANGED <<store, valid, next, got, attempt, current, waiting, added, out, cancelled>>

Exchange(p) ==
  /\ pc[p] = "read"
  /\ seen[p] \notin valid \/ next <= MaxTokens
  /\ IF seen[p] \in valid
       THEN /\ valid' = (valid \ {seen[p]}) \cup {next}
            /\ got' = [got EXCEPT ![p] = next]
            /\ next' = next + 1
       ELSE /\ got' = [got EXCEPT ![p] = -1]
            /\ UNCHANGED <<valid, next>>
  /\ pc' = [pc EXCEPT ![p] = "answered"]
  /\ UNCHANGED <<store, holder, seen, starts, attempt, current, waiting, added, out, cancelled>>

Busy(p) ==
  /\ p = "a"
  /\ pc[p] = "read"
  /\ store' = IF ForgetOnlyDeadGrant THEN store ELSE 0
  /\ holder' = IF holder = p THEN "none" ELSE holder
  /\ pc' = [pc EXCEPT ![p] = "idle"]
  /\ UNCHANGED <<valid, next, seen, got, starts, attempt, current, waiting, added, out, cancelled>>

Write(p) ==
  /\ pc[p] = "answered"
  /\ store' = IF CompareOnWrite /\ store # seen[p] THEN store
              ELSE IF got[p] = -1 THEN 0 ELSE got[p]
  /\ holder' = IF holder = p THEN "none" ELSE holder
  /\ pc' = [pc EXCEPT ![p] = "idle"]
  /\ UNCHANGED <<valid, next, seen, got, starts, attempt, current, waiting, added, out, cancelled>>

SignIn ==
  /\ next <= MaxTokens
  /\ ~PersonHolds \/ holder = "none"
  /\ valid' = valid \cup {next}
  /\ store' = next
  /\ next' = next + 1
  /\ out' = FALSE
  /\ UNCHANGED <<holder, pc, seen, got, starts, attempt, current, waiting, added, cancelled>>

SignOut ==
  /\ ~out
  /\ ~PersonHolds \/ holder = "none"
  /\ store' = 0
  /\ out' = TRUE
  /\ UNCHANGED <<holder, valid, next, pc, seen, got, starts, attempt, current, waiting, added, cancelled>>

Begin ==
  /\ attempt < MaxAttempts
  /\ attempt' = attempt + 1
  /\ current' = attempt + 1
  /\ waiting' = waiting \cup {attempt + 1}
  /\ UNCHANGED <<store, holder, valid, next, pc, seen, got, starts, added, out, cancelled>>

Cancel ==
  /\ current # 0
  /\ cancelled' = cancelled \cup {current}
  /\ current' = 0
  /\ UNCHANGED <<store, holder, valid, next, pc, seen, got, starts, attempt, waiting, added, out>>

Exchanged(w) ==
  /\ w \in waiting
  /\ added' = IF AttemptChecked /\ w # current THEN added ELSE added \cup {w}
  /\ current' = IF current = w THEN 0 ELSE current
  /\ waiting' = waiting \ {w}
  /\ UNCHANGED <<store, holder, valid, next, pc, seen, got, starts, attempt, out, cancelled>>

Next ==
  \/ \E p \in Procs : Read(p) \/ Exchange(p) \/ Busy(p) \/ Write(p)
  \/ SignIn \/ SignOut
  \/ Begin \/ Cancel \/ \E w \in 1..MaxAttempts : Exchanged(w)

Spec == Init /\ [][Next]_vars

Idle == \A p \in Procs : pc[p] = "idle"

TypeOK ==
  /\ store \in 0..MaxTokens
  /\ holder \in Procs \cup {"none"}
  /\ valid \subseteq 1..MaxTokens
  /\ pc \in [Procs -> {"idle", "read", "answered"}]
  /\ got \in [Procs -> {-1} \cup 0..MaxTokens]
  /\ attempt \in 0..MaxAttempts
  /\ current \in 0..MaxAttempts
  /\ waiting \subseteq 1..MaxAttempts
  /\ added \subseteq 1..MaxAttempts

\* A sign-out stays: no refresh that was out writes tokens back.
SignOutSticks == out => store = 0

\* While the person is signed in and no refresh is out, the stored refresh
\* token is one the provider still accepts: no refresh lost the sign-in.
SignInKept == (~out /\ Idle) => (store # 0 /\ store \in valid)

\* A cancelled attempt never adds its gateway.
NoAddAfterCancel == added \cap cancelled = {}

Constraint == ControlScope
====
