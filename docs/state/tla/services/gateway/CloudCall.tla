---- MODULE CloudCall ----
\* One change that a device asks of Nessa Cloud, from the first try to what the
\* caller is told. Every try is signed again and carries the same request id. A
\* try can be lost on the way there or on the way back, and a try that was given
\* up on can still arrive after the call is over. The person can sign out, or
\* somebody else can sign in, at any moment. The device's clock can be wrong
\* and can go wrong again.
EXTENDS Naturals

CONSTANTS MaxTries

SameRequestId == TRUE
RememberLostAnswers == TRUE
LookBeforeSending == TRUE
LookBeforeTelling == TRUE
StayWithOneSignIn == TRUE
SetTheClockOnce == TRUE

VARIABLES
  signedIn,  \* the sign-in this device has now, 0 for none. Never used again
  ours,      \* the sign-in the call was made for
  call,      \* "ready", "sending" or "over"
  tries,     \* how often it was sent
  onTheWay,  \* tries that can still arrive, each with whether its time is good
  clockGood, \* the time the device signs with is good
  clockSet,  \* the call has set the clock difference already
  lost,      \* a try got no answer, or one that doesn't say what happened
  made,      \* how often the service made the change
  told,      \* what the caller heard
  strayed    \* something was sent or told for a sign-in that had ended
vars == <<signedIn, ours, call, tries, onTheWay, clockGood, clockSet, lost, made, told,
          strayed>>

SignIns == 1..2
Copy == [try : 1..(MaxTries + 2), timeGood : BOOLEAN, by : SignIns]

TypeOK ==
  /\ signedIn \in 0..2
  /\ ours \in SignIns
  /\ call \in {"ready", "sending", "over"}
  /\ tries \in 0..(MaxTries + 2)
  /\ onTheWay \subseteq Copy
  /\ clockGood \in BOOLEAN
  /\ clockSet \in BOOLEAN
  /\ lost \in BOOLEAN
  /\ made \in 0..(MaxTries + 2)
  /\ told \in {"nothing", "done", "not_done", "unknown"}
  /\ strayed \in BOOLEAN

Init ==
  /\ signedIn = 1
  /\ ours = 1
  /\ call = "ready"
  /\ tries = 0
  /\ onTheWay = {}
  /\ clockGood \in BOOLEAN
  /\ clockSet = FALSE
  /\ lost = FALSE
  /\ made = 0
  /\ told = "nothing"
  /\ strayed = FALSE

StillCounts == signedIn = ours

SignInChanges ==
  /\ signedIn < 2
  /\ \/ signedIn' = 0
     \/ signedIn' = 2
  /\ signedIn # 0 \/ signedIn' = 2
  /\ UNCHANGED <<ours, call, tries, onTheWay, clockGood, clockSet, lost, made, told, strayed>>

ClockGoesWrong ==
  /\ clockGood
  /\ clockGood' = FALSE
  /\ UNCHANGED <<signedIn, ours, call, tries, onTheWay, clockSet, lost, made, told, strayed>>

Ends(what) ==
  /\ call' = "over"
  /\ told' = what

\* What an end that isn't an answer may say about the change.
Honest(nowLost) == IF (lost /\ RememberLostAnswers) \/ nowLost THEN "unknown" ELSE "not_done"

EndsWithTheSignIn ==
  /\ call # "over"
  /\ ~StillCounts
  /\ Ends(Honest(call = "sending"))
  /\ UNCHANGED <<signedIn, ours, tries, onTheWay, clockGood, clockSet, lost, made, strayed>>

Sends ==
  /\ call = "ready"
  /\ tries < MaxTries + 2
  /\ LookBeforeSending => IF StayWithOneSignIn THEN StillCounts ELSE signedIn # 0
  /\ LET by == IF StayWithOneSignIn \/ signedIn = 0 THEN ours ELSE signedIn
     IN /\ onTheWay' = onTheWay \cup {[try |-> tries + 1, timeGood |-> clockGood, by |-> by]}
        /\ strayed' = (strayed \/ ~StillCounts \/ by # ours)
  /\ tries' = tries + 1
  /\ call' = "sending"
  /\ UNCHANGED <<signedIn, ours, clockGood, clockSet, lost, made, told>>

