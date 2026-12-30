---------------- MODULE OwnCalls ----------------
EXTENDS Naturals
CONSTANTS MaxDue
VARIABLES turn, call, never, due, chain, last

vars == <<turn, call, never, due, chain, last>>

AttendedOnly == TRUE
NeverFirst == TRUE
OnceOnly == TRUE
Witness == TRUE

Starters == {"Owner", "Unattended", "Other"}
Calls == {"Once", "Repeats"}
NoCall == "None"
Nothing == [how |-> "None", turn |-> "None", never |-> FALSE, call |-> NoCall]

Init ==
  /\ turn = "None"
  /\ call = NoCall
  /\ never \in BOOLEAN
  /\ due = 0
  /\ chain = 0
  /\ last = Nothing

OwnerSends ==
  /\ turn = "None"
  /\ turn' = "Owner"
  /\ chain' = 0
  /\ last' = Nothing
  /\ UNCHANGED <<call, never, due>>

OtherSends ==
  /\ turn = "None"
  /\ turn' = "Other"
  /\ last' = Nothing
  /\ UNCHANGED <<call, never, due, chain>>

ComesDue ==
  /\ turn = "None"
  /\ due > 0
  /\ turn' = "Unattended"
  /\ due' = due - 1
  /\ last' = Nothing
  /\ UNCHANGED <<call, never, chain>>

Harmless(kind) ==
  /\ OnceOnly => kind = "Once"
  /\ AttendedOnly => turn = "Owner"

Decides(kind) ==
  IF NeverFirst /\ never THEN "Denied"
  ELSE IF Harmless(kind) THEN "Unasked"
  ELSE IF never THEN "Denied"
  ELSE "Asks"

Asked(kind) ==
  /\ turn # "None"
  /\ call = NoCall
  /\ due < MaxDue
  /\ LET how == Decides(kind) IN
       /\ last' = [how |-> how, turn |-> turn, never |-> never, call |-> kind]
       /\ call' = IF how = "Asks" THEN kind ELSE NoCall
       /\ due' = IF how = "Unasked" THEN due + 1 ELSE due
       /\ chain' = IF how = "Unasked" /\ turn = "Unattended" THEN 1 ELSE chain
  /\ UNCHANGED <<turn, never>>

PersonAllows ==
  /\ call # NoCall
  /\ call' = NoCall
  /\ due' = due + 1
  /\ last' = [how |-> "Allowed", turn |-> turn, never |-> never, call |-> call]
  /\ UNCHANGED <<turn, never, chain>>

NobodyAllows ==
  /\ call # NoCall
  /\ call' = NoCall
  /\ last' = Nothing
  /\ UNCHANGED <<turn, never, due, chain>>

SavesNever ==
  /\ call = NoCall
  /\ never' = ~never
  /\ last' = Nothing
  /\ UNCHANGED <<turn, call, due, chain>>

Ends ==
  /\ turn # "None"
  /\ call = NoCall
  /\ turn' = "None"
  /\ last' = Nothing
  /\ UNCHANGED <<call, never, due, chain>>

Next ==
  \/ OwnerSends \/ OtherSends \/ ComesDue
  \/ \E kind \in Calls : Asked(kind)
  \/ PersonAllows \/ NobodyAllows \/ SavesNever \/ Ends

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ turn \in Starters \cup {"None"}
  /\ call \in Calls \cup {NoCall}
  /\ never \in BOOLEAN
  /\ due \in 0..MaxDue
  /\ chain \in 0..1

UnaskedOnlyWhenAttended == last.how = "Unasked" => last.turn = "Owner" /\ last.call = "Once"
NeverWins == last.how = "Unasked" => ~last.never
NoChainByItself == chain = 0
=============================================================================
