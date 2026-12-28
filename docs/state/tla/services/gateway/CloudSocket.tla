---- MODULE CloudSocket ----
\* One socket that a device opens to Nessa Cloud, from the signed request to the
\* one reason it closed. The person can sign out, somebody else can sign in, or
\* the device can be removed from another one, at any moment. The network can
\* die without saying so.
EXTENDS Naturals

CONSTANTS MostWaiting, MostPings

LookBeforeTelling == TRUE
LookBeforeSending == TRUE
StayWithOneSignIn == TRUE
DropWhatOpensLate == TRUE
CloseForGood == TRUE
SilenceCounts == TRUE
ReadBeforeEnding == TRUE

VARIABLES
  signedIn,   \* the sign-in this device has now, 0 for none. Never used again
  known,      \* the service still knows the sign-in the socket was opened for
  socket,     \* "opening", "open" or "closed"
  line,       \* the service's side: "none", "open", "ended" or "dead"
  waiting,    \* messages on their way to the device
  unanswered, \* pings since the device last heard anything
  reasons,    \* every reason the caller was given
  strayed,    \* something was told, sent or opened for a sign-in that had ended
  revived,    \* something was told after the caller heard that it is closed
  skipped     \* the caller heard of the end before a message that had arrived
vars == <<signedIn, known, socket, line, waiting, unanswered, reasons, strayed, revived,
          skipped>>

Ours == 1
Reasons == {"not_opened", "sign_in_ended", "by_service", "lost", "quiet"}

TypeOK ==
  /\ signedIn \in 0..2
  /\ known \in BOOLEAN
  /\ socket \in {"opening", "open", "closed"}
  /\ line \in {"none", "open", "ended", "dead"}
  /\ waiting \in 0..MostWaiting
  /\ unanswered \in 0..(MostPings + 1)
  /\ reasons \subseteq Reasons
  /\ strayed \in BOOLEAN
  /\ revived \in BOOLEAN
  /\ skipped \in BOOLEAN

Init ==
  /\ signedIn = Ours
  /\ known = TRUE
  /\ socket = "opening"
  /\ line = "none"
  /\ waiting = 0
  /\ unanswered = 0
  /\ reasons = {}
  /\ strayed = FALSE
  /\ revived = FALSE
  /\ skipped = FALSE

StillCounts == IF StayWithOneSignIn THEN signedIn = Ours ELSE signedIn # 0

SignInChanges ==
  /\ signedIn < 2
  /\ signedIn' \in {0, 2} \ {signedIn}
  /\ UNCHANGED <<known, socket, line, waiting, unanswered, reasons, strayed, revived, skipped>>

\* The device is removed from another one, or its sign-out reaches the service,
\* which closes what was opened with that sign-in.
ServiceEndsTheSignIn ==
  /\ known
  /\ known' = FALSE
  /\ line' = IF line = "open" THEN "ended" ELSE line
  /\ UNCHANGED <<signedIn, socket, waiting, unanswered, reasons, strayed, revived, skipped>>

ServiceOpens ==
  /\ socket = "opening"
  /\ line = "none"
  /\ known
  /\ line' = "open"
  /\ UNCHANGED <<signedIn, known, socket, waiting, unanswered, reasons, strayed, revived, skipped>>

ServiceSays ==
  /\ line = "open"
  /\ waiting < MostWaiting
  /\ waiting' = waiting + 1
  /\ UNCHANGED <<signedIn, known, socket, line, unanswered, reasons, strayed, revived, skipped>>

NetworkDies ==
  /\ line = "open"
  /\ line' = "dead"
  /\ waiting' = 0
  /\ UNCHANGED <<signedIn, known, socket, unanswered, reasons, strayed, revived, skipped>>

Closes(why) ==
  /\ socket' = "closed"
  /\ reasons' = reasons \cup {why}
  /\ line' = "none"
  /\ waiting' = 0

DeviceHasIt ==
  /\ socket = "opening"
  /\ line # "none"
  /\ DropWhatOpensLate => StillCounts
  /\ socket' = "open"
  /\ strayed' = (strayed \/ signedIn # Ours)
  /\ UNCHANGED <<signedIn, known, line, waiting, unanswered, reasons, revived, skipped>>

OpeningFails ==
  /\ socket = "opening"
  /\ StillCounts
  /\ Closes("not_opened")
  /\ UNCHANGED <<signedIn, known, unanswered, strayed, revived, skipped>>

EndsWithTheSignIn ==
  /\ socket # "closed"
  /\ ~StillCounts
  /\ Closes("sign_in_ended")
  /\ UNCHANGED <<signedIn, known, unanswered, strayed, revived, skipped>>

