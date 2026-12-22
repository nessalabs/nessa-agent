---- MODULE CopyStanding ----
\* Whether this computer keeps copies in Nessa Cloud, for each account that
\* signed in here. Turning copies off and signing out stop the run the cloud
\* named. A sign-out finishes even when the cloud can't be reached, and what is
\* left to stop waits for that account. Copying is one request here;
\* CopyFollower.tla follows an artifact through it.
EXTENDS Naturals

CONSTANTS Accounts, SignIns, TurnsOn, TurnsOff, Failures, Stops

None == "none"

VARIABLES who, leaving, phase, run, ask, job, shelf, net, other, left
vars == <<who, leaving, phase, run, ask, job, shelf, net, other, left>>

\* who: the account signed in, on disk with phase (off, starting, on,
\* stopping), run and ask of each account. ask: the request id of its newest
\* start, and whether that start's answer is known.
\* leaving: a sign-out is under way.
\* job: the request the gateway waits for, and its answer.
\* shelf: each account's run in the cloud, whether it is open and holds a copy,
\* and the newest start it answered. Repeating that start changes nothing.
\* net: requests on their way; the gateway waits for a live one.
\* other: another device stopped these copies and nobody turned them on again.
\* left: how often each thing may still happen.

Idle == [kind |-> "none", ans |-> None]

Init ==
  /\ who = None /\ leaving = FALSE
  /\ phase = [a \in Accounts |-> "off"] /\ run = [a \in Accounts |-> 0]
  /\ ask = [a \in Accounts |-> [id |-> 0, known |-> TRUE]]
  /\ job = Idle
  /\ shelf = [a \in Accounts |-> [run |-> 0, open |-> FALSE, copy |-> FALSE, start |-> 0]]
  /\ net = {} /\ other = [a \in Accounts |-> FALSE]
  /\ left = [signIn |-> SignIns, on |-> TurnsOn, off |-> TurnsOff,
              fail |-> Failures, stop |-> Stops]

Spend(what) == left[what] > 0 /\ left' = [left EXCEPT ![what] = @ - 1]

\* Controls replace these.
AfterOff(p) == IF p = "off" THEN "off" ELSE "stopping"
AfterRefusal(a) == IF shelf[a].open THEN "starting" ELSE "off"
RunFits(m) == shelf[m.who].open /\ m.run = shelf[m.who].run
RunToStop(a) == shelf[a].run
WorksFor(a) == who = a
AnsweredBefore(m) == m.run <= shelf[m.who].start
MustLearnStart(a) == ~ask[a].known

NewStart(a) == [ask EXCEPT ![a] = [id |-> @.id + 1, known |-> FALSE]]

LetGo == job' = Idle /\ net' = {[m EXCEPT !.live = FALSE] : m \in net}

SignIn(a) ==
  /\ who = None /\ Spend("signIn") /\ who' = a
  /\ UNCHANGED <<leaving, phase, run, ask, job, shelf, net, other>>

TurnOn ==
  /\ who # None /\ ~leaving /\ phase[who] = "off" /\ Spend("on")
  /\ phase' = [phase EXCEPT ![who] = "starting"]
  /\ other' = [other EXCEPT ![who] = FALSE]
  /\ ask' = NewStart(who)
  /\ UNCHANGED <<who, leaving, run, job, shelf, net>>

TurnOff ==
  /\ who # None /\ ~leaving /\ phase[who] \in {"starting", "on"} /\ Spend("off")
  /\ phase' = [phase EXCEPT ![who] = AfterOff(@)] /\ LetGo
  /\ UNCHANGED <<who, leaving, run, ask, shelf, other>>

SignOut ==
  /\ who # None /\ ~leaving /\ leaving' = TRUE
  /\ phase' = [phase EXCEPT ![who] = AfterOff(@)] /\ LetGo
  /\ UNCHANGED <<who, run, ask, shelf, other, left>>

\* The sign-out waits for the stop a short while and then finishes anyway.
SignedOut ==
  /\ leaving /\ leaving' = FALSE /\ who' = None /\ LetGo
  /\ UNCHANGED <<phase, run, ask, shelf, other, left>>

StopElsewhere(a) ==
  /\ phase[a] = "on" /\ shelf[a].open /\ Spend("stop")
  /\ shelf' = [shelf EXCEPT ![a].open = FALSE, ![a].copy = FALSE]
  /\ other' = [other EXCEPT ![a] = TRUE]
  /\ UNCHANGED <<who, leaving, phase, run, ask, job, net>>

