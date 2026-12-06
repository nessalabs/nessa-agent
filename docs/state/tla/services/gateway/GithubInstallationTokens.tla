------------------------ MODULE GithubInstallationTokens ------------------------
EXTENDS Naturals

CONSTANTS Callers, Lifetime, Margin, MaxClock, None

SingleFlight == TRUE  \* FALSE: every caller that finds no usable token posts its own mint
CacheMargin == TRUE   \* FALSE: a cached token is handed out until it has expired
DecideAfter == TRUE   \* FALSE: connector.use is asked only before the token is fetched
FreshAtIssue == TRUE  \* FALSE: a token fetched before a wait is handed out without a second look at its expiry

VARIABLES clock, attached, cache, inflight, pc, hold, issued, posts

vars == <<clock, attached, cache, inflight, pc, hold, issued, posts>>

ControlScope == posts <= 2

Steps == {"idle", "checked", "waiting", "got", "done"}

TypeOK ==
  /\ clock \in 0..MaxClock
  /\ attached \in BOOLEAN
  /\ cache \in Nat \cup {None}
  /\ inflight \in Nat
  /\ pc \in [Callers -> Steps]
  /\ hold \in [Callers -> Nat \cup {None}]
  /\ issued \subseteq [c : Callers, at : Nat, exp : Nat, attached : BOOLEAN]
  /\ posts \in Nat

Init ==
  /\ clock = 0
  /\ attached = TRUE
  /\ cache = None
  /\ inflight = 0
  /\ pc = [c \in Callers |-> "idle"]
  /\ hold = [c \in Callers |-> None]
  /\ issued = {}
  /\ posts = 0

Usable(exp) == IF CacheMargin THEN exp >= clock + Margin ELSE exp > clock

Ask(c) ==
  /\ pc[c] = "idle"
  /\ pc' = [pc EXCEPT ![c] = IF attached THEN "checked" ELSE "done"]
  /\ UNCHANGED <<clock, attached, cache, inflight, hold, issued, posts>>

Take(c) ==
  /\ pc[c] = "checked"
  /\ IF cache # None /\ Usable(cache)
       THEN /\ pc' = [pc EXCEPT ![c] = "got"]
            /\ hold' = [hold EXCEPT ![c] = cache]
            /\ UNCHANGED <<inflight, posts>>
       ELSE /\ pc' = [pc EXCEPT ![c] = "waiting"]
            /\ UNCHANGED hold
            /\ IF SingleFlight /\ inflight > 0
                 THEN UNCHANGED <<inflight, posts>>
                 ELSE /\ inflight' = inflight + 1
                      /\ posts' = posts + 1
  /\ UNCHANGED <<clock, attached, cache, issued>>

Waiting == {c \in Callers : pc[c] = "waiting"}

Minted ==
  /\ inflight > 0
  /\ inflight' = inflight - 1
  /\ cache' = clock + Lifetime
  /\ pc' = [c \in Callers |-> IF c \in Waiting THEN "got" ELSE pc[c]]
  /\ hold' = [c \in Callers |-> IF c \in Waiting THEN clock + Lifetime ELSE hold[c]]
  /\ UNCHANGED <<clock, attached, issued, posts>>

MintFailed ==
  /\ inflight > 0
  /\ inflight' = inflight - 1
  /\ pc' = [c \in Callers |-> IF c \in Waiting THEN "done" ELSE pc[c]]
  /\ UNCHANGED <<clock, attached, cache, hold, issued, posts>>

Issue(c) ==
  /\ pc[c] = "got"
  /\ IF FreshAtIssue /\ ~Usable(hold[c])
       THEN /\ pc' = [pc EXCEPT ![c] = "checked"]
            /\ hold' = [hold EXCEPT ![c] = None]
            /\ UNCHANGED issued
       ELSE /\ pc' = [pc EXCEPT ![c] = "done"]
            /\ hold' = [hold EXCEPT ![c] = None]
            /\ issued' = IF DecideAfter /\ ~attached
                           THEN issued
                           ELSE issued \cup {[c |-> c, at |-> clock, exp |-> hold[c],
                                              attached |-> attached]}
  /\ UNCHANGED <<clock, attached, cache, inflight, posts>>

Tick ==
  /\ clock < MaxClock
  /\ clock' = clock + 1
  /\ UNCHANGED <<attached, cache, inflight, pc, hold, issued, posts>>

Detach ==
  /\ attached
  /\ attached' = FALSE
  /\ UNCHANGED <<clock, cache, inflight, pc, hold, issued, posts>>

Next ==
  \/ \E c \in Callers : Ask(c) \/ Take(c) \/ Issue(c)
  \/ Minted \/ MintFailed \/ Tick \/ Detach

Spec == Init /\ [][Next]_vars

\* Every token handed out has at least Margin left when it leaves the leader.
FreshAtHandout == \A i \in issued : i.exp >= i.at + Margin

\* A token is handed out only while the chat's profile still has the connector.
AttachedAtIssue == \A i \in issued : i.attached

\* One mint of an installation is in flight at a time, whatever the callers.
OneMintAtATime == inflight <= 1

Witness == TRUE
==================================================================================
