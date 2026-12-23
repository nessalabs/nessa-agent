---------------- MODULE Call ----------------
EXTENDS Naturals, FiniteSets
\* One client call over connections that can be lost, and the gateway that does
\* its work. Finite safety abstraction; stuttering is allowed.
CONSTANTS MaxSends

Kinds == {"read", "safe", "remembered", "once"}
Enders == {"answered", "refused", "lost", "cancelled", "timedOut", "notConnected"}

VARIABLES
  kind,      \* what the contract says about the method
  phase,     \* the call: new, sent, waiting for a connection, ended
  sends,     \* how many times the request was put on a wire
  link,      \* the client's connection: up, down, closed for good
  gateway,   \* "first", or "other" once a new connection reached another one
  strayed,   \* a send went to a gateway other than the first send's
  working,   \* sends the gateway holds and has not finished
  effects,   \* how many times the work was done
  reply,     \* the newest reply on this connection: none, answer, no, unknown
  outcome,   \* what the caller was told
  applied,   \* and whether the work may have been done
  ends       \* how many times the caller was told something
gatewayVars == <<working, effects>>
vars == <<kind, phase, sends, link, gateway, strayed, working, effects, reply, outcome, applied, ends>>

Init ==
  /\ kind \in Kinds
  /\ phase = "new" /\ sends = 0
  /\ link \in {"up", "down"} /\ gateway = "first" /\ strayed = FALSE
  /\ working = {} /\ effects = 0 /\ reply = "none"
  /\ outcome = "none" /\ applied = "none" /\ ends = 0

Changes == kind # "read"
MayRepeat == kind # "once" /\ sends < MaxSends
Doubt == IF Changes /\ sends > 0 THEN "unknown" ELSE "no"
RefusalDoubt(said) == IF Changes /\ (said = "unknown" \/ sends > 1) THEN "unknown" ELSE "no"

End(how, doubt) ==
  /\ phase' = "ended" /\ outcome' = how /\ applied' = doubt /\ ends' = ends + 1

Send ==
  /\ phase' = "sent" /\ sends' = sends + 1
  /\ working' = working \cup {sends + 1}

Begin ==
  /\ phase = "new"
  /\ IF link = "up"
       THEN Send /\ UNCHANGED <<outcome, applied, ends>>
       ELSE End("notConnected", "no") /\ UNCHANGED <<sends, working>>
  /\ UNCHANGED <<kind, link, gateway, strayed, effects, reply>>

\* The gateway finishes a send. It keeps working on one whose connection is gone.
Newest(s) == s = sends /\ link = "up" /\ phase = "sent"
Work(s) ==
  /\ s \in working /\ working' = working \ {s}
  /\ effects' = IF ~Changes \/ (kind = "remembered" /\ effects > 0) THEN effects ELSE effects + 1
  /\ \E said \in {"answer", "unknown"} : reply' = IF Newest(s) THEN said ELSE reply
  /\ UNCHANGED <<kind, phase, sends, link, gateway, strayed, outcome, applied, ends>>
Refuse(s) ==
  /\ s \in working /\ working' = working \ {s}
  /\ reply' = IF Newest(s) THEN "no" ELSE reply
  /\ UNCHANGED <<kind, phase, sends, link, gateway, strayed, effects, outcome, applied, ends>>

Receive ==
  /\ phase = "sent" /\ reply # "none" /\ reply' = "none"
  /\ IF reply = "answer" THEN End("answered", "none") ELSE End("refused", RefusalDoubt(reply))
  /\ UNCHANGED <<kind, sends, link, gateway, strayed, gatewayVars>>

Lose ==
  /\ link = "up" /\ link' = "down" /\ reply' = "none"
  /\ IF phase = "sent"
       THEN IF MayRepeat
              THEN phase' = "waiting" /\ UNCHANGED <<outcome, applied, ends>>
              ELSE End("lost", Doubt)
       ELSE UNCHANGED <<phase, outcome, applied, ends>>
  /\ UNCHANGED <<kind, sends, gateway, strayed, gatewayVars>>

Reconnect(to) ==
  /\ link = "down" /\ link' = "up"
  /\ phase = "new" => to = "first"
  /\ gateway' = to
  /\ IF phase = "waiting"
       THEN IF to = "first"
              THEN Send /\ strayed' = (to # "first") /\ UNCHANGED <<outcome, applied, ends>>
              ELSE End("lost", Doubt) /\ UNCHANGED <<strayed, sends, working>>
       ELSE UNCHANGED <<phase, strayed, sends, working, outcome, applied, ends>>
  /\ UNCHANGED <<kind, effects, reply>>

GiveUp ==
  /\ link = "down" /\ link' = "closed"
  /\ IF phase = "waiting" THEN End("lost", Doubt) ELSE UNCHANGED <<phase, outcome, applied, ends>>
  /\ UNCHANGED <<kind, sends, gateway, strayed, gatewayVars, reply>>

Stop(how) ==
  /\ phase \in {"sent", "waiting"}
  /\ End(how, Doubt)
  /\ UNCHANGED <<kind, sends, link, gateway, strayed, gatewayVars, reply>>
Cancel == Stop("cancelled")
Deadline == Stop("timedOut")

Next ==
  \/ Begin \/ Receive \/ Lose \/ GiveUp \/ Cancel \/ Deadline
  \/ \E s \in 1..MaxSends : Work(s) \/ Refuse(s)
  \/ \E to \in {"first", "other"} : Reconnect(to)
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ kind \in Kinds /\ phase \in {"new", "sent", "waiting", "ended"}
  /\ sends \in Nat /\ link \in {"up", "down", "closed"} /\ gateway \in {"first", "other"}
  /\ strayed \in BOOLEAN /\ working \subseteq (1..sends) /\ effects \in Nat
  /\ reply \in {"none", "answer", "no", "unknown"} /\ outcome \in Enders \cup {"none"}
  /\ applied \in {"none", "no", "unknown"} /\ ends \in Nat
ToldOnce == ends <= 1 /\ (phase = "ended" <=> ends = 1)
RepeatsAreBounded == sends <= MaxSends
OnceIsSentOnce == kind = "once" => sends <= 1
DoneOnce == kind \in {"once", "remembered"} => effects <= 1
NoMeansNotDone == applied = "no" => effects = 0
AnsweredMeansDone == (outcome = "answered" /\ Changes) => effects > 0
RepeatsStayOnOneGateway == ~strayed
=============================================================================