\* The gateway stopped, or stopped waiting. The request may still arrive.
Fail ==
  /\ job # Idle /\ Spend("fail") /\ LetGo
  /\ UNCHANGED <<who, leaving, phase, run, ask, shelf, other>>

Send(a, kind, r) ==
  /\ job' = [kind |-> kind, ans |-> None]
  /\ net' = net \cup {[live |-> TRUE, who |-> a, kind |-> kind, run |-> r]}
  /\ UNCHANGED <<who, leaving, run, ask, shelf, other, left>>

Start(a) ==
  /\ WorksFor(a) /\ job = Idle
  /\ phase[a] = "starting" \/ (phase[a] = "stopping" /\ MustLearnStart(a))
  /\ Send(a, "start", ask[a].id) /\ UNCHANGED phase

Copy(a) ==
  /\ WorksFor(a) /\ job = Idle /\ phase[a] = "on"
  /\ ~(shelf[a].copy /\ RunFits([who |-> a, run |-> run[a]]))
  /\ Send(a, "save", run[a]) /\ UNCHANGED phase

\* Asking which shelves are open changes nothing, so it is one step with this.
Stop(a) ==
  /\ WorksFor(a) /\ job = Idle /\ phase[a] = "stopping" /\ ~MustLearnStart(a)
  /\ IF shelf[a].open
     THEN Send(a, "stop", RunToStop(a)) /\ UNCHANGED phase
     ELSE /\ phase' = [phase EXCEPT ![a] = "off"]
          /\ UNCHANGED <<who, leaving, run, ask, job, shelf, net, other, left>>

After(m) ==
  LET s == shelf[m.who] IN
  CASE m.kind = "start" ->
         IF AnsweredBefore(m) THEN s
         ELSE [s EXCEPT !.run = @ + 1, !.open = TRUE, !.start = m.run]
    [] m.kind = "save" -> IF RunFits(m) THEN [s EXCEPT !.copy = TRUE] ELSE s
    [] m.kind = "stop" ->
         IF m.run = s.run THEN [s EXCEPT !.open = FALSE, !.copy = FALSE] ELSE s

Deliver(m) ==
  /\ shelf' = [shelf EXCEPT ![m.who] = After(m)] /\ net' = net \ {m}
  /\ job' = IF ~m.live THEN job
            ELSE [job EXCEPT !.ans = IF m.kind = "save" /\ ~RunFits(m)
                                     THEN "refused" ELSE "done"]
  /\ UNCHANGED <<who, leaving, phase, run, ask, other, left>>

\* A stop is over only when the shelf is seen closed, by the next Stop.
Answered ==
  /\ job.ans # None /\ job' = Idle
  /\ phase' = [phase EXCEPT ![who] =
       IF job.kind = "start" /\ @ = "starting" THEN "on"
       ELSE IF job.ans = "refused" THEN AfterRefusal(who) ELSE @]
  /\ run' = IF job.kind = "start" THEN [run EXCEPT ![who] = shelf[who].run] ELSE run
  /\ ask' = IF job.kind = "start" THEN [ask EXCEPT ![who].known = TRUE]
            ELSE IF job.ans = "refused" /\ AfterRefusal(who) = "starting"
            THEN NewStart(who) ELSE ask
  /\ UNCHANGED <<who, leaving, shelf, net, other, left>>

Work ==
  \/ \E a \in Accounts : Start(a) \/ Copy(a) \/ Stop(a)
  \/ Answered
Arrive == \E m \in net : Deliver(m)

Next ==
  \/ \E a \in Accounts : SignIn(a) \/ StopElsewhere(a)
  \/ TurnOn \/ TurnOff \/ SignOut \/ SignedOut \/ Fail \/ Work \/ Arrive

Spec ==
  Init /\ [][Next]_vars /\ WF_vars(Work) /\ WF_vars(Arrive) /\ WF_vars(SignedOut)

\* Once copies are off, there is no copy, whatever arrives late.
NothingAfterOff ==
  \A a \in Accounts : phase[a] = "off" => ~shelf[a].copy

\* A sign-out never leaves copies that nobody will stop.
SignedOutIsOwed ==
  \A a \in Accounts : (who # a /\ shelf[a].open) => phase[a] = "stopping"

\* Copies stopped from another device don't come back by themselves.
StoppedElsewhereStays == \A a \in Accounts : other[a] => ~shelf[a].copy

\* The gateway waits only for requests of the account that is signed in.
OnlyTheSignedIn == \A m \in net : m.live => m.who = who

\* While the account stays signed in, a stop that is owed gets done.
OwedStopsEnd ==
  \A a \in Accounts :
    (who = a /\ phase[a] = "stopping") ~> (phase[a] = "off" \/ who # a)
====