NeverLeaves ==
  /\ call = "ready"
  /\ StillCounts
  /\ tries < MaxTries
  /\ tries' = tries + 1
  /\ \/ tries + 1 < MaxTries /\ call' = "ready" /\ UNCHANGED told
     \/ Ends(Honest(FALSE))
  /\ UNCHANGED <<signedIn, ours, onTheWay, clockGood, clockSet, lost, made, strayed>>

\* The answer to the try under way reaches the device.
Hears(event) ==
  \/ /\ event = "done"
     /\ LookBeforeTelling => StillCounts
     /\ Ends("done")
     /\ strayed' = (strayed \/ ~StillCounts)
     /\ UNCHANGED <<clockGood, clockSet, lost>>
  \/ /\ event = "refused"
     /\ StillCounts
     /\ Ends(Honest(FALSE))
     /\ UNCHANGED <<clockGood, clockSet, lost, strayed>>
  \/ /\ event = "clock_off"
     /\ StillCounts
     /\ clockGood' = TRUE
     /\ clockSet' = TRUE
     /\ IF clockSet /\ SetTheClockOnce
        THEN Ends(Honest(FALSE))
        ELSE call' = "ready" /\ UNCHANGED told
     /\ UNCHANGED <<lost, strayed>>
  \/ /\ event = "later"
     /\ StillCounts
     /\ IF tries < MaxTries THEN call' = "ready" /\ UNCHANGED told ELSE Ends(Honest(FALSE))
     /\ UNCHANGED <<clockGood, clockSet, lost, strayed>>
  \/ /\ event = "unavailable"
     /\ StillCounts
     /\ lost' = TRUE
     /\ IF tries < MaxTries THEN call' = "ready" /\ UNCHANGED told ELSE Ends(Honest(TRUE))
     /\ UNCHANGED <<clockGood, clockSet, strayed>>

NobodyHears == UNCHANGED <<call, told, clockGood, clockSet, lost, strayed>>

\* A try reaches the service, now or long after it was given up on.
Arrives(copy) ==
  /\ copy \in onTheWay
  /\ onTheWay' = onTheWay \ {copy}
  /\ UNCHANGED <<signedIn, ours, tries>>
  /\ LET answered == call = "sending" /\ copy.try = tries
         known == made > 0 /\ SameRequestId
         Answers(event) == NobodyHears \/ (answered /\ Hears(event))
     IN IF ~copy.timeGood
        THEN made' = made /\ Answers("clock_off")
        ELSE \/ /\ made' = IF known THEN made ELSE made + 1
                /\ Answers("done") \/ Answers("unavailable")
             \/ /\ ~known
                /\ made' = made
                /\ Answers("refused") \/ Answers("later") \/ Answers("unavailable")

\* No answer came in time. The try may be on its way still.
GivesUpOnTheAnswer ==
  /\ call = "sending"
  /\ StillCounts
  /\ lost' = TRUE
  /\ \/ tries < MaxTries /\ call' = "ready" /\ UNCHANGED told
     \/ Ends(Honest(TRUE))
  /\ UNCHANGED <<signedIn, ours, tries, onTheWay, clockGood, clockSet, made, strayed>>

\* A step that already broke a rule isn't followed further, which keeps the
\* controls small. It never holds back a call that keeps the rules.
Next ==
  /\ ~strayed
  /\ tries <= MaxTries + 1
  /\ \/ SignInChanges
     \/ ClockGoesWrong
     \/ EndsWithTheSignIn
     \/ Sends
     \/ NeverLeaves
     \/ \E copy \in onTheWay : Arrives(copy)
     \/ GivesUpOnTheAnswer

Spec == Init /\ [][Next]_vars

\* Must be reachable: a probe expects each to break.
NeverMadeUnheard == ~(told = "unknown" /\ made = 1)
NeverMadeAfterTheEnd == ~(told = "unknown" /\ made = 0 /\ onTheWay # {})
NeverDoneAfterAWrongClock == ~(told = "done" /\ clockSet)

\* "Not done" is said only when the change is not made, and never will be.
NotDoneIsTrue ==
  told = "not_done" => made = 0 /\ onTheWay = {}

\* "Done" is said only when it is made.
DoneIsTrue == told = "done" => made > 0

\* However often it is sent, and however late a try arrives, it is made once.
MadeOnce == made <= 1

\* Nothing is sent or told for a sign-in after it ended, or by another one.
OnlyForItsSignIn == ~strayed

\* A call ends: it is sent at most MaxTries times, and once more for the clock.
FewTries == tries <= MaxTries + 1
====
