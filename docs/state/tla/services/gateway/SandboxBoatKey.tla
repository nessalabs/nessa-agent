---- MODULE SandboxBoatKey -----------------------------------------------------
\* One sandbox instance key at Boat (contract cases 1, 2 and 12). Boat's create
\* takes an Idempotency-Key, and the adapter always sends key.name(). Boat
\* answers a second create with the same key with the sandbox the first one
\* made, whatever state that sandbox is in now; the adapter treats a second
\* create with another body as refused (it reads the key again), because Boat
\* does not promise to compare bodies.
\*
\* Unlike EC2, a deleted Boat sandbox leaves the listing as soon as its
\* deletion completes. So the adapter destroys in two steps: it labels every
\* listed sandbox of the key nessa_retired (still listed, read as retiring),
\* then asks Boat to delete it (deleting), and Boat deletes it in the
\* background (gone, no longer listed). The delete can be refused or lost after
\* the label went on; then only the leader's sweep asks again, so the deployment
\* listing keeps showing a labelled sandbox Boat still holds. Boat keeps an Idempotency-Key for
\* 24 hours, whether or not its sandbox still exists; the model lets Boat forget
\* it only when no create is in flight, which is what 24 hours means next to a
\* create's call budget, and only once the listing shows the sandbox.
\*
\* Rules:
\*   AtMostOneLive       the key never has two live sandboxes.
\*   AnswersAgree        every caller that was answered a sandbox was answered
\*                       the same one.
\*   NoDeadAnswer        no caller is answered a sandbox that was retiring or
\*                       gone when it was answered.
\*   NoCreateAfterRetire no create that began while Boat remembered the key
\*                       makes a sandbox after a destroy that saw all of the
\*                       key's sandboxes.
\*   RetiredAnswered     a create that begins after that destroy, while Boat
\*                       still remembers the key, answers "retired".
\*   RetiredIsSwept      a labelled sandbox Boat still holds and lists can
\*                       always be deleted again by the sweep.
\*   SweptAway           every such sandbox is deleted in the end, however
\*                       many deletes were refused.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
  Callers,   \* callers that create the key concurrently
  MaxIds,    \* sandboxes a behaviour may make
  MaxTries   \* lookups a create makes after a refused body before it gives up

\* Design choices. Each is a definition so a negative control is one edit.
IdempotencyIsKey == TRUE   \* every create for the key carries the same Idempotency-Key
RefusalLooksUp == TRUE     \* a refused body sends the create back to the lookup
ReturnedStateRead == TRUE  \* a create reads the sandbox Boat answered before believing it
RetireCheck == TRUE        \* a lookup that lists a retiring sandbox answers retired
LabelBeforeDelete == TRUE  \* a destroy labels every sandbox nessa_retired before it asks
                           \* Boat to delete it, so a read tells one being deleted apart
SweepSeesRetired == TRUE   \* the deployment listing shows a labelled sandbox Boat still
                           \* holds, so the sweep destroys it again

Ids == 1..MaxIds
States == {"none", "live", "retiring", "deleting", "gone"}
Answers == [kind : {"none", "retired", "uncertain", "unavailable", "sandbox"}, m : 0..MaxIds]
Say(kind) == [kind |-> kind, m |-> 0]
Sandbox(m) == [kind |-> "sandbox", m |-> m]

VARIABLES
  sandboxes, \* [Ids -> States]: Boat's sandboxes for the key
  listed,    \* sandboxes the label listing shows (lags creates; gone ones leave it)
  token,     \* [m, par]: the sandbox and body Boat remembers for the key (m = 0: none)
  differ,    \* whether the two callers send different bodies
  pc,        \* [Callers -> {"idle", "lookup", "post", "done"}]
  tries,     \* [Callers -> 0..MaxTries]
  answer,    \* [Callers -> Answers]
  late,      \* [Callers -> BOOLEAN]: began after a full destroy, the key remembered
  blind,     \* [Callers -> BOOLEAN]: began after Boat forgot the key of a made sandbox
  destroyed, \* "no", "all" (labelled every sandbox) or "partial"
  log,       \* [m, lost] for each sandbox made after a full destroy by a caller not blind
  dead       \* a sandbox answer named a sandbox that was already retiring or gone

vars == <<sandboxes, listed, token, differ, pc, tries, answer, late, blind,
          destroyed, log, dead>>

