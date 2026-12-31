---------------------------- MODULE ThreadPlaces ----------------------------
EXTENDS Naturals

Chats == {"lead", "task", "helper"}
Project == "project"
StartedBy == [lead |-> Project, task |-> "lead", helper |-> "task"]

VARIABLES on, open, has, stands, works, leftOut, given
vars == <<on, open, has, stands, works, leftOut, given>>

RECURSIVE Found(_)
Found(chat) ==
  IF chat = Project THEN Project
  ELSE IF has[chat] THEN chat ELSE Found(StartedBy[chat])

Init ==
  /\ on \in BOOLEAN /\ open = [place \in Chats \cup {Project} |-> FALSE]
  /\ has = [chat \in Chats |-> FALSE]
  /\ stands = [chat \in Chats |-> "none"]
  /\ works = [chat \in Chats |-> "nowhere"]
  /\ leftOut = FALSE /\ given = FALSE

IsThere(chat) == IF chat = Project THEN TRUE ELSE stands[chat] = "open"
Begins(chat) == Found(StartedBy[chat])
Makes(chat) ==
  /\ stands[chat] = "none" /\ IsThere(StartedBy[chat])
  /\ chat # "lead" /\ on /\ ~open[Begins(chat)]
  /\ leftOut' = (leftOut \/ open[Begins(chat)])
  /\ given' = (given \/ ~on)
  /\ stands' = [stands EXCEPT ![chat] = "making"]
  /\ has' = [has EXCEPT ![chat] = TRUE]
  /\ UNCHANGED <<on, open, works>>
OpensInItsOwn(chat) ==
  /\ stands[chat] = "making" /\ IsThere(StartedBy[chat])
  /\ stands' = [stands EXCEPT ![chat] = "open"]
  /\ works' = [works EXCEPT ![chat] = chat]
  /\ UNCHANGED <<on, open, has, leftOut, given>>
Refuses(chat) ==
  /\ stands[chat] = "making"
  /\ stands' = [stands EXCEPT ![chat] = "none"]
  /\ has' = [has EXCEPT ![chat] = FALSE]
  /\ UNCHANGED <<on, open, works, leftOut, given>>
StartsBeside(chat) ==
  /\ stands[chat] = "none" /\ IsThere(StartedBy[chat])
  /\ stands' = [stands EXCEPT ![chat] = "open"]
  /\ works' = [works EXCEPT ![chat] = Begins(chat)]
  /\ UNCHANGED <<on, open, has, leftOut, given>>

Edits(chat) ==
  /\ stands[chat] = "open"
  /\ open' = [open EXCEPT ![works[chat]] = ~open[works[chat]]]
  /\ UNCHANGED <<on, has, stands, works, leftOut, given>>
Switch ==
  /\ on' = ~on
  /\ UNCHANGED <<open, has, stands, works, leftOut, given>>
Ends(chat) ==
  /\ stands[chat] = "open"
  /\ \A other \in Chats : StartedBy[other] = chat => stands[other] # "open"
  /\ stands' = [stands EXCEPT ![chat] = "gone"]
  /\ UNCHANGED <<on, open, has, works, leftOut, given>>
Clears(chat) ==
  /\ has[chat] /\ stands[chat] = "gone" /\ ~open[chat]
  /\ has' = [has EXCEPT ![chat] = FALSE]
  /\ UNCHANGED <<on, open, stands, works, leftOut, given>>

Next ==
  \/ Switch
  \/ \E chat \in Chats :
       \/ Makes(chat) \/ OpensInItsOwn(chat) \/ Refuses(chat)
       \/ StartsBeside(chat) \/ Edits(chat) \/ Ends(chat) \/ Clears(chat)
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ on \in BOOLEAN /\ open \in [Chats \cup {Project} -> BOOLEAN]
  /\ has \in [Chats -> BOOLEAN]
  /\ stands \in [Chats -> {"none", "making", "open", "gone"}]
  /\ works \in [Chats -> Chats \cup {Project, "nowhere"}]
  /\ leftOut \in BOOLEAN /\ given \in BOOLEAN
FoundWhereItWorks == \A chat \in Chats : stands[chat] = "open" => Found(chat) = works[chat]
ItsFolderIsThere ==
  \A chat \in Chats : stands[chat] = "open" => works[chat] = Project \/ has[works[chat]]
NothingLeftOut == ~leftOut
OnlyWhenWanted == ~given
NoWorkIsCleared == \A chat \in Chats : open[chat] => has[chat]
NothingStaysBehind == \A chat \in Chats : has[chat] => stands[chat] # "none"
AlwaysStarts ==
  \A chat \in Chats :
    stands[chat] = "none" /\ IsThere(StartedBy[chat]) => ENABLED (Makes(chat) \/ StartsBeside(chat))
=============================================================================
