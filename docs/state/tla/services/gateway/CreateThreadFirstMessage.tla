---- MODULE CreateThreadFirstMessage ----
\* One create_thread call makes a thread and sends it its first message,
\* and the retries of that call under the same requestId.
\*
\* Owners, one fact each:
\*  - the SDK's spawn record, keyed by the creation request, owns whether the
\*    request's thread was made (a second creation under the same request
\*    answers the first);
\*  - the thread's command store owns each send request's answer, keyed by
\*    the call's request and a generation, and refuses a different text under
\*    a request it already answered;
\*  - the thread's history owns whether the first message's turn is on record.
\* A send request that was cut off answers the same forever (spent). Only the
\* history says whether its turn is there, so the call reads it before it
\* answers sent or moves to the next generation's request.
\* Two calls under one requestId may run at once, with the same or another
\* text. A gateway restart ends every call in flight, and the agent's turn
\* with it, and keeps what the stores saved. The SDK binds a request's thread
\* to the turn that made it, so a retry from a later turn finds the thread
\* but makes and sends nothing: it reads the history and says whether a
\* first message is there. Whether the thread may start at the asked access is
\* CreateThreadAccess's; it is left out here.
EXTENDS Naturals, Sequences, TLC

VARIABLES text, pc, gen, sub, answer, made, sreq, stext, rec, hist,
          faults, crashes, retries, lie, laterTurn
vars == <<text, pc, gen, sub, answer, made, sreq, stext, rec, hist,
          faults, crashes, retries, lie, laterTurn>>

Calls == {1, 2}
MaxGen == 1
Gens == 0..MaxGen
MaxFaults == 1
MaxCrashes == 1
MaxRetries == 1
Texts == {"m", "x"}
Pcs == {"idle", "made", "answered", "done", "dead"}
Answers == {"none", "sent", "unconfirmed", "conflictSent", "conflictNotSent",
            "notMade", "earlierSent", "earlierNotSent"}
Subs == {"none", "taken", "later", "spent"}

Init ==
    /\ text \in {f \in [Calls -> Texts] : f[1] = "m"}
    /\ pc = [c \in Calls |-> "idle"]
    /\ gen = [c \in Calls |-> 0]
    /\ sub = [c \in Calls |-> "none"]
    /\ answer = [c \in Calls |-> "none"]
    /\ made = FALSE
    /\ sreq = [g \in Gens |-> "new"]
    /\ stext = [g \in Gens |-> "none"]
    /\ rec = [g \in Gens |-> FALSE]
    /\ hist = <<>>
    /\ faults = 0
    /\ crashes = 0
    /\ retries = [c \in Calls |-> 0]
    /\ lie = FALSE
    /\ laterTurn = [c \in Calls |-> FALSE]

SavedAs(t) == \E g \in Gens : rec[g] /\ stext[g] = t

OnRecord == \E g \in Gens : rec[g]

\* Creation under the call's request: a made thread answers the same; a new
\* one is made; or creation is refused before anything is saved. A call from
\* a later turn that finds the thread made answers from the history.
Create(c) ==
    /\ pc[c] = "idle"
    /\ gen' = [gen EXCEPT ![c] = 0]
    /\ IF made /\ laterTurn[c]
       THEN LET out == IF OnRecord THEN "earlierSent" ELSE "earlierNotSent" IN
            /\ answer' = [answer EXCEPT ![c] = out]
            /\ pc' = [pc EXCEPT ![c] = "done"]
            /\ lie' = (lie \/ ((out = "earlierSent") # OnRecord))
            /\ UNCHANGED <<made, faults, laterTurn>>
       ELSE /\ UNCHANGED lie
            /\ IF made
               THEN /\ pc' = [pc EXCEPT ![c] = "made"]
                    /\ UNCHANGED <<answer, made, faults, laterTurn>>
               ELSE \/ /\ made' = TRUE
                       /\ pc' = [pc EXCEPT ![c] = "made"]
                       /\ UNCHANGED <<answer, faults, laterTurn>>
                    \/ /\ faults < MaxFaults /\ faults' = faults + 1
                       /\ answer' = [answer EXCEPT ![c] = "notMade"]
                       /\ pc' = [pc EXCEPT ![c] = "done"]
                       /\ UNCHANGED made
    /\ UNCHANGED <<text, sub, sreq, stext, rec, hist, crashes, retries, laterTurn>>

