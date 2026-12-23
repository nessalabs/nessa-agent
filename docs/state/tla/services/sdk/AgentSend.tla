---------------- MODULE AgentSend ----------------
EXTENDS Naturals
\* One message from send or steer to what the agent got of it, and what the
\* caller was told, by the call itself or by the turn's result. `had` is whether
\* the agent may have been given the words under this id, in the first turn or in
\* one that resumed it. `effects` counts the givings that recovery did not repeat
\* on purpose, under this id or a fresh one. A caller sends the words again under
\* a fresh id only after an answer that says nothing happened. `steering` never
\* changes: it is whether the message was sent with steer, into a running turn.
VARIABLES steering, call, record, place, effects, had, fresh, down
vars == <<steering, call, record, place, effects, had, fresh, down>>
Init ==
  /\ call = "Waiting" /\ record = "No" /\ place = "None" /\ effects = 0
  /\ had = FALSE /\ fresh = FALSE /\ down = FALSE /\ steering \in BOOLEAN

First == IF steering THEN "Offering" ELSE "Queued"
Answered(word) == IF call = "Waiting" THEN word ELSE call
Learn(word) == IF call = "Gone" THEN call ELSE word
\* The one place that says what became of the words, from the whole saved chain.
Fate(given, owed, kept) == IF ~given /\ ~owed /\ kept THEN "No" ELSE "Unknown"

Arriving == call \in {"Waiting", "Gone"} /\ record = "No" /\ place = "None" /\ ~down
Refuse ==
  /\ Arriving /\ call' = Answered("No") /\ place' = "Refused"
  /\ UNCHANGED <<record, effects, had, fresh, down>>
SaveOk ==
  /\ Arriving /\ record' = "Saved" /\ place' = First
  /\ call' = IF steering THEN call ELSE Answered("Ok")
  /\ UNCHANGED <<effects, had, fresh, down>>
SaveUnanswered ==
  /\ Arriving /\ call' = Answered("Unknown")
  /\ \/ record' = "Saved" /\ place' = "Owed"
     \/ record' = "No" /\ place' = "Refused"
  /\ UNCHANGED <<effects, had, fresh, down>>

Offered == place = "Offering" /\ ~down
AgentTakes ==
  /\ Offered /\ effects' = effects + 1 /\ had' = TRUE /\ place' = "Joined"
  /\ call' = Answered("Ok") /\ UNCHANGED <<record, fresh, down>>
AgentDeclines ==
  /\ Offered /\ place' = "Queued" /\ call' = Answered("Ok")
  /\ UNCHANGED <<record, effects, had, fresh, down>>
NotHandedOver ==
  /\ Offered /\ place' = "Ended" /\ call' = Answered("No")
  /\ UNCHANGED <<record, effects, had, fresh, down>>
AgentSilent ==
  /\ Offered /\ had' \in BOOLEAN /\ place' = "Ended"
  /\ effects' = IF had' THEN effects + 1 ELSE effects
  /\ call' = Answered("Unknown") /\ UNCHANGED <<record, fresh, down>>
Run ==
  /\ place = "Queued" /\ ~down /\ place' = "Running" /\ had' = TRUE
  /\ effects' = IF had THEN effects ELSE effects + 1
  /\ UNCHANGED <<call, record, fresh, down>>
Finish ==
  /\ place = "Running" /\ ~down /\ place' = "Ended"
  /\ UNCHANGED <<call, record, effects, had, fresh, down>>
\* A turn is cut: by a close, or because it, the turn ahead of it or the start
\* failed. A close for restart and a failure worth retrying leave it owed. The
\* ending and the result are saved apart. With either lost, recovery may find it
\* owed; the code finds fewer of these than the model does.
EverySaved(ending, result) == ending /\ result
Cut(owed, ending, result) ==
  /\ place \in {"Queued", "Running"} /\ ~down /\ down' = TRUE
  /\ place' = IF owed \/ ~ending \/ ~result THEN "Owed" ELSE "Ended"
  /\ call' = Learn(Fate(had, owed, EverySaved(ending, result)))
  /\ UNCHANGED <<record, effects, had, fresh>>

