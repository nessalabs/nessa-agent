----------------------------- MODULE FollowStart -----------------------------
EXTENDS Naturals

CONSTANTS MaxHead, Faults
Rows == {1, 2}

VARIABLES
  store,    \* each row's newest change, and whether the row is there
  head,     \* the newest change
  kept,     \* the oldest change a follow can go on from
  place,    \* the gateway's side: how far it told
  wire,     \* the one frame on its way
  copy,     \* what the caller has put together: each row's change, 0 for none
  shown,    \* what the caller shows
  before,   \* what the caller showed when the start under way began
  starting, \* the caller is putting a start together
  had,      \* the caller has shown a whole start before
  took,     \* the place that came with the last frame the caller took
  exact,    \* every start added up to what was stored when its last part was read
  faults

vars == <<store, head, kept, place, wire, copy, shown, before, starting, had, took,
          exact, faults>>

Nowhere == [bound |-> 0, last |-> 0, starting |-> FALSE]
Empty == [row \in Rows |-> 0]
Nothing == [sent |-> FALSE, whole |-> FALSE, more |-> FALSE, row |-> 0,
            change |-> 0, place |-> Nowhere]
CanGoOn(at) == at.bound >= kept
GoesOnFrom == took
Stored == [row \in Rows |-> IF store[row].there THEN store[row].change ELSE 0]
Base(whole) == IF whole THEN Empty ELSE copy

Init ==
  /\ store = [row \in Rows |-> [change |-> row, there |-> TRUE]]
  /\ head = 2 /\ kept = 2 /\ place = Nowhere /\ wire = Nothing
  /\ copy = Empty /\ shown = Empty /\ before = Empty /\ starting = FALSE
  /\ had = FALSE /\ took = Nowhere /\ exact = TRUE /\ faults = Faults

Write(row, there) ==
  /\ head < MaxHead
  /\ there \/ store[row].there
  /\ head' = head + 1
  /\ store' = [store EXCEPT ![row] = [change |-> head + 1, there |-> there]]
  /\ UNCHANGED <<kept, place, wire, copy, shown, before, starting, had, took, exact, faults>>

Forget ==
  /\ faults > 0 /\ kept < head
  /\ faults' = faults - 1 /\ kept' = head
  /\ UNCHANGED <<store, head, place, wire, copy, shown, before, starting, had, took, exact>>

Cut ==
  /\ faults > 0
  /\ faults' = faults - 1 /\ wire' = Nothing /\ place' = GoesOnFrom
  /\ kept' \in {kept, head}
  /\ UNCHANGED <<store, head, copy, shown, before, starting, had, took, exact>>

From == IF CanGoOn(place) THEN place
        ELSE [bound |-> head, last |-> head + 1, starting |-> TRUE]
ToWalk(at) == {row \in Rows : store[row].there /\ store[row].change < at.last
                                /\ store[row].change <= at.bound}
IsKept(row) == store[row].there \/ store[row].change > kept
Later(at) == {row \in Rows : store[row].change > at.bound /\ IsKept(row)}
Newest(rows) == CHOOSE row \in rows : \A one \in rows : store[one].change <= store[row].change
Oldest(rows) == CHOOSE row \in rows : \A one \in rows : store[row].change <= store[one].change
IsLeft(at) == ToWalk(at) # {} \/ Later(at) # {}
More(at) == IsLeft(at)

Offer(at, row, next) ==
  LET told == [next EXCEPT !.starting = at.starting /\ More(next)] IN
  /\ wire' = [sent |-> TRUE, whole |-> ~CanGoOn(place), more |-> More(next), row |-> row,
              change |-> IF row = 0 THEN 0 ELSE Stored[row], place |-> told]
  /\ place' = told
  /\ exact' = (exact /\ (at.starting /\ ~More(next) =>
                 [Base(~CanGoOn(place)) EXCEPT ![IF row = 0 THEN 1 ELSE row] =
                    IF row = 0 THEN @ ELSE Stored[row]] = Stored))

Send ==
  /\ ~wire.sent
  /\ LET at == From IN
     IF ToWalk(at) # {}
     THEN LET row == Newest(ToWalk(at)) IN Offer(at, row, [at EXCEPT !.last = store[row].change])
     ELSE IF Later(at) # {}
     THEN LET row == Oldest(Later(at)) IN
          Offer(at, row, [at EXCEPT !.bound = store[row].change, !.last = 0])
     ELSE at.starting /\ Offer(at, 0, [at EXCEPT !.last = 0])
  /\ UNCHANGED <<store, head, kept, copy, shown, before, starting, had, took, faults>>

InAStart == wire.whole \/ starting
Shows == ~(InAStart /\ wire.more) \/ ~had
Take ==
  /\ wire.sent
  /\ LET base == Base(wire.whole)
         next == IF wire.row = 0 THEN base ELSE [base EXCEPT ![wire.row] = wire.change] IN
     /\ copy' = next
     /\ shown' = IF Shows THEN next ELSE shown
     /\ before' = IF ~(InAStart /\ wire.more /\ had) THEN Empty
                  ELSE IF wire.whole /\ ~starting THEN shown ELSE before
  /\ starting' = (InAStart /\ wire.more)
  /\ had' = (had \/ ~wire.more)
  /\ took' = wire.place /\ wire' = Nothing
  /\ UNCHANGED <<store, head, kept, place, exact, faults>>

Next ==
  \/ \E row \in Rows, there \in BOOLEAN : Write(row, there)
  \/ Forget \/ Cut \/ Send \/ Take
Spec == Init /\ [][Next]_vars /\ WF_vars(Send) /\ WF_vars(Take)

ShowsHalfOnlyAtFirst == (starting /\ had) => shown = before
AStartIsOneMoment == exact
NothingMadeUp == \A row \in Rows : shown[row] <= store[row].change
UpToDate == ~starting /\ shown = Stored
NeverStuck == ~ENABLED (Send \/ Take) => UpToDate
Arrives == <>[]UpToDate
=============================================================================
