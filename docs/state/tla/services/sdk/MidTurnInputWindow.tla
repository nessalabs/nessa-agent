---------------- MODULE MidTurnInputWindow ----------------
EXTENDS Naturals, Sequences, FiniteSets
\* The conversation view lists only its newest turns (`MAX_MESSAGES` rows in
\* `nessa-projection`); older ones are read again as earlier turns. A message
\* steered into a running turn has no ending of its own: its row stays
\* `injected`, names the turn it joined, and ends when that turn ends
\* (MIDTURN-003). A reader asks "has the turn that answers this row ended?",
\* which it can only answer when that turn is listed.
\*
\* Items are made in order: a turn (a person's message that runs as its own
\* prompt; queued while another runs) or a joined message (steered into the
\* turn running). Each new item takes a row; when the window is full the
\* oldest row that may go leaves first: not the running turn, nor a row that
\* joined it. A gateway restart cuts the running turn off and the window is
\* folded again from the newest items, with nothing running. The rule checked:
\* a row leaves with every row that joined its turn (`leaving_together`), and
\* after a fold a joined row whose turn was not folded in is left out
\* (`strays`).
CONSTANTS N, W
VARIABLES kind, host, status, listed, next
vars == <<kind, host, status, listed, next>>
Items == 1..N
Range(s) == {s[i] : i \in 1..Len(s)}
Running == {i \in Items : kind[i] = "turn" /\ status[i] = "running"}
Queued == {i \in Items : kind[i] = "turn" /\ status[i] = "queued"}

\* The rows that leave with `i`: itself and every listed row that joined it.
Together(s, i) == {i} \cup {j \in Range(s) : kind[j] = "joined" /\ host[j] = i}
Leave(s, i) == SelectSeq(s, LAMBDA x : x \notin Together(s, i))
\* A row stays while its turn runs: the running turn, and what joined it.
Stays(x, run) == x \in run \/ (kind[x] = "joined" /\ host[x] \in run)
\* The oldest row that may go (`oldest_leaving`).
Oldest(s, run) == s[CHOOSE k \in 1..Len(s) :
                      /\ ~Stays(s[k], run)
                      /\ \A m \in 1..(k - 1) : Stays(s[m], run)]
Evictable(s, run) == \E k \in 1..Len(s) : ~Stays(s[k], run)
\* When every row stays, the oldest row that joined the running turn goes
\* alone, so the turn itself stays listed.
FirstJoined(s) == s[CHOOSE k \in 1..Len(s) :
                      /\ kind[s[k]] = "joined"
                      /\ \A m \in 1..(k - 1) : kind[s[m]] # "joined"]
\* Give item `i` a row in `s`, with `run` the turns running.
Admit(s, i, run) ==
  LET room == IF Len(s) < W THEN s
              ELSE IF Evictable(s, run) THEN Leave(s, Oldest(s, run))
              ELSE SelectSeq(s, LAMBDA x : x # FirstJoined(s))
  IN Append(room, i)
\* Rows whose joined turn is not listed.
Strays(s) == {x \in Range(s) : kind[x] = "joined" /\ host[x] \notin Range(s)}

\* The window folded from the newest W items, nothing running, strays left out.
Newest == [k \in 1..(IF next - 1 < W THEN next - 1 ELSE W) |->
             (next - 1) - (IF next - 1 < W THEN next - 1 ELSE W) + k]
Fold == SelectSeq(Newest, LAMBDA x : x \notin Strays(Newest))

Init ==
  /\ kind = [i \in Items |-> "none"]
  /\ host = [i \in Items |-> 0]
  /\ status = [i \in Items |-> "none"]
  /\ listed = <<>>
  /\ next = 1

\* A person's message: it runs at once when no turn runs, else it queues.
Send ==
  /\ next <= N
  /\ kind' = [kind EXCEPT ![next] = "turn"]
  /\ status' = [status EXCEPT ![next] = IF Running = {} THEN "running" ELSE "queued"]
  /\ listed' = Admit(listed, next, Running)
  /\ next' = next + 1
  /\ UNCHANGED host
\* A message steered into the running turn joins it.
Steer ==
  /\ next <= N
  /\ \E r \in Running :
       /\ kind' = [kind EXCEPT ![next] = "joined"]
       /\ host' = [host EXCEPT ![next] = r]
       /\ listed' = Admit(listed, next, Running)
  /\ status' = [status EXCEPT ![next] = "joined"]
  /\ next' = next + 1
\* The running turn ends; the rows that joined it end with it.
Settle ==
  /\ \E r \in Running : status' = [status EXCEPT ![r] = "ended"]
  /\ UNCHANGED <<kind, host, listed, next>>
\* The oldest queued turn starts once none runs.
Start ==
  /\ Running = {} /\ Queued # {}
  /\ LET q == CHOOSE q \in Queued : \A o \in Queued : q <= o
     IN /\ status' = [status EXCEPT ![q] = "running"]
        \* A turn the window let go of while it queued is listed again
        \* when it starts (`ensure_message`).
        /\ listed' = IF q \in Range(listed) THEN listed ELSE Admit(listed, q, {q})
  /\ UNCHANGED <<kind, host, next>>
\* The view is bounded by size: the oldest row not running gives way.
Trim ==
  /\ Evictable(listed, Running)
  /\ listed' = Leave(listed, Oldest(listed, Running))
  /\ UNCHANGED <<kind, host, status, next>>
\* A restart cuts off every turn and the window is folded from the history.
Restart ==
  /\ status' = [i \in Items |-> IF kind[i] = "turn" THEN "ended" ELSE status[i]]
  /\ listed' = Fold
  /\ UNCHANGED <<kind, host, next>>

Next == Send \/ Steer \/ Settle \/ Start \/ Trim \/ Restart
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ kind \in [Items -> {"none", "turn", "joined"}]
  /\ host \in [Items -> 0..N]
  /\ status \in [Items -> {"none", "queued", "running", "ended", "joined"}]
  /\ listed \in Seq(Items) /\ Len(listed) <= W
  /\ next \in 1..(N + 1)
  /\ Cardinality(Running) <= 1
\* What a reader concludes about a listed row (`messageEnded`): a joined row
\* has ended when the turn it joined is listed and has ended.
ReadEnded(x) ==
  IF kind[x] = "joined" THEN host[x] \in Range(listed) /\ status[host[x]] = "ended"
  ELSE status[x] = "ended"
\* Every listed joined row has its turn listed beside it.
JoinedWithTurn ==
  \A x \in Range(listed) : kind[x] = "joined" => host[x] \in Range(listed)
\* Once nothing runs or waits, a reader sees every listed row ended.
RestReadsEnded ==
  (Running = {} /\ Queued = {}) => \A x \in Range(listed) : ReadEnded(x)
\* The running turn is never let go of, so it can be stopped by its id.
RunningListed == \A r \in Running : r \in Range(listed)
=============================================================================
