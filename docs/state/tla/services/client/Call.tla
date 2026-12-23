---------------- MODULE Call ----------------
EXTENDS Naturals, FiniteSets
\* One client call over connections that can be lost, and the gateway that does
\* its work. Finite safety abstraction; stuttering is allowed.
CONSTANTS MaxSends

Kinds == {"read", "safe", "remembered", "once"}
Enders == {"answered", "refused", "lost", "stopped", "notConnected"}
Sends == 1..MaxSends

VARIABLES
  kind,      \* what the contract says about the method
  phase,     \* the call: new, sent, waiting for a connection, ended
  sends,     \* how many times the request was handed to a wire
  link,      \* the client's connection: up, down, closed for good
  gateway,   \* "first", or "other" once a new connection reached another one
  strayed,   \* a send went to a gateway other than the first send's
  working,   \* sends the gateway holds and has not finished
  effects,   \* how many times the work was done
  news,      \* per send, what its wire last had to say. It can be read twice.
  outcome,   \* what the caller was told
  applied,   \* and whether the work may have been done
  source,    \* the send that ended the call, 0 when none did
  ends       \* how many times the caller was told something
gatewayVars == <<working, effects>>
linkVars == <<link, gateway>>
told == <<outcome, applied, source, ends>>
vars == <<kind, phase, sends, linkVars, strayed, gatewayVars, news, told>>

Init ==
  /\ kind \in Kinds
  /\ phase = "new" /\ sends = 0
  /\ link \in {"up", "down"} /\ gateway = "first" /\ strayed = FALSE
  /\ working = {} /\ effects = 0 /\ news = [s \in Sends |-> "none"]
  /\ outcome = "none" /\ applied = "none" /\ source = 0 /\ ends = 0

Changes == kind # "read"
MayRepeat == kind # "once" /\ sends < MaxSends
Doubt(earlier) == IF Changes /\ earlier THEN "unknown" ELSE "no"

End(how, doubt, by) ==
  /\ phase' = "ended" /\ outcome' = how /\ applied' = doubt
  /\ source' = by /\ ends' = ends + 1

\* The wire takes the request, or refuses it before anything leaves.
Send ==
  /\ phase' = "sent" /\ sends' = sends + 1
  /\ strayed' = (strayed \/ gateway # "first")
  /\ \/ working' = working \cup {sends + 1} /\ UNCHANGED news
     \/ news' = [news EXCEPT ![sends + 1] = "notSent"] /\ UNCHANGED working
  /\ UNCHANGED told

Begin ==
  /\ phase = "new"
  /\ IF link = "up" THEN Send
     ELSE End("notConnected", "no", 0) /\ UNCHANGED <<sends, strayed, working, news>>
  /\ UNCHANGED <<kind, linkVars, effects>>

\* A waiting call looks at the connection as it is, not at a change of it.
Resume ==
  /\ phase = "waiting" /\ link # "down"
  /\ IF link = "up" /\ gateway = "first" THEN Send
     ELSE End("lost", Doubt(TRUE), 0) /\ UNCHANGED <<sends, strayed, working, news>>
  /\ UNCHANGED <<kind, linkVars, effects>>

\* A safe change is guarded by a revision, or ends a thing whose id is never used
\* again. A remembered one keeps its first answer. Neither is done a second time.
Guarded == kind \in {"safe", "remembered"}
\* The gateway finishes a send. It keeps working on one whose connection is gone,
\* and then nobody hears of it.
Say(s, what) == news' = IF news[s] = "none" THEN [news EXCEPT ![s] = what] ELSE news
Work(s) ==
  /\ s \in working /\ working' = working \ {s}
  /\ effects' = IF ~Changes \/ (Guarded /\ effects > 0) THEN effects ELSE effects + 1
  /\ \E what \in {"answer", "unknown"} : Say(s, what)
  /\ UNCHANGED <<kind, phase, sends, linkVars, strayed, told>>
Refuse(s) ==
  /\ s \in working /\ working' = working \ {s}
  /\ Say(s, "no")
  /\ UNCHANGED <<kind, phase, sends, linkVars, strayed, effects, told>>

