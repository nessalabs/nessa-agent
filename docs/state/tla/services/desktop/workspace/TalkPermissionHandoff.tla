---------------------- MODULE TalkPermissionHandoff ----------------------
EXTENDS Naturals

VARIABLE s

Attempts == 1..2
Init ==
    s = [current |-> 0, pending |-> {}, aborted |-> {}, received |-> {},
         tracks |-> {}, stopped |-> {}, stopAgain |-> FALSE, handoff |-> {},
         setup |-> {}, connected |-> {}, closed |-> {}, published |-> 0,
         staleSetup |-> FALSE]

Begin ==
    /\ s.current < 2 /\ (s.current = 0 \/ s.current \in s.aborted)
    /\ s' = [s EXCEPT !.current = @ + 1, !.pending = @ \cup {s.current + 1}]

Live(id) == id = s.current /\ id \notin s.aborted

StopTrack(state, id) ==
    IF id \notin state.tracks THEN state
    ELSE [state EXCEPT !.tracks = @ \ {id}, !.stopped = @ \cup {id},
                       !.stopAgain = @ \/ id \in state.stopped]

Grant(id) ==
    /\ id \in s.pending
    /\ LET granted == [s EXCEPT !.pending = @ \ {id}, !.received = @ \cup {id},
                                !.tracks = @ \cup {id}]
       IN IF Live(id)
          THEN s' = [granted EXCEPT !.handoff = @ \cup {id}]
          ELSE s' = StopTrack(granted, id)

Deny(id) ==
    /\ id \in s.pending
    /\ s' = [s EXCEPT !.pending = @ \ {id},
              !.aborted = IF Live(id) THEN @ \cup {id} ELSE @]

Abort ==
    /\ s.current # 0 /\ Live(s.current)
    /\ LET retired == [s EXCEPT !.aborted = @ \cup {s.current},
                                  !.published = 0,
                                  !.closed = IF s.current \in s.connected
                                             THEN @ \cup {s.current} ELSE @]
       IN s' = StopTrack(retired, s.current)

InstallCapture(id) ==
    /\ id \in s.handoff
    /\ LET handoffDone == [s EXCEPT !.handoff = @ \ {id}]
           ownsTrack == Live(id) /\ id \in s.tracks
           beginSetup == ownsTrack
       IN IF beginSetup
          THEN s' = [handoffDone EXCEPT !.setup = @ \cup {id},
                       !.staleSetup = @ \/ ~ownsTrack]
          ELSE s' = StopTrack(handoffDone, id)

ConnectionReturn(id) ==
    /\ id \in s.setup /\ id \notin s.connected
    /\ LET returned == [s EXCEPT !.connected = @ \cup {id}]
       IN IF Live(id)
          THEN s' = [returned EXCEPT !.published = id]
          ELSE s' = [returned EXCEPT !.closed = @ \cup {id}]

Next ==
    \/ Begin \/ Abort
    \/ \E id \in Attempts: Grant(id) \/ Deny(id) \/ InstallCapture(id) \/ ConnectionReturn(id)

EveryTrackAccountedFor ==
    /\ s.tracks \cup s.stopped = s.received
    /\ s.tracks \intersect s.stopped = {}
    /\ ~s.stopAgain

RetiredTrackStopped == s.tracks \intersect s.aborted = {}

LiveTrackNotStopped ==
    s.current # 0 /\ Live(s.current) /\ s.current \in s.received
      => s.current \in s.tracks

NoStalePeerSetup == ~s.staleSetup

OnlyCurrentConnectionPublished ==
    /\ s.published # 0 => Live(s.published) /\ s.published \in s.tracks
    /\ s.connected \intersect s.aborted \subseteq s.closed

=============================================================================