CallerLeaves ==
  /\ call = "Waiting" /\ call' = "Gone"
  /\ UNCHANGED <<record, place, effects, had, fresh, down>>
GoesDown ==
  /\ ~down /\ down' = TRUE
  /\ call' = IF call = "Waiting" THEN "Gone" ELSE call
  /\ \/ /\ place = "Offering" /\ place' = "Ended" /\ had' \in BOOLEAN
        /\ effects' = IF had' THEN effects + 1 ELSE effects
     \/ /\ place \in {"Queued", "Running"} /\ place' = "Owed"
        /\ UNCHANGED <<effects, had>>
     \/ /\ place \notin {"Offering", "Queued", "Running"}
        /\ UNCHANGED <<place, effects, had>>
  /\ UNCHANGED <<record, fresh>>
ComesBack ==
  /\ down /\ down' = FALSE
  /\ UNCHANGED <<call, record, place, effects, had, fresh>>
Resume ==
  /\ place = "Owed" /\ ~down /\ place' = "Queued"
  /\ UNCHANGED <<call, record, effects, had, fresh, down>>
Decline ==
  /\ place = "Owed" /\ ~down /\ place' = "Ended"
  /\ call' = IF call = "Unknown" THEN Fate(had, FALSE, TRUE) ELSE call
  /\ UNCHANGED <<record, effects, had, fresh, down>>

SameIdAgain ==
  /\ call \in {"Unknown", "Gone"} /\ ~down
  /\ \/ /\ record = "Saved"
        /\ call' = IF place \in {"Queued", "Running", "Joined"} THEN "Ok"
                   ELSE Fate(had, place = "Owed", ~steering)
        /\ UNCHANGED <<record, place>>
     \/ /\ record = "No" /\ place = "Refused" /\ record' = "Saved" /\ place' = First
        /\ call' = IF steering THEN "Waiting" ELSE "Ok"
  /\ UNCHANGED <<effects, had, fresh, down>>
\* The same id with another sender, mode or facts. The id is taken, and the words
\* saved under it may have reached the agent.
SameIdOtherwise ==
  /\ call \in {"Unknown", "Gone"} /\ ~down /\ record = "Saved" /\ call' = "Unknown"
  /\ UNCHANGED <<record, place, effects, had, fresh, down>>
FreshId ==
  /\ call = "No" /\ ~fresh /\ ~down /\ fresh' = TRUE /\ effects' = effects + 1
  /\ UNCHANGED <<call, record, place, had, down>>

Next ==
  \/ Refuse \/ SaveOk \/ SaveUnanswered \/ AgentTakes \/ AgentDeclines \/ NotHandedOver
  \/ AgentSilent \/ Run \/ Finish \/ (\E o, e, r \in BOOLEAN : Cut(o, e, r))
  \/ CallerLeaves \/ GoesDown \/ ComesBack \/ Resume \/ Decline
  \/ SameIdAgain \/ SameIdOtherwise \/ FreshId
Spec == Init /\ [][Next /\ UNCHANGED steering]_vars

TypeOK ==
  /\ steering \in BOOLEAN /\ had \in BOOLEAN /\ fresh \in BOOLEAN /\ down \in BOOLEAN
  /\ call \in {"Waiting", "Gone", "Ok", "No", "Unknown"} /\ record \in {"No", "Saved"}
  /\ place \in {"None", "Refused", "Offering", "Queued", "Running", "Joined", "Owed", "Ended"}
  /\ effects \in 0..2
GivenOnce == effects <= 1
NoMeansNever == call = "No" => place \in {"Refused", "Ended"} /\ ~had
OkMeansKept == call = "Ok" => record = "Saved"
TakenIsSaved == had => record = "Saved"
=============================================================================
