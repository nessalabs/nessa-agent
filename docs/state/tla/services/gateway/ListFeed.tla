---- MODULE ListFeed ----
\* One list subscription as a change feed. The store gives every row a
\* change revision from one counter per catalogue; a store reset starts a
\* new incarnation with the counter at zero. The feed starts with a replay
\* whose frame names every listed row and replaces what the client holds.
\* After that it sends only the rows whose revision is past the boundary it
\* delivered through: listed ones as they are, the rest as removals. A pass
\* reads the changes page by page in revision order up to the head its
\* first page saw, while the store keeps writing: a row written again during
\* the walk moves past that head and is left to the next pass, and the head
\* the walk was bounded by is the boundary it delivers. A new
\* incarnation is read whole and sent as the difference; a subscription
\* that ends replays again.
\* Live facts (whether a row's turn runs) move no revision; the feed's
\* property tests cover them.
EXTENDS Naturals, Sequences
CONSTANTS Rows, MaxRev, MaxChan

\* A row's content is the incarnation and revision it was written at.
None == <<9, 9>>
Skip == <<8, 8>>

\* rev: each row's change revision (0: never written in this incarnation).
\* shown: the row belongs in the list (written, not deleted or archived away).
\* inc: the store's incarnation.
\* fInc, through: the incarnation and boundary the feed delivered through.
\* phase: "replay" until a replace is sent, "follow" after.
\* reading, page, bound, upto: a pass that is walking and has not yet sent,
\* what it says of each row (Skip: nothing), how far it has read, and the
\* head its first page saw.
\* chan: frames on their way, in order. held: what the client shows.
VARIABLES rev, shown, inc, fInc, through, phase, reading, page, bound,
          upto, chan, held
vars == <<rev, shown, inc, fInc, through, phase, reading, page, bound,
          upto, chan, held>>

Top == IF \E r \in Rows: rev[r] > 0
          THEN CHOOSE m \in {rev[r]: r \in Rows}: \A r \in Rows: rev[r] <= m
          ELSE 0

\* What the client should show for a row.
Shows(r) == IF shown[r] THEN <<inc, rev[r]>> ELSE None
Idle == [r \in Rows |-> Skip]

Init == /\ rev = [r \in Rows |-> 0] /\ shown = [r \in Rows |-> FALSE]
        /\ inc = 0 /\ fInc = 0 /\ through = 0
        /\ phase = "replay" /\ reading = FALSE /\ page = Idle /\ bound = 0 /\ upto = 0
        /\ chan = <<>> /\ held = [r \in Rows |-> None]

Store == <<rev, shown, inc>>
Feed == <<fInc, through, phase, reading, page, bound, upto>>

\* A summary write, an archive, a delete or a create: the next revision.
Write == /\ Top < MaxRev
         /\ \E r \in Rows, s \in BOOLEAN:
              /\ rev' = [rev EXCEPT ![r] = Top + 1] /\ shown' = [shown EXCEPT ![r] = s]
         /\ UNCHANGED inc /\ UNCHANGED Feed /\ UNCHANGED <<chan, held>>

\* The store is reset: everything gone, a new incarnation.
Reset == /\ inc = 0
         /\ inc' = 1 /\ rev' = [r \in Rows |-> 0] /\ shown' = [r \in Rows |-> FALSE]
         /\ UNCHANGED Feed /\ UNCHANGED <<chan, held>>

\* A pass reads. A replay names every listed row. A pass after a new
\* incarnation reads every row and names each, a removal when it is not
\* listed, so the client is told the difference without a replace. A delta
\* names each row past the boundary delivered, a removal when it is not
\* listed. The walk starts past the boundary delivered, or from the start
\* when the pass reads everything.
Fresh == phase = "replay" \/ fInc # inc
Starts == ~reading /\ (Fresh \/ through < Top)
From == IF reading THEN bound ELSE IF Fresh THEN 0 ELSE through
Upto == IF reading THEN upto ELSE Top
Held == IF reading THEN page
        ELSE IF phase = "follow" /\ fInc # inc THEN [r \in Rows |-> None] ELSE Idle

\* The walk meets the next change past how far it has read and no later
\* than the head its first page saw: the row whose revision is the lowest
\* there. In a replay a row no longer listed is left unnamed. The first page
\* a pass reads starts its walk and takes the head.
Next1 == {r \in Rows: rev[r] > From /\ rev[r] <= Upto}
Says(r) == IF phase = "replay" /\ ~shown[r] THEN Skip ELSE Shows(r)
Step == /\ reading \/ Starts
        /\ Next1 # {}
        /\ \E r \in Next1:
             /\ \A o \in Next1: rev[r] <= rev[o]
             /\ page' = [Held EXCEPT ![r] = Says(r)]
             /\ bound' = rev[r]
        /\ reading' = TRUE /\ upto' = Upto
        /\ fInc' = IF reading THEN fInc ELSE inc
        /\ UNCHANGED <<through, phase>> /\ UNCHANGED Store /\ UNCHANGED <<chan, held>>

\* The walk meets nothing more up to its head: the pass sends one frame,
\* and that head is delivered.
Send == /\ reading \/ Starts
        /\ Next1 = {}
        /\ Len(chan) < MaxChan
        /\ chan' = Append(chan, [replace |-> phase = "replay", rows |-> Held])
        /\ through' = Upto /\ phase' = "follow"
        /\ fInc' = IF reading THEN fInc ELSE inc
        /\ reading' = FALSE /\ page' = Idle /\ bound' = 0 /\ upto' = 0
        /\ UNCHANGED Store /\ UNCHANGED held

\* The client applies the oldest frame: a replace drops every row it does
\* not name, a change keeps them.
Deliver == /\ chan # <<>>
           /\ LET f == Head(chan)
              IN held' = [r \in Rows |-> IF f.rows[r] # Skip THEN f.rows[r]
                                         ELSE IF f.replace THEN None ELSE held[r]]
           /\ chan' = Tail(chan)
           /\ UNCHANGED Store /\ UNCHANGED Feed

\* The subscription ends (lagging, a lost socket) and is opened again; the
\* ended one's frames are not applied.
Restart == /\ phase = "follow"
           /\ phase' = "replay" /\ reading' = FALSE /\ page' = Idle /\ bound' = 0
           /\ upto' = 0 /\ chan' = <<>>
           /\ UNCHANGED <<fInc, through>> /\ UNCHANGED Store /\ UNCHANGED held

Next == Write \/ Reset \/ Step \/ Send \/ Deliver \/ Restart
Spec == Init /\ [][Next]_vars

TypeOK == /\ phase \in {"replay", "follow"} /\ through \in 0..MaxRev
          /\ held \in [Rows -> {None} \cup ({0, 1} \X (0..MaxRev))]

\* With nothing left to send, the client shows exactly what the store lists.
Quiet == /\ chan = <<>> /\ ~reading /\ phase = "follow" /\ fInc = inc
         /\ through = Top
Converges == Quiet => \A r \in Rows: held[r] = Shows(r)
====