\* The first message is sent under the request named by the call's request
\* and its generation. An answered request answers the same, and refuses a
\* different text. A new one is taken; or not settled before anything is saved; or
\* spent with its turn on record; or spent with none.
Submit(c) ==
    /\ pc[c] = "made"
    /\ LET g == gen[c] IN
       IF sreq[g] # "new"
       THEN IF stext[g] # text[c]
            THEN LET out == IF OnRecord THEN "conflictSent" ELSE "conflictNotSent" IN
                 /\ answer' = [answer EXCEPT ![c] = out]
                 /\ pc' = [pc EXCEPT ![c] = "done"]
                 /\ lie' = (lie \/ ((out = "conflictSent") # OnRecord))
                 /\ UNCHANGED <<sub, sreq, stext, rec, hist, faults, laterTurn>>
            ELSE /\ sub' = [sub EXCEPT ![c] = sreq[g]]
                 /\ pc' = [pc EXCEPT ![c] = "answered"]
                 /\ UNCHANGED <<answer, sreq, stext, rec, hist, faults, laterTurn, lie>>
       ELSE /\ pc' = [pc EXCEPT ![c] = "answered"]
            /\ UNCHANGED <<answer, lie>>
            /\ \/ /\ sub' = [sub EXCEPT ![c] = "taken"]
                  /\ sreq' = [sreq EXCEPT ![g] = "taken"]
                  /\ stext' = [stext EXCEPT ![g] = text[c]]
                  /\ rec' = [rec EXCEPT ![g] = TRUE]
                  /\ hist' = Append(hist, "first")
                  /\ UNCHANGED faults
               \/ /\ faults < MaxFaults /\ faults' = faults + 1
                  /\ sub' = [sub EXCEPT ![c] = "later"]
                  /\ UNCHANGED <<sreq, stext, rec, hist, laterTurn>>
               \/ /\ faults < MaxFaults /\ faults' = faults + 1
                  /\ sub' = [sub EXCEPT ![c] = "spent"]
                  /\ sreq' = [sreq EXCEPT ![g] = "spent"]
                  /\ stext' = [stext EXCEPT ![g] = text[c]]
                  /\ rec' = [rec EXCEPT ![g] = TRUE]
                  /\ hist' = Append(hist, "first")
               \/ /\ faults < MaxFaults /\ faults' = faults + 1
                  /\ sub' = [sub EXCEPT ![c] = "spent"]
                  /\ sreq' = [sreq EXCEPT ![g] = "spent"]
                  /\ stext' = [stext EXCEPT ![g] = text[c]]
                  /\ UNCHANGED <<rec, hist, laterTurn>>
    /\ UNCHANGED <<text, gen, made, crashes, retries, laterTurn>>