\* What the connection does after the call ended is left out.
\* The connection drops or closes. Every send on it that has no answer is lost.
Drop(to) ==
  /\ phase # "ended"
  /\ link' = to
  /\ news' = [s \in Sends |-> IF link = "up" /\ s <= sends /\ news[s] = "none" THEN "lost" ELSE news[s]]
  /\ UNCHANGED <<kind, phase, sends, gateway, strayed, gatewayVars, told>>
Lose == link = "up" /\ Drop("down")
Close == link # "closed" /\ Drop("closed")
Reconnect(to) ==
  /\ phase # "ended"
  /\ phase = "new" => to = "first"
  /\ link = "down" /\ link' = "up" /\ gateway' = to
  /\ UNCHANGED <<kind, phase, sends, strayed, gatewayVars, news, told>>

\* The client reads what a send's wire had to say, possibly late and again.
Listens(s) == phase = "sent" /\ s = sends
Read(s) ==
  /\ news[s] # "none" /\ Listens(s)
  /\ \/ news[s] = "answer" /\ End("answered", "none", s)
     \/ news[s] = "unknown" /\ End("refused", Doubt(TRUE), s)
     \/ news[s] = "no" /\ End("refused", Doubt(s > 1), s)
     \/ news[s] = "notSent" /\ s = 1 /\ End("notConnected", "no", s)
     \/ /\ news[s] = "lost" \/ (news[s] = "notSent" /\ s > 1)
        /\ IF MayRepeat THEN phase' = "waiting" /\ UNCHANGED told
           ELSE End("lost", Doubt(TRUE), s)
  /\ UNCHANGED <<kind, sends, linkVars, strayed, gatewayVars, news>>

\* The caller cancels, or the time limit passes.
Stop ==
  /\ phase # "ended"
  /\ End("stopped", Doubt(sends > 0), 0)
  /\ UNCHANGED <<kind, sends, linkVars, strayed, gatewayVars, news>>

Next ==
  \/ Begin \/ Resume \/ Lose \/ Close \/ Stop
  \/ \E s \in Sends : Work(s) \/ Refuse(s) \/ Read(s)
  \/ \E to \in {"first", "other"} : Reconnect(to)
Spec == Init /\ [][Next]_vars

\* The same steps for random runs, which would otherwise mostly end
\* early. Remembered calls always get to a second send, a safe call finds
\* another gateway or none, and reads run as they like.
Steered == kind # "read" =>
  /\ (outcome' = "stopped" /\ outcome # "stopped") => (phase = "waiting" \/ sends = MaxSends)
  /\ phase = "new" => phase' = "sent"
  /\ (phase = "sent" /\ news[sends] = "none") => news'[sends] # "none"
  /\ (kind = "remembered" /\ sends < MaxSends /\ sends' < MaxSends) =>
       /\ link' # "closed" /\ gateway' = "first" /\ phase' # "ended"
       /\ news'[1] \in {"none", "lost"}
  /\ (kind = "safe" /\ gateway = "first") =>
       /\ phase' # "ended" \/ link = "closed"
       /\ news'[1] \in {"none", "lost"} /\ (link # "up" => gateway' = "other" \/ link' # "up")
SteeredSpec == Init /\ (kind = "read" \/ link = "up") /\ [][Next /\ Steered]_vars

TypeOK ==
  /\ kind \in Kinds /\ phase \in {"new", "sent", "waiting", "ended"}
  /\ sends \in Nat /\ link \in {"up", "down", "closed"} /\ gateway \in {"first", "other"}
  /\ strayed \in BOOLEAN /\ working \subseteq Sends /\ effects \in Nat
  /\ outcome \in Enders \cup {"none"} /\ applied \in {"none", "no", "unknown"}
  /\ source \in Nat /\ ends \in Nat
ToldOnce == ends <= 1 /\ (phase = "ended" <=> ends = 1)
RepeatsAreBounded == sends <= MaxSends
OnceIsSentOnce == kind = "once" => sends <= 1
DoneOnce == effects <= 1
NoMeansNotDone == applied = "no" => effects = 0
UnknownNeedsASend == applied = "unknown" => Changes /\ sends > 0
AnsweredMeansDone == (outcome = "answered" /\ Changes) => effects > 0
EndedByTheNewestSend == source \in {0, sends}
RefusedOnlySendSaysNo == (outcome = "refused" /\ sends = 1 /\ news[1] = "no") => applied = "no"
RepeatsStayOnOneGateway == ~strayed
=============================================================================
