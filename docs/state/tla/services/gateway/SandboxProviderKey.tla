---- MODULE SandboxProviderKey -------------------------------------------------
\* One sandbox instance key at a hosted sandbox provider that has no
\* idempotency key of its own (Fly Machines; contract cases 1, 2 and 12,
\* P2-6b). The adapter is idempotent by InstanceKey ("Tagged"): the machine is
\* named key.name() and carries the key in its metadata, and every call finds
\* the key's machines by listing on that metadata, deleted ones included.
\*
\* Two callers create the key at once (a controller retrying after a lost
\* answer, or a deposed leader's late ask). The provider's list lags its
\* writes: a machine may be missing from a list for a while after its create
\* landed. A create's answer may be lost after the machine was made. The
\* controller destroys the key once (a reset, a restore, a sweep); a destroyed
\* machine stays listed with deleted ones.
\*
\* Rules:
\*   AtMostOneLive       the key never has two live machines.
\*   AnswersAgree        every caller that was answered a machine was answered
\*                       the same one.
\*   NoCreateAfterRetire no machine is made for the key after a destroy that
\*                       saw all of its machines.
\*   RetiredAnswered     a create that starts after that destroy answers
\*                       "retired".
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
  Callers,   \* callers that create the key concurrently
  MaxIds,    \* machines a behaviour may make
  MaxTries   \* lookups a create makes after a name conflict before it gives up

\* Design choices. Each is a definition so a negative control is one edit.
NameUnique == TRUE   \* the provider refuses a second live machine with one name
RetireCheck == TRUE  \* a lookup that lists a destroyed machine of the key answers retired
ConflictLooksUp == TRUE  \* a name conflict sends the create back to the lookup
CheckAfterPost == TRUE   \* after its create, the adapter lists the key again and
                         \* destroys its new machine if the key was destroyed

Ids == 1..MaxIds
Answers == [kind : {"none", "retired", "uncertain", "unavailable", "machine"}, m : 0..MaxIds]
Say(kind) == [kind |-> kind, m |-> 0]
Machine(m) == [kind |-> "machine", m |-> m]

VARIABLES
  machines,  \* [Ids -> {"none", "live", "gone"}]: the provider's machines for the key
  listed,    \* machines the provider's list shows (lags creates)
  pc,        \* [Callers -> {"idle", "lookup", "post", "check", "done"}]
  mine,      \* [Callers -> 0..MaxIds]: the machine a caller's create made (0: none)
  tries,     \* [Callers -> 0..MaxTries]
  answer,    \* [Callers -> Answers]
  late,      \* [Callers -> BOOLEAN]: began after a destroy that saw everything
  destroyed, \* "no", "all" (saw every machine) or "partial" (one was not yet listed)
  log        \* effect log: [m, lost] for each machine made after a full destroy

vars == <<machines, listed, pc, mine, tries, answer, late, destroyed, log>>

Live == {m \in Ids : machines[m] = "live"}
Made == {m \in Ids : machines[m] # "none"}
Min(S) == CHOOSE m \in S : \A n \in S : m <= n

TypeOK ==
  /\ machines \in [Ids -> {"none", "live", "gone"}]
  /\ listed \subseteq Made
  /\ pc \in [Callers -> {"idle", "lookup", "post", "check", "done"}]
  /\ mine \in [Callers -> 0..MaxIds]
  /\ tries \in [Callers -> 0..MaxTries]
  /\ answer \in [Callers -> Answers]
  /\ late \in [Callers -> BOOLEAN]
  /\ destroyed \in {"no", "all", "partial"}

Init ==
  /\ machines = [m \in Ids |-> "none"]
  /\ listed = {}
  /\ pc = [c \in Callers |-> "idle"]
  /\ mine = [c \in Callers |-> 0]
  /\ tries = [c \in Callers |-> 0]
  /\ answer = [c \in Callers |-> Say("none")]
  /\ late = [c \in Callers |-> FALSE]
  /\ destroyed = "no"
  /\ log = {}

Begin(c) ==
  /\ pc[c] = "idle"
  /\ pc' = [pc EXCEPT ![c] = "lookup"]
  /\ late' = [late EXCEPT ![c] = (destroyed = "all")]
  /\ UNCHANGED <<machines, listed, mine, tries, answer, destroyed, log>>

\* The provider's list catches up with a machine it made.
Appear(m) ==
  /\ machines[m] # "none"
  /\ m \notin listed
  /\ listed' = listed \cup {m}
  /\ UNCHANGED <<machines, pc, mine, tries, answer, late, destroyed, log>>

Finish(c, a) ==
  /\ answer' = [answer EXCEPT ![c] = a]
  /\ pc' = [pc EXCEPT ![c] = "done"]

\* The adapter lists the key's machines, deleted ones included.
Lookup(c) ==
  /\ pc[c] = "lookup"
  /\ LET seenLive == listed \cap Live
         seenGone == {m \in listed : machines[m] = "gone"}
     IN IF RetireCheck /\ seenGone # {}
        THEN Finish(c, Say("retired"))
        ELSE IF seenLive # {}
        THEN Finish(c, Machine(Min(seenLive)))
        ELSE /\ pc' = [pc EXCEPT ![c] = "post"]
             /\ UNCHANGED answer
  /\ UNCHANGED <<machines, listed, mine, tries, late, destroyed, log>>

\* The adapter asks the provider to make the machine named key.name().
Post(c) ==
  /\ pc[c] = "post"
  /\ IF NameUnique /\ Live # {}
     THEN \* the name is taken: look the key up again, or give up
          IF ConflictLooksUp /\ tries[c] < MaxTries
          THEN /\ tries' = [tries EXCEPT ![c] = @ + 1]
               /\ pc' = [pc EXCEPT ![c] = "lookup"]
               /\ UNCHANGED <<machines, mine, answer, log>>
          ELSE /\ Finish(c, Say("unavailable"))
               /\ UNCHANGED <<machines, mine, tries, log>>
     ELSE \E m \in Ids :
            /\ machines[m] = "none"
            /\ \A n \in Ids : n < m => machines[n] # "none"
            /\ machines' = [machines EXCEPT ![m] = "live"]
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
                         /\ UNCHANGED answer
                    ELSE /\ Finish(c, Machine(m))
                         /\ UNCHANGED mine
            /\ UNCHANGED tries
  /\ UNCHANGED <<listed, late, destroyed>>

\* After a delivered create the adapter lists the key again: if a destroyed
\* machine carries it, the key was retired while the create was in flight, so
\* the adapter destroys the machine it just made and answers retired.
Check(c) ==
  /\ pc[c] = "check"
  /\ IF \E m \in listed : machines[m] = "gone"
     THEN /\ machines' = [machines EXCEPT ![mine[c]] = "gone"]
          /\ Finish(c, Say("retired"))
     ELSE /\ Finish(c, Machine(mine[c]))
          /\ UNCHANGED machines
  /\ UNCHANGED <<listed, mine, tries, late, destroyed, log>>

\* The controller destroys the key: the adapter destroys every machine it lists.
Destroy ==
  /\ destroyed = "no"
  /\ machines' = [m \in Ids |-> IF m \in listed THEN "gone" ELSE machines[m]]
  /\ destroyed' = IF Made # {} /\ Made \subseteq listed THEN "all" ELSE "partial"
  /\ UNCHANGED <<listed, pc, mine, tries, answer, late, log>>

Next ==
  \/ \E c \in Callers : Begin(c) \/ Lookup(c) \/ Post(c) \/ Check(c)
  \/ \E m \in Ids : Appear(m)
  \/ Destroy

Spec == Init /\ [][Next]_vars

AtMostOneLive == Cardinality(Live) <= 1

AnswersAgree ==
  \A c, d \in Callers :
    (answer[c].kind = "machine" /\ answer[d].kind = "machine") => answer[c] = answer[d]

\* A machine made after the key was destroyed is destroyed again by the create
\* that made it, once every create has answered. A create whose answer was lost
\* cannot: its machine is the sweep's (see the page).
NoCreateAfterRetire ==
  (\A c \in Callers : pc[c] \in {"idle", "done"}) =>
    \A x \in log : x.lost \/ machines[x.m] = "gone"

RetiredAnswered ==
  \A c \in Callers : (late[c] /\ pc[c] = "done") => answer[c].kind # "machine"

\* Witnesses: claims the model must be able to break, so the rules above are
\* not vacuous.
NoAnswer == \A c \in Callers : answer[c].kind # "machine"
NoRetired == \A c \in Callers : answer[c].kind # "retired"
NoConflict == \A c \in Callers : tries[c] = 0

\* Witness slot. It holds in the design. A witness probe replaces it.
Witness == TRUE

\* Control scope. The design page leaves it TRUE; a negative control may
\* narrow it to the behaviour its counterexample needs.
ControlScope == TRUE
=============================================================================
