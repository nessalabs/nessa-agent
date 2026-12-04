---- MODULE ListFirstRows ----
\* The window's chat list from its first frame. The gateway replays the
\* list in frames, one row each here: the first replaces, the last completes.
\* Later passes are one complete frame with what changed. The client folds
\* frames into held. Until its first complete frame the window shows every
\* row a frame named, so the first rows appear with the first frame; after
\* it, the window shows held only on complete frames, so a later replay
\* never empties the list. The workspace index answers on the first frame
\* only on the first load; a resync index waits for a complete list, because
\* a resync takes out every session its index does not name.
EXTENDS Naturals, Sequences, FiniteSets
CONSTANTS Rows, MaxWrites, MaxChan

VARIABLES listed, writes, sent, phase, queue, chan,
          pending, inReplay, held, screen, everComplete, applied,
          opened, partialResync
vars == <<listed, writes, sent, phase, queue, chan, pending, inReplay, held,
          screen, everComplete, applied, opened, partialResync>>

Frame(replace, complete, rows, removed) ==
  [replace |-> replace, complete |-> complete, rows |-> rows, removed |-> removed]

Init == /\ listed \in SUBSET Rows /\ writes = 0
        /\ sent = {} /\ phase = "replay" /\ queue = {}
        /\ chan = <<>>
        /\ pending = {} /\ inReplay = FALSE /\ held = {}
        /\ screen = {} /\ everComplete = FALSE /\ applied = FALSE
        /\ opened = FALSE /\ partialResync = FALSE

Client == <<pending, inReplay, held, screen, everComplete, applied, opened,
            partialResync>>

Write == /\ writes < MaxWrites
         /\ \E r \in Rows: listed' = IF r \in listed THEN listed \ {r} ELSE listed \cup {r}
         /\ writes' = writes + 1
         /\ UNCHANGED <<sent, phase, queue, chan>> /\ UNCHANGED Client

StartReplay == /\ phase = "replay" /\ queue = {} /\ Len(chan) < MaxChan
               /\ IF listed = {}
                    THEN /\ chan' = Append(chan, Frame(TRUE, TRUE, {}, {}))
                         /\ phase' = "follow" /\ queue' = {}
                    ELSE \E r \in listed:
                           /\ chan' = Append(chan, Frame(TRUE, listed = {r}, {r}, {}))
                           /\ queue' = listed \ {r}
                           /\ phase' = IF listed = {r} THEN "follow" ELSE "rest"
               /\ sent' = listed
               /\ UNCHANGED <<listed, writes>> /\ UNCHANGED Client

ReplayRest == /\ phase = "rest" /\ Len(chan) < MaxChan
              /\ \E r \in queue:
                   /\ chan' = Append(chan, Frame(FALSE, queue = {r}, {r}, {}))
                   /\ queue' = queue \ {r}
                   /\ phase' = IF queue = {r} THEN "follow" ELSE "rest"
              /\ UNCHANGED <<listed, writes, sent>> /\ UNCHANGED Client

Delta == /\ phase = "follow" /\ sent # listed /\ Len(chan) < MaxChan
         /\ chan' = Append(chan, Frame(FALSE, TRUE, listed \ sent, sent \ listed))
         /\ sent' = listed
         /\ UNCHANGED <<listed, writes, phase, queue>> /\ UNCHANGED Client

Restart == /\ phase = "follow"
           /\ phase' = "replay" /\ queue' = {} /\ chan' = <<>>
           /\ UNCHANGED <<listed, writes, sent>>
           /\ applied' = IF everComplete THEN FALSE ELSE applied
           /\ UNCHANGED <<pending, inReplay, held, screen, everComplete, opened,
                          partialResync>>

Deliver == /\ chan # <<>>
           /\ LET f == Head(chan)
                  base == IF f.replace THEN {} ELSE IF inReplay THEN pending ELSE held
                  next == (base \cup f.rows) \ f.removed
              IN /\ IF f.complete
                      THEN /\ held' = next /\ pending' = {} /\ inReplay' = FALSE
                           /\ screen' = next /\ everComplete' = TRUE
                           /\ applied' = TRUE
                      ELSE /\ pending' = next /\ inReplay' = TRUE
                           /\ UNCHANGED held
                           /\ screen' = IF everComplete THEN screen
                                        ELSE (screen \cup f.rows) \ f.removed
                           /\ UNCHANGED everComplete
                           /\ applied' = IF everComplete THEN applied ELSE TRUE
           /\ chan' = Tail(chan)
           /\ UNCHANGED <<listed, writes, sent, phase, queue, opened, partialResync>>

Index == /\ applied
         /\ opened => (everComplete /\ ~inReplay)
         /\ opened' = TRUE
         /\ partialResync' = (partialResync \/ (opened /\ inReplay))
         /\ UNCHANGED <<listed, writes, sent, phase, queue, chan, pending, inReplay,
                        held, screen, everComplete, applied>>

Next == Write \/ StartReplay \/ ReplayRest \/ Delta \/ Restart \/ Deliver \/ Index
Spec == Init /\ [][Next]_vars

TypeOK == /\ phase \in {"replay", "rest", "follow"}
          /\ screen \subseteq Rows /\ held \subseteq Rows

Quiet == chan = <<>> /\ phase = "follow" /\ sent = listed /\ ~inReplay
Converges == Quiet => screen = listed

ResyncWhole == ~partialResync

ShownWhole == everComplete => screen = held
====
