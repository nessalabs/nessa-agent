------------------------------ MODULE StartFresh ------------------------------
\* One used chat whose agent may refuse to reopen its saved native session
\* (FRESH-001..005). Opening a used chat asks for session/resume. The agent
\* answers it, refuses it, or fails while answering. A refusal opens one new
\* native session by itself, in the same opening. Only if that open fails too
\* is the attachment failed with context_not_restored. A send is then refused
\* before it is accepted, and only the person's Start fresh, admitted from that
\* failure, opens a new native session. Every new session's restart record is
\* saved with that session's id in the same step. Start fresh is not one step: it leaves its
\* intent (the seed), stops the agent, then opens. Any opening in between, a
\* window's read included, takes the seed. A gateway restart forgets the
\* attachment failure and any seed.
EXTENDS Naturals, FiniteSets
CONSTANTS Requests, MaxSessions

RefuseSendOnRefusal == TRUE
FreshOnlyFromRefusal == TRUE
SaveTogether == TRUE
AutoFreshOnce == TRUE
AutoFreshOnlyOnRefusal == TRUE
SeedBeforeStop == TRUE

VARIABLES att, session, restarts, answered, admitted, admittedFrom, freshOpens,
          acceptedInRefusal, opened, seed, call, lost, refusals, autoOpens
vars == <<att, session, restarts, answered, admitted, admittedFrom, freshOpens,
          acceptedInRefusal, opened, seed, call, lost, refusals, autoOpens>>

Phases == {"attached", "absent", "opening_restore", "opening_auto_fresh", "opening_fresh",
           "fresh_unsaved", "failed_refused", "failed_other"}
Calls == {"none", "stop", "seed", "resolve"}

TypeOK ==
  /\ att \in Phases
  /\ session \in 0..MaxSessions
  /\ restarts \subseteq 1..MaxSessions
  /\ answered \subseteq Requests
  /\ admitted \in 0..Cardinality(Requests) + MaxSessions
  /\ admittedFrom \subseteq Phases
  /\ freshOpens \in 0..MaxSessions
  /\ acceptedInRefusal \in BOOLEAN
  /\ opened \subseteq 0..MaxSessions
  /\ seed \in BOOLEAN
  /\ call \in Calls
  /\ lost \in BOOLEAN
  /\ refusals \in 0..MaxSessions + 1
  /\ autoOpens \in 0..MaxSessions + 3

Init ==
  /\ att = "attached"
  /\ session = 0
  /\ restarts = {}
  /\ answered = {}
  /\ admitted = 0
  /\ admittedFrom = {}
  /\ freshOpens = 0
  /\ acceptedInRefusal = FALSE
  /\ opened = {0}
  /\ seed = FALSE
  /\ call = "none"
  /\ lost = FALSE
  /\ refusals = 0
  /\ autoOpens = 0

Record == <<session, restarts, answered, admitted, admittedFrom, freshOpens, acceptedInRefusal, opened,
            refusals, autoOpens>>

Close ==
  /\ att = "attached"
  /\ att' = "absent"
  /\ UNCHANGED <<Record, seed, call, lost>>

GatewayRestart ==
  /\ att' = "absent"
  /\ seed' = FALSE
  /\ call' = "none"
  /\ UNCHANGED <<Record, lost>>

\* Any opening of an absent chat: a read, a send, or Start fresh's own.
Opening ==
  /\ att = "absent"
  /\ IF seed
       THEN /\ att' = "opening_fresh"
            /\ seed' = FALSE
       ELSE /\ att' = "opening_restore"
            /\ seed' = seed

Reopen ==
  /\ Opening
  /\ UNCHANGED <<Record, call, lost>>

ResumeOk ==
  /\ att = "opening_restore"
  /\ att' = "attached"
  /\ UNCHANGED <<Record, seed, call, lost>>

OpenFresh ==
  /\ session < MaxSessions
  /\ session' = session + 1
  /\ opened' = opened \cup {session + 1}
  /\ freshOpens' = freshOpens + 1
  /\ IF SaveTogether
       THEN /\ restarts' = restarts \cup {session + 1}
            /\ att' = "attached"
       ELSE /\ restarts' = restarts
            /\ att' = "fresh_unsaved"

\* The refusal is counted; the same opening then opens one new session.
ResumeRefused ==
  /\ att = "opening_restore"
  /\ refusals <= MaxSessions
  /\ refusals' = refusals + 1
  /\ att' = "opening_auto_fresh"
  /\ UNCHANGED <<session, restarts, answered, admitted, admittedFrom, freshOpens,
                 acceptedInRefusal, opened, autoOpens, seed, call, lost>>

ResumeBroken ==
  /\ att = "opening_restore"
  /\ att' = IF AutoFreshOnlyOnRefusal THEN "failed_other" ELSE "opening_auto_fresh"
  /\ UNCHANGED <<Record, seed, call, lost>>

