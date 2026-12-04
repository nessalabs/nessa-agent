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
\*   3. A code exchange: the client trades a sign-in's code for tokens and
\*      then holds them. The person may sign out or sign in again meanwhile.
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
\*   entry        the desktop's registry entry for the gateway: a sign-in
\*                (re-pair) replaces it with a new one.
\*   bound        each process's connection: the entry it belongs to. A
\*                reconnect binds it to the current one.
\*   attempt, current, waiting, added
\*                the desktop: how many attempts began, the one still current
\*                (0 = none: cancelled or finished), the attempts whose code
\*                exchange is out, and the attempts that added a gateway.
\*   late, lateTok
\*                one code exchange that is out while other things happen:
\*                "out" while nothing has replaced the tokens since it began,
\*                "stale" once a sign-in or sign-out has, then "done"; and the
\*                refresh token the provider gave it.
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
EntryFenced == TRUE     \* a connection reads the tokens only while its gateway entry is current
ExchangeFenced == TRUE  \* a code exchange holds its tokens only if nothing replaced them since it began

VARIABLES store, holder, valid, next, pc, seen, got, starts,
          attempt, current, waiting, added, out, cancelled, entry, bound,
          late, lateTok
vars == <<store, holder, valid, next, pc, seen, got, starts,
          attempt, current, waiting, added, out, cancelled, entry, bound,
          late, lateTok>>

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
  /\ entry = 1
  /\ bound = [p \in Procs |-> 1]
  /\ late = "none"
  /\ lateTok = 0

Free(who) == holder = "none" \/ holder = who

Read(p) ==
  /\ pc[p] = "idle"
  /\ starts[p] < MaxRefreshes
  /\ store # 0
  /\ ~EntryFenced \/ bound[p] = entry
  /\ ~SingleFlight \/ holder = "none"
  /\ holder' = IF SingleFlight THEN p ELSE holder
  /\ seen' = [seen EXCEPT ![p] = store]
  /\ pc' = [pc EXCEPT ![p] = "read"]
  /\ starts' = [starts EXCEPT ![p] = @ + 1]
  /\ UNCHANGED <<store, valid, next, got, attempt, current, waiting, added, out, cancelled, entry, bound, late, lateTok>>

Exchange(p) ==
  /\ pc[p] = "read"
  /\ seen[p] \notin valid \/ next <= MaxTokens
  /\ IF seen[p] \in valid
       THEN /\ valid' = (valid \ {seen[p]}) \cup {next}
            /\ got' = [got EXCEPT ![p] = next]
            /\ next' = next + 1
       ELSE /\ got' = [got EXCEPT ![p] = -1]
            /\ UNCHANGED <<valid, next, entry, bound, late, lateTok>>
  /\ pc' = [pc EXCEPT ![p] = "answered"]
  /\ UNCHANGED <<store, holder, seen, starts, attempt, current, waiting, added, out, cancelled, entry, bound, late, lateTok>>

Busy(p) ==
  /\ p = "a"
  /\ pc[p] = "read"
  /\ store' = IF ForgetOnlyDeadGrant THEN store ELSE 0
  /\ holder' = IF holder = p THEN "none" ELSE holder
  /\ pc' = [pc EXCEPT ![p] = "idle"]
  /\ UNCHANGED <<valid, next, seen, got, starts, attempt, current, waiting, added, out, cancelled, entry, bound, late, lateTok>>

Write(p) ==
  /\ pc[p] = "answered"
  /\ store' = IF bound[p] # entry THEN store
              ELSE IF CompareOnWrite /\ store # seen[p] THEN store
              ELSE IF got[p] = -1 THEN 0 ELSE got[p]
  /\ holder' = IF holder = p THEN "none" ELSE holder
  /\ pc' = [pc EXCEPT ![p] = "idle"]
  /\ UNCHANGED <<valid, next, seen, got, starts, attempt, current, waiting, added, out, cancelled, entry, bound, late, lateTok>>