Live == {m \in Ids : sandboxes[m] = "live"}
Made == {m \in Ids : sandboxes[m] # "none"}
Ended(m) == sandboxes[m] \in {"retiring", "deleting", "gone"}
Held(m) == sandboxes[m] \in {"retiring", "deleting"}
\* What a read can tell: Boat deletes in the background and lists a sandbox it
\* is deleting like any other, so only the nessa_retired label shows that one
\* ended before its deletion completes.
SeenEnded(m) == sandboxes[m] = "gone" \/ (LabelBeforeDelete /\ Held(m))
SeenLive(m) == sandboxes[m] = "live" \/ (~LabelBeforeDelete /\ Held(m))
Min(S) == CHOOSE m \in S : \A n \in S : m <= n
First == CHOOSE c \in Callers : TRUE
Par(c) == IF differ /\ c # First THEN 2 ELSE 1

TypeOK ==
  /\ sandboxes \in [Ids -> States]
  /\ listed \subseteq Made
  /\ token \in [m : 0..MaxIds, par : 0..2]
  /\ differ \in BOOLEAN
  /\ pc \in [Callers -> {"idle", "lookup", "post", "done"}]
  /\ tries \in [Callers -> 0..MaxTries]
  /\ answer \in [Callers -> Answers]
  /\ late \in [Callers -> BOOLEAN]
  /\ blind \in [Callers -> BOOLEAN]
  /\ destroyed \in {"no", "all", "partial"}
  /\ dead \in BOOLEAN

Init ==
  /\ sandboxes = [m \in Ids |-> "none"]
  /\ listed = {}
  /\ token = [m |-> 0, par |-> 0]
  /\ differ \in BOOLEAN
  /\ pc = [c \in Callers |-> "idle"]
  /\ tries = [c \in Callers |-> 0]
  /\ answer = [c \in Callers |-> Say("none")]
  /\ late = [c \in Callers |-> FALSE]
  /\ blind = [c \in Callers |-> FALSE]
  /\ destroyed = "no"
  /\ log = {}
  /\ dead = FALSE

Begin(c) ==
  /\ pc[c] = "idle"
  /\ pc' = [pc EXCEPT ![c] = "lookup"]
  /\ blind' = [blind EXCEPT ![c] = (token.m = 0 /\ Made # {})]
  /\ late' = [late EXCEPT ![c] = (destroyed = "all" /\ token.m # 0)]
  /\ UNCHANGED <<sandboxes, listed, token, differ, tries, answer, destroyed, log, dead>>

\* The label listing catches up with a sandbox Boat made.
Appear(m) ==
  /\ sandboxes[m] \in {"live", "retiring", "deleting"}
  /\ m \notin listed
  /\ listed' = listed \cup {m}
  /\ UNCHANGED <<sandboxes, token, differ, pc, tries, answer, late, blind,
                 destroyed, log, dead>>

\* 24 hours pass: Boat forgets the Idempotency-Key. No create is in flight
\* that long, and the listing has long shown the sandbox.
Forget ==
  /\ token.m # 0
  /\ token.m \in listed \/ sandboxes[token.m] = "gone"
  /\ \A c \in Callers : pc[c] \in {"idle", "done"}
  /\ token' = [m |-> 0, par |-> 0]
  /\ UNCHANGED <<sandboxes, listed, differ, pc, tries, answer, late, blind,
                 destroyed, log, dead>>

Finish(c, a) ==
  /\ answer' = [answer EXCEPT ![c] = a]
  /\ pc' = [pc EXCEPT ![c] = "done"]
  /\ dead' = (dead \/ (a.kind = "sandbox" /\ Ended(a.m)))

\* The adapter lists the key's sandboxes by the label nessa_key.
Lookup(c) ==
  /\ pc[c] = "lookup"
  /\ LET seenLive == {m \in listed : SeenLive(m)}
         seenRetiring == {m \in listed : SeenEnded(m)}
     IN IF RetireCheck /\ seenRetiring # {}
        THEN Finish(c, Say("retired"))
        ELSE IF seenLive # {}
        THEN Finish(c, Sandbox(Min(seenLive)))
        ELSE /\ pc' = [pc EXCEPT ![c] = "post"]
             /\ UNCHANGED <<answer, dead>>
  /\ UNCHANGED <<sandboxes, listed, token, differ, tries, late, blind,
                 destroyed, log>>

\* Boat makes a new sandbox for the request and remembers the key.
Make(c) ==
  \E m \in Ids :
    /\ sandboxes[m] = "none"
    /\ \A n \in Ids : n < m => sandboxes[n] # "none"
    /\ sandboxes' = [sandboxes EXCEPT ![m] = "live"]
    /\ token' = IF IdempotencyIsKey THEN [m |-> m, par |-> Par(c)] ELSE token
    /\ \E delivered \in BOOLEAN :
         /\ log' = IF destroyed = "all" /\ ~blind[c]
                   THEN log \cup {[m |-> m, lost |-> ~delivered]}
                   ELSE log
         /\ Finish(c, IF delivered THEN Sandbox(m) ELSE Say("uncertain"))
    /\ UNCHANGED tries

\* The adapter sends the create with the key's Idempotency-Key.
Post(c) ==
  /\ pc[c] = "post"
  /\ IF IdempotencyIsKey /\ token.m # 0
     THEN IF token.par = Par(c)
          THEN \* the same request again: Boat answers the sandbox it made
               /\ \E delivered \in BOOLEAN :
                    IF ~delivered
                    THEN Finish(c, Say("uncertain"))
                    ELSE IF ReturnedStateRead /\ SeenEnded(token.m)
                    THEN Finish(c, Say("retired"))
                    ELSE Finish(c, Sandbox(token.m))
               /\ UNCHANGED <<sandboxes, token, tries, log>>
          ELSE \* another body under the key: refused, nothing is made
               IF RefusalLooksUp /\ tries[c] < MaxTries
               THEN /\ tries' = [tries EXCEPT ![c] = @ + 1]
                    /\ pc' = [pc EXCEPT ![c] = "lookup"]
                    /\ UNCHANGED <<sandboxes, token, answer, log, dead>>
               ELSE /\ Finish(c, Say("unavailable"))
                    /\ UNCHANGED <<sandboxes, token, tries, log>>
     ELSE Make(c)
  /\ UNCHANGED <<listed, differ, late, blind, destroyed>>

\* The controller destroys the key: the adapter labels every sandbox it lists
\* nessa_retired and asks Boat to delete it. Each delete may be refused or
\* lost, which leaves that sandbox labelled and held.
Retire ==
  /\ destroyed = "no"
  /\ \E accepted \in SUBSET Ids :
       sandboxes' = [m \in Ids |->
                       IF m \in listed /\ sandboxes[m] = "live"
                       THEN IF m \in accepted THEN "deleting" ELSE "retiring"
                       ELSE sandboxes[m]]
  /\ destroyed' = IF Made # {} /\ Made \subseteq listed THEN "all" ELSE "partial"
  /\ UNCHANGED <<listed, token, differ, pc, tries, answer, late, blind, log, dead>>

