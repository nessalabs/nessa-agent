---------------- MODULE AgentSend ----------------
EXTENDS Naturals
\* One message from send or steer to what the agent got of it, and what the
\* caller was told, by the call itself or by the turn's result. `effects` counts the times the agent was given the words,
\* under this id or a fresh one. A caller sends the words again under a fresh
\* id only after an answer that says nothing happened. `steering` never changes:
\* it is whether the message was sent with steer, into a running turn, or send.
VARIABLES steering, call, record, place, effects, fresh, down
vars == <<steering, call, record, place, effects, fresh, down>>
Init ==
  /\ call = "Waiting" /\ record = "No" /\ place = "None" /\ effects = 0
  /\ fresh = FALSE /\ down = FALSE /\ steering \in BOOLEAN

First == IF steering THEN "Offering" ELSE "Queued"
Answered(word) == IF call = "Waiting" THEN word ELSE call
Arriving == call \in {"Waiting", "Gone"} /\ record = "No" /\ place = "None" /\ ~down
Refuse ==
  /\ Arriving /\ call' = Answered("No") /\ place' = "Refused"
  /\ UNCHANGED <<record, effects, fresh, down>>
SaveOk ==
  /\ Arriving /\ record' = "Saved" /\ place' = First
  /\ call' = IF steering THEN call ELSE Answered("Ok")
  /\ UNCHANGED <<effects, fresh, down>>
SaveRefused ==
  /\ Arriving /\ call' = Answered("No") /\ place' = "Refused"
  /\ UNCHANGED <<record, effects, fresh, down>>
SaveUnanswered ==
  /\ Arriving /\ call' = Answered("Unknown")
  /\ \/ record' = "Saved" /\ place' = "Owed"
     \/ record' = "No" /\ place' = "Refused"
  /\ UNCHANGED <<effects, fresh, down>>

Offered == place = "Offering" /\ ~down
AgentTakes ==
  /\ Offered /\ effects' = effects + 1 /\ place' = "Joined" /\ call' = Answered("Ok")
  /\ UNCHANGED <<record, fresh, down>>
AgentDeclines ==
  /\ Offered /\ place' = "Queued" /\ call' = Answered("Ok")
  /\ UNCHANGED <<record, effects, fresh, down>>
NotHandedOver ==
  /\ Offered /\ place' = "Ended" /\ call' = Answered("No")
  /\ UNCHANGED <<record, effects, fresh, down>>
AgentSilent ==
  /\ Offered /\ effects' \in {effects, effects + 1} /\ place' = "Ended"
  /\ call' = Answered("Unknown")
  /\ UNCHANGED <<record, fresh, down>>
Run ==
  /\ place = "Queued" /\ ~down /\ effects' = effects + 1 /\ place' = "Ended"
  /\ UNCHANGED <<call, record, fresh, down>>

\* A message that waits is cut: by a close, or because the turn ahead of it or the
\* start failed. A close for restart and a failure worth retrying leave it owed.
CutWaiting(owed) ==
  /\ place = "Queued" /\ ~down /\ down' = TRUE
  /\ place' = IF owed THEN "Owed" ELSE "Ended"
  /\ call' = IF call = "Gone" THEN call ELSE IF owed THEN "Unknown" ELSE "No"
  /\ UNCHANGED <<record, effects, fresh>>
CallerLeaves ==
  /\ call = "Waiting" /\ call' = "Gone" /\ UNCHANGED <<record, place, effects, fresh, down>>
GoesDown ==
  /\ ~down /\ down' = TRUE
  /\ call' = IF call = "Waiting" THEN "Gone" ELSE call
  /\ \/ place = "Offering" /\ place' = "Ended" /\ effects' \in {effects, effects + 1}
     \/ place = "Queued" /\ place' = "Owed" /\ UNCHANGED effects
     \/ place \notin {"Offering", "Queued"} /\ UNCHANGED <<place, effects>>
  /\ UNCHANGED <<record, fresh>>
ComesBack ==
  /\ down /\ down' = FALSE
  /\ place' = IF place = "Owed" THEN "Queued" ELSE place
  /\ UNCHANGED <<call, record, effects, fresh>>

SameIdAgain ==
  /\ call \in {"Unknown", "Gone"} /\ ~down
  /\ \/ /\ record = "Saved"
        /\ call' = IF place \in {"Queued", "Joined"} THEN "Ok" ELSE call
        /\ UNCHANGED <<record, place>>
     \/ /\ record = "No" /\ place = "Refused" /\ record' = "Saved" /\ place' = First
        /\ call' = IF steering THEN "Waiting" ELSE "Ok"
  /\ UNCHANGED <<effects, fresh, down>>
\* The same id with another sender, mode or facts. The id is taken, and the words
\* saved under it may have reached the agent.
SameIdOtherwise ==
  /\ call \in {"Unknown", "Gone"} /\ ~down /\ record = "Saved" /\ call' = "Unknown"
  /\ UNCHANGED <<record, place, effects, fresh, down>>
FreshId ==
  /\ call = "No" /\ ~fresh /\ ~down /\ fresh' = TRUE /\ effects' = effects + 1
  /\ UNCHANGED <<call, record, place, down>>

Next ==
  \/ Refuse \/ SaveOk \/ SaveRefused \/ SaveUnanswered \/ AgentTakes \/ AgentDeclines
  \/ NotHandedOver \/ AgentSilent \/ Run \/ CutWaiting(TRUE) \/ CutWaiting(FALSE) \/ CallerLeaves \/ GoesDown \/ ComesBack
  \/ SameIdAgain \/ SameIdOtherwise \/ FreshId
Spec == Init /\ [][Next /\ UNCHANGED steering]_vars

TypeOK ==
  /\ steering \in BOOLEAN
  /\ call \in {"Waiting", "Gone", "Ok", "No", "Unknown"} /\ record \in {"No", "Saved"}
  /\ place \in {"None", "Refused", "Offering", "Queued", "Joined", "Owed", "Ended"}
  /\ effects \in 0..2 /\ fresh \in BOOLEAN /\ down \in BOOLEAN
GivenOnce == effects <= 1
NoMeansNever == call = "No" => place \in {"Refused", "Ended"} /\ (~fresh => effects = 0)
OkMeansKept == call = "Ok" => record = "Saved"
TakenIsSaved == ~fresh /\ effects > 0 => record = "Saved"
=============================================================================