AutoFreshOpened ==
  /\ att = "opening_auto_fresh"
  /\ autoOpens < MaxSessions + 3
  /\ autoOpens' = autoOpens + 1
  /\ OpenFresh
  /\ UNCHANGED <<answered, admitted, admittedFrom, acceptedInRefusal, refusals, seed, call, lost>>

\* The new session did not open: the attachment fails as refused.
AutoFreshFailed ==
  /\ att = "opening_auto_fresh"
  /\ autoOpens < MaxSessions + 3
  /\ autoOpens' = autoOpens + 1
  /\ att' = IF AutoFreshOnce THEN "failed_refused" ELSE "opening_auto_fresh"
  /\ UNCHANGED <<session, restarts, answered, admitted, admittedFrom, freshOpens,
                 acceptedInRefusal, opened, refusals, seed, call, lost>>

Send ==
  /\ att \in {"attached", "absent", "failed_other", "failed_refused"}
  /\ IF att = "failed_refused" /\ RefuseSendOnRefusal
       THEN UNCHANGED vars
       ELSE IF att = "absent"
         THEN /\ Opening
              /\ UNCHANGED <<Record, call, lost>>
         ELSE /\ acceptedInRefusal' = (acceptedInRefusal \/ att = "failed_refused")
              /\ att' = IF att = "attached" THEN "attached" ELSE "opening_restore"
              /\ UNCHANGED <<session, restarts, answered, admitted, admittedFrom, freshOpens,
                             opened, seed, call, lost, refusals, autoOpens>>

StartFresh(r) ==
  /\ r \notin answered
  /\ call = "none"
  /\ answered' = answered \cup {r}
  /\ IF ~FreshOnlyFromRefusal \/ att = "failed_refused"
       THEN /\ admitted' = admitted + 1
            /\ admittedFrom' = admittedFrom \cup {att}
            /\ seed' = SeedBeforeStop
            /\ call' = "stop"
       ELSE UNCHANGED <<admitted, admittedFrom, seed, call>>
  /\ UNCHANGED <<att, session, restarts, freshOpens, acceptedInRefusal, opened, lost,
                 refusals, autoOpens>>

StopDone ==
  /\ call = "stop"
  /\ att' = "absent"
  /\ call' = IF SeedBeforeStop THEN "resolve" ELSE "seed"
  /\ UNCHANGED <<Record, seed, lost>>

SeedLate ==
  /\ call = "seed"
  /\ seed' = TRUE
  /\ call' = "resolve"
  /\ UNCHANGED <<att, Record, lost>>

\* Start fresh opens the chat if nothing else did, then takes back a seed no
\* opening took: that Start fresh stopped the agent and restarted nothing.
Resolve ==
  /\ call = "resolve"
  /\ call' = "none"
  /\ IF att = "absent"
       THEN /\ Opening
            /\ UNCHANGED lost
       ELSE /\ lost' = (lost \/ seed)
            /\ seed' = FALSE
            /\ UNCHANGED att
  /\ UNCHANGED Record

RepeatStartFresh(r) ==
  /\ r \in answered
  /\ UNCHANGED vars

FreshOpened ==
  /\ att = "opening_fresh"
  /\ OpenFresh
  /\ UNCHANGED <<answered, admitted, admittedFrom, acceptedInRefusal, seed, call, lost,
                 refusals, autoOpens>>

FreshSaved ==
  /\ att = "fresh_unsaved"
  /\ restarts' = restarts \cup {session}
  /\ att' = "attached"
  /\ UNCHANGED <<session, answered, admitted, admittedFrom, freshOpens, acceptedInRefusal,
                 opened, seed, call, lost, refusals, autoOpens>>

FreshFailed ==
  /\ att = "opening_fresh"
  /\ att' = "failed_other"
  /\ UNCHANGED <<Record, seed, call, lost>>

Next ==
  \/ Close \/ GatewayRestart \/ Reopen \/ ResumeOk \/ ResumeRefused \/ ResumeBroken \/ Send
  \/ AutoFreshOpened \/ AutoFreshFailed
  \/ \E r \in Requests : StartFresh(r) \/ RepeatStartFresh(r)
  \/ StopDone \/ SeedLate \/ Resolve
  \/ FreshOpened \/ FreshSaved \/ FreshFailed

Spec == Init /\ [][Next]_vars

NoSilentReset == freshOpens <= admitted + autoOpens
OneAutoFreshPerRefusal == autoOpens <= refusals
RestartWithItsSession == \A s \in opened : s = 0 \/ s \in restarts
NoTurnIntoRefusal == ~acceptedInRefusal
FreshOnlyFromRefusalHolds == admittedFrom \subseteq {"failed_refused"}
OneAdmissionPerRequest == admitted <= Cardinality(answered)
NoLostStartFresh == ~lost
=============================================================================