\* Taken: sent. Not settled: unconfirmed; the answer names the thread and
\* request.
\* Spent: the thread's history decides. A turn on record is sent; none moves
\* the call to the next generation's request, and past the last one the call
\* cannot tell.
Settle(c) ==
    /\ pc[c] = "answered"
    /\ LET g == gen[c]
           out == IF sub[c] = "taken" \/ (sub[c] = "spent" /\ rec[g]) THEN "sent"
                  ELSE IF sub[c] = "later" THEN "unconfirmed"
                  ELSE IF g < MaxGen THEN "walk"
                  ELSE "unconfirmed"
       IN
       IF out = "walk"
       THEN /\ gen' = [gen EXCEPT ![c] = g + 1]
            /\ pc' = [pc EXCEPT ![c] = "made"]
            /\ UNCHANGED <<answer, lie, laterTurn>>
       ELSE /\ answer' = [answer EXCEPT ![c] = out]
            /\ pc' = [pc EXCEPT ![c] = "done"]
            /\ lie' = (lie \/ (out = "sent" /\ ~SavedAs(text[c])))
            /\ UNCHANGED gen
    /\ sub' = [sub EXCEPT ![c] = "none"]
    /\ UNCHANGED <<text, made, sreq, stext, rec, hist, faults, crashes, retries, laterTurn>>

\* A gateway restart ends every call in flight; the stores keep what they saved.
Crash ==
    /\ crashes < MaxCrashes
    /\ \E c \in Calls : pc[c] \in {"made", "answered"}
    /\ crashes' = crashes + 1
    /\ pc' = [c \in Calls |-> IF pc[c] \in {"made", "answered"} THEN "dead" ELSE pc[c]]
    /\ sub' = [c \in Calls |-> "none"]
    /\ UNCHANGED <<text, gen, answer, made, sreq, stext, rec, hist, faults, retries, lie, laterTurn>>

\* The agent calls again with the same arguments after a lost call, from a
\* later turn, or in the same turn after an answer that asks for a retry.
Retry(c) ==
    /\ retries[c] < MaxRetries
    /\ \/ pc[c] = "dead"
       \/ pc[c] = "done" /\ answer[c] \in {"unconfirmed", "notMade"}
    /\ retries' = [retries EXCEPT ![c] = @ + 1]
    /\ pc' = [pc EXCEPT ![c] = "idle"]
    /\ answer' = [answer EXCEPT ![c] = "none"]
    /\ \E next \in BOOLEAN :
         laterTurn' = [laterTurn EXCEPT ![c] = @ \/ pc[c] = "dead" \/ next]
    /\ UNCHANGED <<text, gen, sub, made, sreq, stext, rec, hist, faults, crashes, lie>>

\* The caller learns the thread from a sent answer and messages it again.
CreatorSends(c) ==
    /\ pc[c] = "done" /\ answer[c] = "sent"
    /\ \A i \in 1..Len(hist) : hist[i] # "creator"
    /\ hist' = Append(hist, "creator")
    /\ UNCHANGED <<text, pc, gen, sub, answer, made, sreq, stext, rec, faults, crashes, retries, lie, laterTurn>>

Next ==
    \/ Crash
    \/ \E c \in Calls : Create(c) \/ Submit(c) \/ Settle(c) \/ Retry(c) \/ CreatorSends(c)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ text \in [Calls -> Texts]
    /\ pc \in [Calls -> Pcs] /\ gen \in [Calls -> Gens]
    /\ sub \in [Calls -> Subs] /\ answer \in [Calls -> Answers]
    /\ made \in BOOLEAN
    /\ sreq \in [Gens -> {"new", "taken", "spent"}]
    /\ rec \in [Gens -> BOOLEAN]

Count(e) == Len(SelectSeq(hist, LAMBDA x : x = e))

\* The first message is on record at most once, however calls retry or race.
FirstMessageOnce == Count("first") <= 1

\* Sent means this call's text is on record. Unconfirmed claims nothing: a
\* call racing it under the same request may still send it, and a retry
\* answers from that. A conflict's answer and a later turn's answer say truly
\* whether a first message is on record.
TruthfulAnswer == ~lie

\* No message on record without its thread, and a first message only where
\* a call made or found the thread.
NoMessageWithoutThread == Count("first") > 0 => made

\* The caller's own next message to the thread lands after its first one.
FirstComesBeforeTheCallersNext ==
    \A i \in 1..Len(hist) :
      hist[i] = "creator" => \E j \in 1..(i - 1) : hist[j] = "first"
====