DeviceTells ==
  /\ socket = "open"
  /\ waiting > 0
  /\ LookBeforeTelling => StillCounts
  /\ waiting' = waiting - 1
  /\ unanswered' = 0
  /\ strayed' = (strayed \/ signedIn # Ours)
  /\ revived' = (revived \/ reasons # {})
  /\ UNCHANGED <<signedIn, known, socket, line, reasons, skipped>>

DeviceSends ==
  /\ socket = "open"
  /\ LookBeforeSending => StillCounts
  /\ strayed' = (strayed \/ signedIn # Ours)
  /\ UNCHANGED <<signedIn, known, socket, line, waiting, unanswered, reasons, revived, skipped>>

DevicePings ==
  /\ socket = "open"
  /\ StillCounts
  /\ unanswered < MostPings \/ ~SilenceCounts
  /\ unanswered <= MostPings
  /\ unanswered' = unanswered + 1
  /\ UNCHANGED <<signedIn, known, socket, line, waiting, reasons, strayed, revived, skipped>>

ServiceAnswersThePing ==
  /\ socket = "open"
  /\ line = "open"
  /\ StillCounts
  /\ unanswered > 0
  /\ unanswered' = 0
  /\ UNCHANGED <<signedIn, known, socket, line, waiting, reasons, strayed, revived, skipped>>

HearsTheEnd ==
  /\ socket = "open"
  /\ StillCounts
  /\ ReadBeforeEnding => waiting = 0
  /\ skipped' = (skipped \/ waiting > 0)
  /\ \/ line = "ended" /\ reasons' = reasons \cup {"by_service"}
     \/ line = "dead" /\ reasons' = reasons \cup {"lost"}
  /\ IF CloseForGood
     THEN socket' = "closed" /\ line' = "none"
     ELSE line' = "open" /\ UNCHANGED socket
  /\ UNCHANGED <<signedIn, known, waiting, unanswered, strayed, revived>>

GivesUpOnSilence ==
  /\ socket = "open"
  /\ StillCounts
  /\ SilenceCounts
  /\ unanswered = MostPings
  /\ ReadBeforeEnding => waiting = 0
  /\ skipped' = (skipped \/ waiting > 0)
  /\ Closes("quiet")
  /\ UNCHANGED <<signedIn, known, unanswered, strayed, revived>>

\* The owner says goodbye. What it sends then is a message like any other.
OwnerCloses ==
  /\ socket = "open"
  /\ LookBeforeSending => StillCounts
  /\ strayed' = (strayed \/ signedIn # Ours)
  /\ socket' = "closed"
  /\ line' = "none"
  /\ waiting' = 0
  /\ UNCHANGED <<signedIn, known, unanswered, reasons, revived, skipped>>

Next ==
  /\ ~strayed
  /\ ~revived
  /\ \/ SignInChanges
     \/ ServiceEndsTheSignIn
     \/ ServiceOpens
     \/ ServiceSays
     \/ NetworkDies
     \/ DeviceHasIt
     \/ OpeningFails
     \/ EndsWithTheSignIn
     \/ DeviceTells
     \/ DeviceSends
     \/ DevicePings
     \/ ServiceAnswersThePing
     \/ HearsTheEnd
     \/ GivesUpOnSilence
     \/ OwnerCloses

\* The device's own steps happen some day when they stay possible.
Spec ==
  /\ Init
  /\ [][Next]_vars
  /\ WF_vars(EndsWithTheSignIn)
  /\ WF_vars(DeviceTells)
  /\ WF_vars(DevicePings)
  /\ WF_vars(GivesUpOnSilence)

\* Must be reachable: a probe expects each to break.
NeverToldAfterItsEnd == ~(socket = "open" /\ line = "ended" /\ waiting > 0)
NeverQuiet == "quiet" \notin reasons
NeverOpenedLate == ~(socket = "opening" /\ line = "open" /\ signedIn = 2)

\* Nothing is told, sent or opened for a sign-in after it ended, or by another.
OnlyForItsSignIn == ~strayed

\* It closes once, for one reason, and nothing is told after that.
ClosedForGood ==
  /\ ~revived
  /\ \A one, other \in reasons : one = other

\* What had arrived before the service closed it is told first.
ArrivedIsTold == ~skipped

\* It asks only so often without an answer.
FewPings == unanswered <= MostPings

\* A line that died leaves the device something to do about it.
NeverStuck ==
  (socket = "open" /\ line = "dead") =>
    ENABLED (EndsWithTheSignIn \/ DevicePings \/ GivesUpOnSilence)

\* A line that died without saying so is given up on.
SilenceEnds == (socket = "open" /\ line = "dead") ~> (socket = "closed")

\* A closed socket keeps no connection.
NothingStaysOpen == socket = "closed" => line = "none"
====
