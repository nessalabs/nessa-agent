---- MODULE SandboxEc2Key ------------------------------------------------------
\* One sandbox instance key at EC2 (contract cases 1, 2 and 12). EC2 has an
\* idempotency key of its own: RunInstances takes a client token, and the
\* adapter always sends key.name(). A second RunInstances with the token and
\* the same parameters answers the instance the first one made; with other
\* parameters it is refused (IdempotentParameterMismatch) and makes nothing.
\*
\* Two callers create the key at once (a controller retrying after a lost
\* answer, or a deposed leader's late ask). Their parameters may differ: the
\* user data holds a bootstrap token and a presigned restore address, and a
\* retry may carry fresh ones. The tag listing lags EC2's writes. A create's
\* answer may be lost after the instance was made. The controller destroys
\* the key once; a terminated instance stays listed, and EC2 may forget the
\* token of a terminated instance at any time.
\*
\* Rules:
\*   AtMostOneLive       the key never has two live instances.
\*   AnswersAgree        every caller that was answered an instance was
\*                       answered the same one.
\*   NoDeadAnswer        no caller is answered an instance EC2 had already
\*                       terminated.
\*   NoCreateAfterRetire no instance made for the key after a destroy that saw
\*                       all of its instances stays live.
\*   RetiredAnswered     a create that starts after that destroy answers
\*                       "retired".
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
  Callers,   \* callers that create the key concurrently
  MaxIds,    \* instances a behaviour may make
  MaxTries   \* lookups a create makes after a mismatch before it gives up

\* Design choices. Each is a definition so a negative control is one edit.
TokenIsKey == TRUE        \* every RunInstances for the key carries the same client token
MismatchLooksUp == TRUE   \* a parameter mismatch sends the create back to the lookup
ReturnedStateRead == TRUE \* a create reads the state of the instance EC2 answered
RetireCheck == TRUE       \* a lookup that lists a terminated instance answers retired
CheckAfterPost == TRUE    \* after its create, the adapter lists the key again and
                          \* terminates its new instance if the key was destroyed

Ids == 1..MaxIds
Answers == [kind : {"none", "retired", "uncertain", "unavailable", "instance"}, m : 0..MaxIds]
Say(kind) == [kind |-> kind, m |-> 0]
Instance(m) == [kind |-> "instance", m |-> m]

VARIABLES
  instances, \* [Ids -> {"none", "live", "gone"}]: EC2's instances for the key
  listed,    \* instances the tag listing shows (lags creates)
  token,     \* [m, par]: the instance and parameters EC2 remembers for the client token (m = 0: none)
  differ,    \* whether the two callers send different parameters
  pc,        \* [Callers -> {"idle", "lookup", "post", "check", "done"}]
  mine,      \* [Callers -> 0..MaxIds]: the instance a caller's create made (0: none)
  tries,     \* [Callers -> 0..MaxTries]
  answer,    \* [Callers -> Answers]
  late,      \* [Callers -> BOOLEAN]: began after a destroy that saw everything
  destroyed, \* "no", "all" (saw every instance) or "partial" (one was not yet listed)
  log,       \* effect log: [m, lost] for each instance made after a full destroy
  dead       \* an instance answer named an instance that was already terminated

vars == <<instances, listed, token, differ, pc, mine, tries, answer, late, destroyed, log, dead>>

Live == {m \in Ids : instances[m] = "live"}
Made == {m \in Ids : instances[m] # "none"}
Min(S) == CHOOSE m \in S : \A n \in S : m <= n
First == CHOOSE c \in Callers : TRUE
Par(c) == IF differ /\ c # First THEN 2 ELSE 1

TypeOK ==
  /\ instances \in [Ids -> {"none", "live", "gone"}]
  /\ listed \subseteq Made
  /\ token \in [m : 0..MaxIds, par : 0..2]
  /\ differ \in BOOLEAN
  /\ pc \in [Callers -> {"idle", "lookup", "post", "check", "done"}]
  /\ mine \in [Callers -> 0..MaxIds]
  /\ tries \in [Callers -> 0..MaxTries]
  /\ answer \in [Callers -> Answers]
  /\ late \in [Callers -> BOOLEAN]
  /\ destroyed \in {"no", "all", "partial"}
  /\ dead \in BOOLEAN

Init ==
  /\ instances = [m \in Ids |-> "none"]
  /\ listed = {}
  /\ token = [m |-> 0, par |-> 0]
  /\ differ \in BOOLEAN
  /\ pc = [c \in Callers |-> "idle"]
  /\ mine = [c \in Callers |-> 0]
  /\ tries = [c \in Callers |-> 0]
  /\ answer = [c \in Callers |-> Say("none")]
  /\ late = [c \in Callers |-> FALSE]
  /\ destroyed = "no"
  /\ log = {}
  /\ dead = FALSE

Begin(c) ==
  /\ pc[c] = "idle"
  /\ pc' = [pc EXCEPT ![c] = "lookup"]
  /\ late' = [late EXCEPT ![c] = (destroyed = "all")]
  /\ UNCHANGED <<instances, listed, token, differ, mine, tries, answer, destroyed, log, dead>>

\* The tag listing catches up with an instance EC2 made.
Appear(m) ==
  /\ instances[m] # "none"
  /\ m \notin listed
  /\ listed' = listed \cup {m}
  /\ UNCHANGED <<instances, token, differ, pc, mine, tries, answer, late, destroyed, log, dead>>

\* EC2 forgets the client token of a terminated instance.
Forget ==
  /\ token.m # 0
  /\ instances[token.m] = "gone"
  /\ token' = [m |-> 0, par |-> 0]
  /\ UNCHANGED <<instances, listed, differ, pc, mine, tries, answer, late, destroyed, log, dead>>

Finish(c, a) ==
  /\ answer' = [answer EXCEPT ![c] = a]
  /\ pc' = [pc EXCEPT ![c] = "done"]
  /\ dead' = (dead \/ (a.kind = "instance" /\ instances[a.m] = "gone"))

\* The adapter lists the key's instances by tag, terminated ones included.
Lookup(c) ==
  /\ pc[c] = "lookup"
  /\ LET seenLive == listed \cap Live
         seenGone == {m \in listed : instances[m] = "gone"}
     IN IF RetireCheck /\ seenGone # {}
        THEN Finish(c, Say("retired"))
        ELSE IF seenLive # {}
        THEN Finish(c, Instance(Min(seenLive)))
        ELSE /\ pc' = [pc EXCEPT ![c] = "post"]
             /\ UNCHANGED <<answer, dead>>
  /\ UNCHANGED <<instances, listed, token, differ, mine, tries, late, destroyed, log>>

\* EC2 makes a new instance for the request and remembers the token.
Make(c) ==
  \E m \in Ids :
    /\ instances[m] = "none"
    /\ \A n \in Ids : n < m => instances[n] # "none"
    /\ instances' = [instances EXCEPT ![m] = "live"]
    /\ token' = IF TokenIsKey THEN [m |-> m, par |-> Par(c)] ELSE token
    /\ \E delivered \in BOOLEAN :
         /\ log' = IF destroyed = "all"
                   THEN log \cup {[m |-> m, lost |-> ~delivered]}
                   ELSE log
         /\ IF ~delivered
            THEN /\ Finish(c, Say("uncertain"))
                 /\ UNCHANGED mine
            ELSE IF CheckAfterPost
            THEN /\ pc' = [pc EXCEPT ![c] = "check"]
                 /\ mine' = [mine EXCEPT ![c] = m]
                 /\ UNCHANGED <<answer, dead>>
            ELSE /\ Finish(c, Instance(m))
                 /\ UNCHANGED mine
    /\ UNCHANGED tries

\* The adapter sends RunInstances with the key's client token.
Post(c) ==
  /\ pc[c] = "post"
  /\ IF TokenIsKey /\ token.m # 0
     THEN IF token.par = Par(c)
          THEN \* the same request again: EC2 answers the instance it made
               /\ \E delivered \in BOOLEAN :
                    IF ~delivered
                    THEN Finish(c, Say("uncertain"))
                    ELSE IF ReturnedStateRead /\ instances[token.m] = "gone"
                    THEN Finish(c, Say("retired"))
                    ELSE Finish(c, Instance(token.m))
               /\ UNCHANGED <<instances, token, mine, tries, log>>
          ELSE \* other parameters under the token: refused, nothing is made
               IF MismatchLooksUp /\ tries[c] < MaxTries
               THEN /\ tries' = [tries EXCEPT ![c] = @ + 1]
                    /\ pc' = [pc EXCEPT ![c] = "lookup"]
                    /\ UNCHANGED <<instances, token, mine, answer, log, dead>>
               ELSE /\ Finish(c, Say("unavailable"))
                    /\ UNCHANGED <<instances, token, mine, tries, log>>
     ELSE Make(c)
  /\ UNCHANGED <<listed, differ, late, destroyed>>

\* After a delivered create the adapter lists the key again: if a terminated
\* instance carries it, the key was retired while the create was in flight, so
\* the adapter terminates the instance it just made and answers retired.
Check(c) ==
  /\ pc[c] = "check"
  /\ IF \E m \in listed : instances[m] = "gone"
     THEN /\ instances' = [instances EXCEPT ![mine[c]] = "gone"]
          /\ Finish(c, Say("retired"))
     ELSE /\ Finish(c, Instance(mine[c]))
          /\ UNCHANGED instances
  /\ UNCHANGED <<listed, token, differ, mine, tries, late, destroyed, log>>

\* The controller destroys the key: the adapter terminates every instance it lists.
Destroy ==
  /\ destroyed = "no"
  /\ instances' = [m \in Ids |-> IF m \in listed THEN "gone" ELSE instances[m]]
  /\ destroyed' = IF Made # {} /\ Made \subseteq listed THEN "all" ELSE "partial"
  /\ UNCHANGED <<listed, token, differ, pc, mine, tries, answer, late, log, dead>>

Next ==
  \/ \E c \in Callers : Begin(c) \/ Lookup(c) \/ Post(c) \/ Check(c)
  \/ \E m \in Ids : Appear(m)
  \/ Forget
  \/ Destroy

Spec == Init /\ [][Next]_vars

AtMostOneLive == Cardinality(Live) <= 1

AnswersAgree ==
  \A c, d \in Callers :
    (answer[c].kind = "instance" /\ answer[d].kind = "instance") => answer[c] = answer[d]

NoDeadAnswer == ~dead

\* An instance made after the key was destroyed is terminated again by the
\* create that made it, once every create has answered. A create whose answer
\* was lost cannot: its instance is the sweep's (see the page).
NoCreateAfterRetire ==
  (\A c \in Callers : pc[c] \in {"idle", "done"}) =>
    \A x \in log : x.lost \/ instances[x.m] = "gone"

RetiredAnswered ==
  \A c \in Callers : (late[c] /\ pc[c] = "done") => answer[c].kind # "instance"

\* Witnesses: claims the model must be able to break, so the rules above are
\* not vacuous.
NoAnswer == \A c \in Callers : answer[c].kind # "instance"
NoRetired == \A c \in Callers : answer[c].kind # "retired"
NoMismatch == \A c \in Callers : tries[c] = 0
NoAnswerAfterMismatch == \A c \in Callers : ~(tries[c] > 0 /\ answer[c].kind = "instance")
NoForgottenToken == ~(token.m = 0 /\ Made # {})

\* Witness slot. It holds in the design. A witness probe replaces it.
Witness == TRUE

\* Control scope. The design page leaves it TRUE; a negative control may
\* narrow it to the behaviour its counterexample needs.
ControlScope == TRUE
=============================================================================