\* The leader's sweep lists the deployment and destroys every sandbox it is not
\* serving. Only a refusal-free attempt is a step; a refused one changes nothing.
SweepDelete(m) ==
  /\ SweepSeesRetired
  /\ sandboxes[m] = "retiring"
  /\ m \in listed
  /\ sandboxes' = [sandboxes EXCEPT ![m] = "deleting"]
  /\ UNCHANGED <<listed, token, differ, pc, tries, answer, late, blind,
                 destroyed, log, dead>>

\* Boat completes the deletion it accepted: the sandbox leaves the listing.
Delete(m) ==
  /\ sandboxes[m] = "deleting"
  /\ sandboxes' = [sandboxes EXCEPT ![m] = "gone"]
  /\ listed' = listed \ {m}
  /\ UNCHANGED <<token, differ, pc, tries, answer, late, blind, destroyed, log, dead>>

Next ==
  \/ \E c \in Callers : Begin(c) \/ Lookup(c) \/ Post(c)
  \/ \E m \in Ids : Appear(m) \/ SweepDelete(m) \/ Delete(m)
  \/ Forget
  \/ Retire

Spec ==
  /\ Init
  /\ [][Next]_vars
  /\ \A m \in Ids : WF_vars(Appear(m)) /\ WF_vars(SweepDelete(m)) /\ WF_vars(Delete(m))

AtMostOneLive == Cardinality(Live) <= 1

\* A create that began after Boat forgot the key is outside the provider's
\* reach (see the page): the store's incarnation is the authority then.
AnswersAgree ==
  \A c, d \in Callers :
    (~blind[c] /\ ~blind[d] /\ answer[c].kind = "sandbox" /\ answer[d].kind = "sandbox")
      => answer[c] = answer[d]

NoDeadAnswer == ~dead

\* No create that began while Boat remembered the key makes a sandbox after a
\* destroy that saw all of the key's sandboxes: Boat answers it the one it
\* made before.
NoCreateAfterRetire == log = {}

RetiredAnswered ==
  \A c \in Callers : (late[c] /\ pc[c] = "done") => answer[c].kind # "sandbox"

\* A labelled sandbox Boat still holds and lists can always be deleted again.
RetiredIsSwept ==
  \A m \in Ids : (sandboxes[m] = "retiring" /\ m \in listed) => ENABLED SweepDelete(m)

\* Every labelled sandbox is deleted in the end, whatever deletes were refused.
SweptAway == \A m \in Ids : (sandboxes[m] = "retiring") ~> (sandboxes[m] = "gone")

\* Witnesses: claims the model must be able to break, so the rules above are
\* not vacuous.
NoAnswer == \A c \in Callers : answer[c].kind # "sandbox"
NoRetired == \A c \in Callers : answer[c].kind # "retired"
NoRefusal == \A c \in Callers : tries[c] = 0
NoAnswerAfterRefusal == \A c \in Callers : ~(tries[c] > 0 /\ answer[c].kind = "sandbox")
NoDeletedReplay == ~(token.m # 0 /\ sandboxes[token.m] = "gone" /\ token.m \notin listed
                     /\ \E c \in Callers : late[c] /\ answer[c].kind = "retired")
NoForgottenKey == ~(token.m = 0 /\ Made # {})
NoRefusedDelete == \A m \in Ids : sandboxes[m] # "retiring"

\* Witness slot. It holds in the design. A witness probe replaces it.
Witness == TRUE

\* Control scope. The design page leaves it TRUE; a negative control may
\* narrow it to the behaviour its counterexample needs.
ControlScope == TRUE
=============================================================================
