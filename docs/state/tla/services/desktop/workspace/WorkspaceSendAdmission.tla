----------------------- MODULE WorkspaceSendAdmission -----------------------
EXTENDS Naturals, Sequences

VARIABLE s

Init ==
    \E attached \in BOOLEAN:
        s = [rows |-> <<>>, dispatched |-> {}, received |-> {},
             draft |-> 1, attached |-> attached, selected |-> 0,
             decision |-> "Pending", matched |-> FALSE,
             offered |-> [draft |-> 0, attached |-> FALSE]]

Input == [draft |-> s.draft, attached |-> s.attached]

Held(id) == \E n \in 1..Len(s.rows): s.rows[n].id = id
Row(id) == [id |-> id, settled |-> FALSE]

FirstSend ==
    /\ s.rows = <<>> /\ s.decision = "Pending"
    /\ s' = [s EXCEPT !.rows = <<Row(1)>>]

Select ==
    /\ s.selected = 0 /\ s.decision = "Pending"
    /\ s' = [s EXCEPT !.selected = s.draft]

Edit ==
    /\ s.selected = 1 /\ s.draft = 1 /\ s.decision = "Pending"
    /\ s' = [s EXCEPT !.draft = 2]

ComposerSend(id) ==
    /\ s.selected # 0 /\ s.decision = "Pending"
    /\ LET matched == s.selected = s.draft
           hasPayload == s.attached
           admit == ~Held(id) /\ matched /\ hasPayload
       IN IF admit
          THEN s' = [s EXCEPT !.rows = Append(@, Row(id)),
                            !.draft = 0, !.attached = FALSE,
                            !.decision = "Admitted", !.matched = matched,
                            !.offered = Input]
          ELSE s' = [s EXCEPT !.decision = "NotAsked", !.offered = Input]

Dispatch(n) ==
    /\ n \in 1..Len(s.rows) \ s.dispatched
    /\ s' = [s EXCEPT !.dispatched = @ \cup {n}]

Receipt(n) ==
    /\ n \in s.dispatched \ s.received
    /\ LET first == CHOOSE i \in 1..Len(s.rows):
                       /\ s.rows[i].id = s.rows[n].id
                       /\ \A j \in 1..(i - 1): s.rows[j].id # s.rows[n].id
       IN s' = [s EXCEPT !.received = @ \cup {n}, !.rows[first].settled = TRUE]

Next ==
    \/ FirstSend \/ Select \/ Edit
    \/ \E id \in 1..2: ComposerSend(id)
    \/ \E n \in 1..2: Dispatch(n) \/ Receipt(n)

UniqueLiveRows ==
    \A i, j \in 1..Len(s.rows): i # j => s.rows[i].id # s.rows[j].id

ExactReceiptSettlement ==
    \A n \in 1..Len(s.rows): s.rows[n].settled <=> n \in s.received

ConsumeSelectedInput ==
    s.decision = "Admitted" => s.draft = 0 /\ ~s.attached

EligibleSelectionOnly ==
    s.decision = "Admitted" => s.matched /\ s.offered.attached

RefusalKeepsInput ==
    s.decision = "NotAsked" => Input = s.offered

=============================================================================
