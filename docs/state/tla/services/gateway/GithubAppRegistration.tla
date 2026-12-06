------------------------- MODULE GithubAppRegistration -------------------------
EXTENDS Naturals, FiniteSets

CONSTANTS Nonces, None

SessionBound == TRUE   \* FALSE: the callback and the confirm page take any browser session
ConfirmStep == TRUE    \* FALSE: the converted app is stored without the admin confirming it
CreateOnce == TRUE     \* FALSE: a later registration replaces the stored one

Sessions == {"admin", "adv"}
Codes == {"own", "foreign"}

VARIABLES attempt, leaked, pending, registered, writes

vars == <<attempt, leaked, pending, registered, writes>>

ControlScope == writes <= 2

TypeOK ==
  /\ attempt \in [Nonces -> {"none", "open", "pending", "ended"}]
  /\ leaked \subseteq Nonces
  /\ pending \in [Nonces -> Codes \cup {None}]
  /\ registered \in Codes \cup {None}
  /\ writes \in Nat

Init ==
  /\ attempt = [n \in Nonces |-> "none"]
  /\ leaked = {}
  /\ pending = [n \in Nonces |-> None]
  /\ registered = None
  /\ writes = 0

Start(n) ==
  /\ attempt[n] = "none"
  /\ attempt' = [attempt EXCEPT ![n] = "open"]
  /\ UNCHANGED <<leaked, pending, registered, writes>>

Leak(n) ==
  /\ attempt[n] # "none" /\ n \notin leaked
  /\ leaked' = leaked \cup {n}
  /\ UNCHANGED <<attempt, pending, registered, writes>>

Store(code) ==
  /\ IF CreateOnce /\ registered # None
       THEN UNCHANGED <<registered, writes>>
       ELSE /\ registered' = code
            /\ writes' = writes + 1

Callback(n, session, code) ==
  /\ attempt[n] = "open"
  /\ session = "admin" => (code = "own" \/ n \in leaked)
  /\ session = "adv" => n \in leaked
  /\ IF SessionBound /\ session # "admin"
       THEN /\ attempt' = [attempt EXCEPT ![n] = "ended"]
            /\ UNCHANGED <<pending, registered, writes>>
       ELSE IF ConfirmStep
              THEN /\ attempt' = [attempt EXCEPT ![n] = "pending"]
                   /\ pending' = [pending EXCEPT ![n] = code]
                   /\ UNCHANGED <<registered, writes>>
              ELSE /\ attempt' = [attempt EXCEPT ![n] = "ended"]
                   /\ Store(code)
                   /\ UNCHANGED pending
  /\ UNCHANGED leaked

Confirm(n, session) ==
  /\ attempt[n] = "pending"
  /\ session = "admin" => pending[n] = "own"
  /\ session = "adv" => ~SessionBound /\ n \in leaked
  /\ attempt' = [attempt EXCEPT ![n] = "ended"]
  /\ pending' = [pending EXCEPT ![n] = None]
  /\ Store(pending[n])
  /\ UNCHANGED leaked

Cancel(n) ==
  /\ attempt[n] = "pending"
  /\ attempt' = [attempt EXCEPT ![n] = "ended"]
  /\ pending' = [pending EXCEPT ![n] = None]
  /\ UNCHANGED <<leaked, registered, writes>>

Next ==
  \E n \in Nonces :
    \/ Start(n) \/ Leak(n) \/ Cancel(n)
    \/ \E s \in Sessions : Confirm(n, s)
    \/ \E s \in Sessions, c \in Codes : Callback(n, s, c)

Spec == Init /\ [][Next]_vars

\* The stored App is one the admin's own browser created and the admin confirmed.
OwnAppOnly == registered # "foreign"

\* The organization's App is written once; a second registration never replaces it.
RegisteredOnce == writes <= 1

Witness == TRUE
==================================================================================
