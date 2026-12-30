---------------- MODULE MessageEdit ----------------
EXTENDS Naturals
CONSTANTS None, MaxVersion
VARIABLES view, seen, edit, flight, told, mine, pressed
vars == <<view, seen, edit, flight, told, mine, pressed>>

Drafts == {"first", "second"}
Texts == Drafts \cup {"mine", "other"}

Unpressed == [edit |-> FALSE, taken |-> FALSE]
Text(v) == IF v.words = None THEN v.draft ELSE v.words
Shown == IF edit = None THEN Text(seen) ELSE edit

Init ==
  /\ view = [draft |-> "first", version |-> 1, status |-> "open", words |-> None]
  /\ seen = view
  /\ edit = None
  /\ flight = None
  /\ told = None
  /\ mine = "none"
  /\ pressed = Unpressed

Type ==
  /\ seen.status = "open" /\ flight = None
  /\ edit' = "mine"
  /\ mine' = "typed"
  /\ pressed' = Unpressed
  /\ UNCHANGED <<view, seen, flight, told>>

TakeTheirs ==
  /\ edit # None /\ flight = None
  /\ edit' = None /\ mine' = "none"
  /\ pressed' = Unpressed
  /\ UNCHANGED <<view, seen, flight, told>>

Press ==
  /\ seen.status = "open" /\ flight = None
  /\ pressed' = [pressed EXCEPT !.edit = edit # None]
  /\ flight' = [version |-> seen.version,
                words |-> IF Shown = seen.draft THEN None ELSE Shown,
                shown |-> Shown,
                answer |-> "waiting"]
  /\ UNCHANGED <<view, seen, edit, told, mine>>

Decide ==
  /\ flight # None /\ flight.answer = "waiting"
  /\ IF view.status = "open" /\ view.version = flight.version
     THEN /\ view' = [view EXCEPT !.status = "answered", !.words = flight.words]
          /\ told' = flight.shown
          /\ flight' = [flight EXCEPT !.answer = "taken"]
          /\ pressed' = [pressed EXCEPT !.taken = pressed.edit]
     ELSE /\ flight' = [flight EXCEPT !.answer = "refused"]
          /\ UNCHANGED <<view, told, pressed>>
  /\ UNCHANGED <<seen, edit, mine>>

Learn ==
  /\ flight # None /\ flight.answer # "waiting"
  /\ LET taken == flight.answer = "taken"
     IN /\ edit' = IF taken THEN None ELSE edit
        /\ mine' = IF taken THEN "sent" ELSE mine
        /\ pressed' = IF taken THEN Unpressed ELSE pressed
  /\ flight' = None
  /\ UNCHANGED <<view, seen, told>>

LoseAnswer ==
  /\ flight # None /\ flight.answer # "waiting"
  /\ flight' = None
  /\ UNCHANGED <<view, seen, edit, told, mine, pressed>>

Follow ==
  LET settled == view.status = "ended"
                 \/ (edit # None /\ edit = Text(view))
  IN /\ seen # view
     /\ seen' = view
     /\ edit' = IF settled \/ pressed.taken THEN None ELSE edit
     /\ mine' = IF pressed.taken THEN "sent"
                ELSE IF settled /\ mine = "typed" THEN "none" ELSE mine
     /\ pressed' = IF settled \/ pressed.taken THEN Unpressed ELSE pressed
     /\ UNCHANGED <<view, flight, told>>

OtherWindow ==
  /\ view.status = "open"
  /\ view' = [view EXCEPT !.status = "answered", !.words = "other"]
  /\ told' = "other"
  /\ UNCHANGED <<seen, edit, flight, mine, pressed>>

AgentChanges ==
  /\ view.status # "ended" /\ view.draft = "first" /\ view.version < MaxVersion
  /\ view' = [draft |-> "second", version |-> view.version + 1,
              status |-> "open", words |-> None]
  /\ told' = None
  /\ UNCHANGED <<seen, edit, flight, mine, pressed>>

TurnEnds ==
  /\ view.status = "answered" /\ view.version < MaxVersion
  /\ view' = [view EXCEPT !.version = @ + 1, !.status = "open"]
  /\ UNCHANGED <<seen, edit, flight, told, mine, pressed>>

AgentEnds ==
  /\ view.status # "ended"
  /\ view' = [view EXCEPT !.status = "ended"]
  /\ UNCHANGED <<seen, edit, flight, told, mine, pressed>>

Next ==
  \/ Type \/ TakeTheirs \/ Press \/ Decide \/ Learn \/ LoseAnswer \/ Follow
  \/ OtherWindow \/ AgentChanges \/ TurnEnds \/ AgentEnds

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ view.draft \in Drafts /\ view.version \in 1..MaxVersion
  /\ view.status \in {"open", "answered", "ended"}
  /\ view.words \in Texts \cup {None}
  /\ edit = None \/ edit \in Texts
  /\ mine \in {"none", "typed", "sent"}
  /\ pressed \in [edit : BOOLEAN, taken : BOOLEAN]

SentIsWhatWasShown ==
  told # None => Text(view) = told

TypingIsKept == mine = "typed" => edit # None
SentWordsDoNotReturn ==
  /\ mine = "sent" => edit = None
  /\ seen = view => ~pressed.taken
================================================================