SignIn ==
  /\ next <= MaxTokens
  /\ ~PersonHolds \/ holder = "none"
  /\ valid' = valid \cup {next}
  /\ store' = next
  /\ next' = next + 1
  /\ out' = FALSE
  /\ entry' = entry + 1
  /\ late' = IF late = "out" THEN "stale" ELSE late
  /\ UNCHANGED <<holder, pc, seen, got, starts, attempt, current, waiting, added, cancelled, bound, lateTok>>

SignOut ==
  /\ ~out
  /\ ~PersonHolds \/ holder = "none"
  /\ store' = 0
  /\ out' = TRUE
  /\ late' = IF late = "out" THEN "stale" ELSE late
  /\ UNCHANGED <<holder, valid, next, pc, seen, got, starts, attempt, current, waiting, added, cancelled, entry, bound, lateTok>>

Rebind(p) ==
  /\ p = "a"
  /\ pc[p] = "idle"
  /\ bound[p] # entry
  /\ bound' = [bound EXCEPT ![p] = entry]
  /\ UNCHANGED <<store, holder, valid, next, pc, seen, got, starts,
                 attempt, current, waiting, added, out, cancelled, entry, late, lateTok>>

ExchangeStart ==
  /\ late = "none"
  /\ next <= MaxTokens
  /\ valid' = valid \cup {next}
  /\ lateTok' = next
  /\ next' = next + 1
  /\ late' = "out"
  /\ UNCHANGED <<store, holder, pc, seen, got, starts, attempt, current, waiting, added, out, cancelled, entry, bound>>

ExchangeHold ==
  /\ late \in {"out", "stale"}
  /\ ~PersonHolds \/ holder = "none"
  /\ IF ExchangeFenced /\ late = "stale"
       THEN UNCHANGED <<store, out>>
       ELSE /\ store' = lateTok
            /\ out' = IF late = "out" THEN FALSE ELSE out
  /\ late' = "done"
  /\ UNCHANGED <<holder, valid, next, pc, seen, got, starts, attempt, current, waiting, added, cancelled, entry, bound, lateTok>>

Begin ==
  /\ attempt < MaxAttempts
  /\ attempt' = attempt + 1
  /\ current' = attempt + 1
  /\ waiting' = waiting \cup {attempt + 1}
  /\ UNCHANGED <<store, holder, valid, next, pc, seen, got, starts, added, out, cancelled, entry, bound, late, lateTok>>

Cancel ==
  /\ current # 0
  /\ cancelled' = cancelled \cup {current}
  /\ current' = 0
  /\ UNCHANGED <<store, holder, valid, next, pc, seen, got, starts, attempt, waiting, added, out, entry, bound, late, lateTok>>

Exchanged(w) ==
  /\ w \in waiting
  /\ added' = IF AttemptChecked /\ w # current THEN added ELSE added \cup {w}
  /\ current' = IF current = w THEN 0 ELSE current
  /\ waiting' = waiting \ {w}
  /\ UNCHANGED <<store, holder, valid, next, pc, seen, got, starts, attempt, out, cancelled, entry, bound, late, lateTok>>

Next ==
  \/ \E p \in Procs : Read(p) \/ Exchange(p) \/ Busy(p) \/ Write(p) \/ Rebind(p)
  \/ SignIn \/ SignOut \/ ExchangeStart \/ ExchangeHold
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
  /\ entry \in 1..MaxTokens
  /\ bound \in [Procs -> 1..MaxTokens]
  /\ late \in {"none", "out", "stale", "done"}
  /\ lateTok \in 0..MaxTokens

\* A sign-out stays: no refresh that was out writes tokens back.
SignOutSticks == out => store = 0

\* While the person is signed in and no refresh is out, the stored refresh
\* token is one the provider still accepts: no refresh lost the sign-in.
SignInKept == (~out /\ Idle) => (store # 0 /\ store \in valid)

\* A cancelled attempt never adds its gateway.
NoAddAfterCancel == added \cap cancelled = {}

Constraint == ControlScope
====
