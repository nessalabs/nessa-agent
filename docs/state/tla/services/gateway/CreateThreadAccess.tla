---- MODULE CreateThreadAccess ----
\* The access a thread made by create_thread starts at, across retries of
\* one call and a person who changes the calling chat's access meanwhile.
\*
\* Owners, one fact each:
\*  - the person owns the calling chat's access, and may change it at any time;
\*  - the access policy decides, in the call's admission, whether an asked
\*    access is within the calling chat's access as read then;
\*  - the SDK's record of the spawn owns whether the request's thread was made
\*    and at which access. A call whose request already made its thread is a
\*    replay: admission asks no access question, and creation answers the
\*    first one with its stored access.
\* Two calls under one requestId, with the same arguments, may run at once.
\* A gateway restart ends every call in flight; the stores keep what they saved.
EXTENDS Naturals, TLC

VARIABLES pmode, chan, want, pc, readMode, made, acc, ceil, answer,
          crashes, retries, moves, lie
vars == <<pmode, chan, want, pc, readMode, made, acc, ceil, answer,
          crashes, retries, moves, lie>>

Calls == {1, 2}
\* Two levels stand for the order Ask < Auto < Full; the policy compares
\* pairs, so two are enough to show above and not above.
Ask == 0
Full == 1
Modes == 0..Full
NoAccess == 2
MaxCrashes == 1
MaxRetries == 1
MaxMoves == 1
Pcs == {"idle", "admitted", "done", "dead"}
Answers == {"none", "made", "accessRefused"}

Init ==
    /\ pmode \in Modes
    /\ chan \in BOOLEAN
    /\ want \in Modes \cup {NoAccess}
    /\ pc = [c \in Calls |-> "idle"]
    /\ readMode = [c \in Calls |-> Ask]
    /\ made = FALSE
    /\ acc = Ask
    /\ ceil = Ask
    /\ answer = [c \in Calls |-> "none"]
    /\ crashes = 0
    /\ retries = [c \in Calls |-> 0]
    /\ moves = 0
    /\ lie = FALSE

\* The asked access, or else Ask outside a channel and the channel's preset
\* (the calling chat's access) inside one.
Chosen(c) == IF want = NoAccess THEN (IF chan THEN readMode[c] ELSE Ask) ELSE want

\* The person changes the calling chat's access.
Move ==
    /\ moves < MaxMoves
    /\ \E m \in Modes \ {pmode} : pmode' = m
    /\ moves' = moves + 1
    /\ UNCHANGED <<chan, want, pc, readMode, made, acc, ceil, answer, crashes, retries>>

\* Admission: a replay asks nothing; otherwise the policy compares the asked
\* access with the calling chat's access read now.
Admit(c) ==
    /\ pc[c] = "idle"
    /\ IF ~made /\ want # NoAccess /\ want > pmode
       THEN /\ answer' = [answer EXCEPT ![c] = "accessRefused"]
            /\ pc' = [pc EXCEPT ![c] = "done"]
            /\ UNCHANGED readMode
       ELSE /\ readMode' = [readMode EXCEPT ![c] = pmode]
            /\ pc' = [pc EXCEPT ![c] = "admitted"]
            /\ UNCHANGED answer
    /\ UNCHANGED <<pmode, chan, want, made, acc, ceil, crashes, retries, moves>>

\* Creation: the first one saves the thread at the chosen access; a replay
\* with the same arguments answers it (another access under the request is
\* refused as request_conflict, since the access is in the creation's digest).
Create(c) ==
    /\ pc[c] = "admitted"
    /\ IF made
       THEN UNCHANGED <<made, acc, ceil>>
       ELSE /\ made' = TRUE
            /\ acc' = Chosen(c)
            /\ ceil' = readMode[c]
    /\ answer' = [answer EXCEPT ![c] = "made"]
    /\ pc' = [pc EXCEPT ![c] = "done"]
    /\ UNCHANGED <<pmode, chan, want, readMode, crashes, retries, moves>>

Crash ==
    /\ crashes < MaxCrashes
    /\ \E c \in Calls : pc[c] = "admitted"
    /\ crashes' = crashes + 1
    /\ pc' = [c \in Calls |-> IF pc[c] = "admitted" THEN "dead" ELSE pc[c]]
    /\ UNCHANGED <<pmode, chan, want, readMode, made, acc, ceil, answer, retries, moves>>

\* The first call is the one retried; the second runs beside it.
Retry(c) ==
    /\ c = 1 /\ retries[c] < MaxRetries /\ pc[c] = "dead"
    /\ retries' = [retries EXCEPT ![c] = @ + 1]
    /\ pc' = [pc EXCEPT ![c] = "idle"]
    /\ answer' = [answer EXCEPT ![c] = "none"]
    /\ UNCHANGED <<pmode, chan, want, readMode, made, acc, ceil, crashes, moves>>

\* A refusal is answered only while the request has no thread.
Refuse(c) == pc'[c] = "done" /\ answer'[c] = "accessRefused" /\ pc[c] = "idle"

Next ==
    /\ \/ Move \/ Crash
       \/ \E c \in Calls : Admit(c) \/ Create(c) \/ Retry(c)
    /\ lie' = (lie \/ \E c \in Calls : Refuse(c) /\ made)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ pmode \in Modes /\ chan \in BOOLEAN /\ want \in Modes \cup {NoAccess}
    /\ pc \in [Calls -> Pcs] /\ readMode \in [Calls -> Modes]
    /\ made \in BOOLEAN /\ acc \in Modes /\ ceil \in Modes
    /\ answer \in [Calls -> Answers]

\* A thread never starts above the calling chat's access as its creating
\* call read it.
NeverAboveTheCaller == made => acc <= ceil

\* Without an asked access a thread starts as it always has.
DefaultAccessUnchanged == (made /\ want = NoAccess /\ ~chan) => acc = Ask

\* An asked access is the access the thread starts at.
AskedAccessKept == (made /\ want # NoAccess) => acc = want

\* A call refused for access leaves its request without a thread.
RefusalMeansNoThread == ~lie
====
