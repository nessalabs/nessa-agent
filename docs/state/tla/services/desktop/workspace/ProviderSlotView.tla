---- MODULE ProviderSlotView ----
\* The window's view of a provider issue's issue.details slot page (#2283).
\* The gateway holds the truth: the issue's version and the fence, which moves
\* when the project switches source or the person loses access to the issue.
\* The window learns both in order, late, through its feed (`told`), and reads
\* the slot page with numbered requests whose answers may arrive out of order.
\* What a page may call, and what the gateway admits, is ProviderSlot.tla.
EXTENDS Naturals

CONSTANTS MaxVersion, MaxFence, MaxRequest, NoPageAt

VARIABLES version, fence, told, slot, seq, reads, answers
vars == <<version, fence, told, slot, seq, reads, answers>>

Closed == [state |-> "Closed", req |-> 0, ver |-> 0, fence |-> 0]
Now == [ver |-> version, fence |-> fence]

Init ==
  /\ version = 1 /\ fence = 1
  /\ told = Now
  /\ slot = Closed
  /\ seq = 0
  /\ reads = {} /\ answers = {}

\* The window asks for the page under a new request number, keeping what it
\* paints until the answer comes.
Ask(ver) == /\ seq < MaxRequest
            /\ seq' = seq + 1
            /\ slot' = [state |-> "Loading", req |-> seq + 1, ver |-> ver, fence |-> told'.fence]
            /\ reads' = reads \cup {seq + 1}

Open ==
  /\ slot.state = "Closed"
  /\ UNCHANGED told
  /\ Ask(0)
  /\ UNCHANGED <<version, fence, answers>>

Close ==
  /\ slot.state # "Closed"
  /\ slot' = Closed
  /\ UNCHANGED <<version, fence, told, seq, reads, answers>>

\* The gateway answers a read with what is true when it answers: the page
\* when the provider offers one for this version, otherwise none.
Answer ==
  \E r \in reads:
    /\ reads' = reads \ {r}
    /\ answers' = answers \cup
         {[req |-> r, ver |-> version, fence |-> fence,
           page |-> IF version = NoPageAt THEN "none" ELSE "page"]}
    /\ UNCHANGED <<version, fence, told, slot, seq>>

\* Only the answer to the newest request of a loading slot is applied, and
\* only when it is behind the fence the window was told of: an answer from
\* past a fence the window has not heard of waits for the feed, which closes.
Deliver ==
  \E m \in answers:
    /\ answers' = answers \ {m}
    /\ slot' = IF slot.state = "Loading" /\ m.req = slot.req /\ m.fence = slot.fence
                 THEN [state |-> IF m.page = "none" THEN "Plain" ELSE "Shown",
                       req |-> m.req, ver |-> m.ver, fence |-> m.fence]
                 ELSE slot
    /\ UNCHANGED <<version, fence, told, seq, reads>>

\* The feed tells the window the gateway's state, in order. A new fence
\* closes the slot; a newer version than the one painted asks again, which
\* also retires a request still waiting.
Tell ==
  /\ told # Now
  /\ told' = Now
  /\ IF slot.state = "Closed" THEN UNCHANGED <<slot, seq, reads>>
     ELSE IF Now.fence # slot.fence
       THEN slot' = Closed /\ UNCHANGED <<seq, reads>>
     ELSE IF Now.ver > slot.ver
       THEN Ask(slot.ver)
     ELSE UNCHANGED <<slot, seq, reads>>
  /\ UNCHANGED <<version, fence, answers>>

ProviderChange ==
  /\ version < MaxVersion
  /\ version' = version + 1
  /\ UNCHANGED <<fence, told, slot, seq, reads, answers>>

\* The project switched source, or the person lost access to the issue.
Fence ==
  /\ fence < MaxFence
  /\ fence' = fence + 1
  /\ UNCHANGED <<version, told, slot, seq, reads, answers>>

Next == Open \/ Close \/ Answer \/ Deliver \/ Tell \/ ProviderChange \/ Fence

Spec == Init /\ [][Next]_vars

Painted == slot.state \in {"Shown", "Plain"}

\* What the window paints is never older than what it was told, and is from
\* behind the fence it was told of.
PaintedIsTold == Painted => slot.ver >= told.ver /\ slot.fence = told.fence

\* A page is shown exactly when the provider offered one for that version.
PaintedMatchesOffer ==
  /\ slot.state = "Shown" => slot.ver # NoPageAt
  /\ slot.state = "Plain" => slot.ver = NoPageAt

\* What is painted was true at the gateway once: never ahead of it.
PaintedWasReal == Painted => slot.ver <= version /\ slot.fence <= fence
====
