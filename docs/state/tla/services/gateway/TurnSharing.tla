---------------------------- MODULE TurnSharing ----------------------------
Chats == {"a", "b"}
Other(c) == IF c = "a" THEN "b" ELSE "a"

VARIABLES phase, placed, marked, met, strange, own, stopped
vars == <<phase, placed, marked, met, strange, own, stopped>>

Init ==
  /\ phase = [c \in Chats |-> "idle"]
  /\ placed = [c \in Chats |-> FALSE]
  /\ marked = [c \in Chats |-> FALSE]
  /\ met = [c \in Chats |-> FALSE]
  /\ strange = [c \in Chats |-> FALSE]
  /\ own = [c \in Chats |-> "unknown"]
  /\ stopped = FALSE

Works(c) == phase[c] \in {"runs", "ends"}
Meets(c) == IF Works(c) /\ Works(Other(c)) /\ placed'[c] /\ placed'[Other(c)]
            THEN [each \in Chats |-> TRUE] ELSE met

Sends(c) ==
  /\ phase[c] = "idle"
  /\ phase' = [phase EXCEPT ![c] = "starts"]
  /\ UNCHANGED <<placed, marked, met, strange, own, stopped>>
Places(c) ==
  /\ phase[c] \in {"starts", "runs", "ends"} /\ ~placed[c]
  /\ placed' = [placed EXCEPT ![c] = TRUE]
  /\ met' = Meets(c)
  /\ UNCHANGED <<phase, marked, strange, own, stopped>>
Marks(c) ==
  /\ placed[c] /\ ~marked[c]
  /\ marked' = [marked EXCEPT ![c] = TRUE]
  /\ UNCHANGED <<phase, placed, met, strange, own, stopped>>
AgentRuns(c) ==
  /\ phase[c] = "starts"
  /\ phase' = [phase EXCEPT ![c] = "runs"]
  /\ met' = IF phase[Other(c)] \in {"runs", "ends"} /\ placed[c] /\ placed[Other(c)]
             THEN [each \in Chats |-> TRUE] ELSE met
  /\ UNCHANGED <<placed, marked, strange, own, stopped>>
AgentWrites(c) ==
  /\ phase[c] = "runs"
  /\ strange' = [strange EXCEPT ![Other(c)] = @ \/ phase[Other(c)] \in {"runs", "ends"}]
  /\ UNCHANGED <<phase, placed, marked, met, own, stopped>>
Ends(c) ==
  /\ phase[c] = "runs"
  /\ phase' = [phase EXCEPT ![c] = "ends"]
  /\ UNCHANGED <<placed, marked, met, strange, own, stopped>>

AllPlaced(c) == ~Works(Other(c)) \/ placed[Other(c)]
Remembers(c) == ~stopped \/ ~marked[Other(c)]
Keeps(c) ==
  /\ phase[c] = "ends" /\ marked[c]
  /\ own' = [own EXCEPT ![c] =
       IF ~met[c] /\ AllPlaced(c) /\ Remembers(c) THEN "all" ELSE "reported"]
  /\ phase' = [phase EXCEPT ![c] = "kept"]
  /\ met' = [met EXCEPT ![Other(c)] = @ \/ ~AllPlaced(c)]
  /\ UNCHANGED <<placed, marked, strange, stopped>>

NessaStops ==
  /\ ~stopped /\ stopped' = TRUE
  /\ \A c \in Chats : Works(c) => marked[c]
  /\ met' = [c \in Chats |-> FALSE]
  /\ UNCHANGED <<phase, placed, marked, strange, own>>

Next ==
  \/ \E c \in Chats : Sends(c) \/ Places(c) \/ Marks(c) \/ AgentRuns(c) \/ AgentWrites(c)
                     \/ Ends(c) \/ Keeps(c)
  \/ NessaStops
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in [Chats -> {"idle", "starts", "runs", "ends", "kept"}]
  /\ own \in [Chats -> {"unknown", "all", "reported"}]
NothingOfOthers == \A c \in Chats : own[c] = "all" => ~strange[c]
AloneIsAlone ==
  \A c \in Chats : own[c] = "reported" => phase[Other(c)] # "idle"
=============================================================================
