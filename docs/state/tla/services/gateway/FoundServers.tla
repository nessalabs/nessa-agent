---------------------------- MODULE FoundServers ----------------------------
EXTENDS Naturals

CONSTANTS MostLooks, MostChanges
Looks == 1..MostLooks

VARIABLES
  world,    \* counts what changed on the computer
  begun,    \* how many looks have begun
  stage,    \* where each look is
  began,    \* the world when a look began
  saw,      \* the world that a look saw
  list,     \* what is kept: the look it comes from, and the world that look saw
  old,      \* an answer was older than its question
  last,     \* the newest look that an answer came from
  back      \* an answer came from an earlier look than one before it

vars == <<world, begun, stage, began, saw, list, old, last, back>>

None == [there |-> FALSE, look |-> 0, world |-> 0]
Empty == [there |-> TRUE, look |-> 0, world |-> 0]
UnderWay(stages) == {n \in Looks : stages[n] \in {"Looking", "Seen"}}

Init ==
  /\ world = 1 /\ begun = 0 /\ last = 0 /\ back = FALSE /\ list = None
  /\ stage = [n \in Looks |-> "Waiting"]
  /\ began = [n \in Looks |-> 0] /\ saw = [n \in Looks |-> 0]
  /\ old = FALSE

Change ==
  /\ world < MostChanges /\ world' = world + 1
  /\ UNCHANGED <<begun, stage, began, saw, list, old, last, back>>

Begin ==
  /\ begun < MostLooks /\ begun' = begun + 1
  /\ stage' = [stage EXCEPT ![begun + 1] = "Looking"]
  /\ began' = [began EXCEPT ![begun + 1] = world]
  /\ list' = IF list.there THEN list ELSE Empty
  /\ UNCHANGED <<world, saw, old, last, back>>

See(n) ==
  /\ stage[n] = "Looking" /\ stage' = [stage EXCEPT ![n] = "Seen"]
  /\ saw' = [saw EXCEPT ![n] = world]
  /\ UNCHANGED <<world, begun, began, list, old, last, back>>

Accepted(n) == IF n > list.look
               THEN [there |-> TRUE, look |-> n, world |-> saw[n]]
               ELSE list
Left(stages, now) == IF UnderWay(stages) = {} THEN None ELSE now

Forget(n) == began' = [began EXCEPT ![n] = 0] /\ saw' = [saw EXCEPT ![n] = 0]

End(n) ==
  /\ stage[n] = "Seen"
  /\ LET now == Accepted(n)
         told == now
         stages == [stage EXCEPT ![n] = "Over"] IN
     /\ stage' = stages
     /\ old' = (old \/ told.world < began[n])
     /\ back' = (back \/ told.look < last)
     /\ last' = IF told.look > last THEN told.look ELSE last
     /\ list' = Left(stages, now)
  /\ Forget(n) /\ UNCHANGED <<world, begun>>

Fail(n) ==
  /\ stage[n] \in {"Looking", "Seen"}
  /\ LET stages == [stage EXCEPT ![n] = "Over"] IN
     /\ stage' = stages /\ list' = Left(stages, list)
  /\ Forget(n) /\ UNCHANGED <<world, begun, old, last, back>>

Next == Change \/ Begin \/ \E n \in Looks : See(n) \/ End(n) \/ Fail(n)
Spec == Init /\ [][Next]_vars

NotOlderThanAsked == ~old
NeverBack == ~back
NothingIsKept == UnderWay(stage) = {} => ~list.there
=============================================================================
