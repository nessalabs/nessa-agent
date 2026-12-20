---- MODULE VisitorEndRace -----------------------------------------------------
\* Enterprise layer, ENT-4 PR 1: resource organization B ends a visitor
\* session when a fact it rests on goes, while those facts change outside the
\* visitor roster's lock. The facts: what B's held view says (signer a Joined
\* sibling, person an Active member of it, signer's sharing in), B's own
\* sharing out and the subject still reaching the person, folded into one
\* flag, and B's offer to the subject (revision, live, withdrawal mark). The
\* offer revision rises only when the offer goes from withdrawn to live, so a
\* further share to a subject already offered changes nothing here. A writer
\* changes a fact and then wakes the sweep. Admission, refresh and the sweep
\* take the roster's one transition lock; each call and push frame asks the
\* gate. One window, which dials once. The view's age is VisitorAgeTimer.
EXTENDS Integers, TLC

MaxRev == 2

\* Design choices; a negative control is one edit.
WriteThenWake == TRUE    \* FALSE: a writer wakes the sweep before it writes
SweepLocked == TRUE      \* FALSE: the sweep reads the sessions outside the lock
GateCalls == TRUE        \* FALSE: a call is not checked against the facts
GatePushes == TRUE       \* FALSE: a push is not checked against the facts
GateRecordsNoEnd == TRUE \* FALSE: the gate also records an end it sees
RefreshKeepsDial == TRUE \* FALSE: a refresh checks and moves to the newest live offer revision
CauseFromRead == TRUE    \* FALSE: the sweep names the cause from the facts when it ends

VARIABLES
  viewOk,    \* the held view, B's rule and the subject support the session
  offerRev,  \* B's offer revision to the subject     owner: B's offer ledger
  offerLive, \* that offer is live                    owner: B's offer ledger
  mark,      \* B's withdrawal mark, 0 for none       owner: B's offer ledger
  writer,    \* "idle" or the kind of write half done
  wake,      \* the sweep is woken                     owner: the wake channel
  lock,      \* "free", "admit" or "sweep"             owner: the visitor roster
  adm,       \* offer revision of an admission past its check, 0 for none
  swept,     \* the cause the sweep read, "none" when it read no failure
  session,   \* "none", "live", "ended"               owner: the visitor roster
  dialed,    \* offer revision the session rests on
  first,     \* ghost: offer revision the window dialed
  cause,     \* recorded end cause, "none" until ended
  records,   \* end records written
  denied,    \* ghost: the gate refused a frame
  bad,       \* ghost: a gate decision admitted a frame on a removed fact
  misnamed   \* ghost: an end record named a cause the sweep did not read

vars == <<viewOk, offerRev, offerLive, mark, writer, wake, lock, adm, swept,
          session, dialed, first, cause, records, denied, bad, misnamed>>

OfferOk(d) == offerLive /\ mark < d
Ok == viewOk /\ OfferOk(dialed)
Cause == IF ~viewOk THEN "view" ELSE "offer"

Facts == <<viewOk, offerRev, offerLive, mark>>
Roster == <<lock, adm, swept, session, dialed, first, cause, records, denied,
            bad, misnamed>>

Init ==
  /\ viewOk = TRUE /\ offerRev = 1 /\ offerLive = TRUE /\ mark = 0
  /\ writer = "idle" /\ wake = FALSE /\ lock = "free" /\ adm = 0
  /\ swept = "none" /\ session = "none" /\ dialed = 0 /\ first = 0
  /\ cause = "none" /\ records = 0 /\ denied = FALSE /\ bad = FALSE
  /\ misnamed = FALSE

CanWrite(k) ==
  CASE k = "view" -> viewOk
    [] k = "withdraw" -> offerLive
    [] k = "share" -> ~offerLive /\ offerRev < MaxRev

DoWrite(k) ==
  CASE k = "view" -> viewOk' = FALSE /\ UNCHANGED <<offerRev, offerLive, mark>>
    [] k = "withdraw" -> /\ offerLive' = FALSE /\ mark' = offerRev
                         /\ UNCHANGED <<viewOk, offerRev>>
    [] k = "share" -> /\ offerRev' = offerRev + 1 /\ offerLive' = TRUE
                      /\ UNCHANGED <<viewOk, mark>>

WriteBegin(k) ==
  /\ writer = "idle" /\ CanWrite(k)
  /\ IF WriteThenWake THEN DoWrite(k) /\ UNCHANGED wake
     ELSE wake' = TRUE /\ UNCHANGED Facts
  /\ writer' = k
  /\ UNCHANGED Roster

WriteEnd ==
  /\ writer # "idle"
  /\ IF WriteThenWake THEN wake' = TRUE /\ UNCHANGED Facts
     ELSE DoWrite(writer) /\ UNCHANGED wake
  /\ writer' = "idle"
  /\ UNCHANGED Roster

\* The window dials once, naming an offer revision it read, maybe stale.
\* B opens it only for a live offer with no withdrawal at or above it.
Admit(d) ==
  /\ lock = "free" /\ session = "none" /\ adm = 0 /\ d \in 1..offerRev
  /\ viewOk /\ offerLive /\ mark < d
  /\ lock' = "admit" /\ adm' = d
  /\ UNCHANGED <<viewOk, offerRev, offerLive, mark, writer, wake, swept,
                 session, dialed, first, cause, records, denied, bad, misnamed>>

\* The checked admission is held; a fact may have gone since the check.
Hold ==
  /\ adm > 0
  /\ session' = "live" /\ dialed' = adm /\ first' = adm
  /\ lock' = "free" /\ adm' = 0
  /\ UNCHANGED <<viewOk, offerRev, offerLive, mark, writer, wake, swept, cause,
                 records, denied, bad, misnamed>>

\* The window refreshes its statement under the lock. A refresh of a session
\* whose facts went ends it; it never moves the session to another offer.
Refresh ==
  /\ lock = "free" /\ session = "live"
  /\ IF IF RefreshKeepsDial THEN Ok ELSE viewOk /\ offerLive
       THEN /\ dialed' = IF RefreshKeepsDial THEN dialed ELSE offerRev
            /\ UNCHANGED <<session, cause, records>>
       ELSE /\ session' = "ended" /\ cause' = Cause /\ records' = records + 1
            /\ UNCHANGED dialed
  /\ UNCHANGED <<viewOk, offerRev, offerLive, mark, writer, wake, lock, adm,
                 swept, first, denied, bad, misnamed>>

\* The window closes its session; the sweep may be racing it.
Close ==
  /\ session = "live"
  /\ session' = "ended" /\ cause' = "closed" /\ records' = records + 1
  /\ UNCHANGED <<viewOk, offerRev, offerLive, mark, writer, wake, lock, adm,
                 swept, dialed, first, denied, bad, misnamed>>

\* The woken sweep reads whether the session lost a fact, and why.
SweepRead ==
  /\ wake /\ swept = "none" /\ lock # "sweep"
  /\ IF SweepLocked THEN lock = "free" /\ lock' = "sweep" ELSE UNCHANGED lock
  /\ wake' = FALSE
  /\ swept' = IF session = "live" /\ ~Ok THEN Cause ELSE "none"
  /\ UNCHANGED <<viewOk, offerRev, offerLive, mark, writer, adm, session,
                 dialed, first, cause, records, denied, bad, misnamed>>

\* The sweep ends what it read, once.
SweepEnd ==
  /\ lock = "sweep" \/ (~SweepLocked /\ swept # "none")
  /\ IF swept # "none" /\ session = "live"
       THEN LET named == IF CauseFromRead THEN swept ELSE Cause IN
            /\ session' = "ended" /\ records' = records + 1 /\ cause' = named
            /\ misnamed' = (misnamed \/ named # swept)
       ELSE UNCHANGED <<session, records, cause, misnamed>>
  /\ swept' = "none"
  /\ lock' = IF lock = "sweep" THEN "free" ELSE lock
  /\ UNCHANGED <<viewOk, offerRev, offerLive, mark, writer, wake, adm, dialed,
                 first, denied, bad>>

\* The gate decides one call or push frame on the live session. A refusal is
\* journaled as denied; only the sweep records an end.
Act(kind) ==
  /\ session = "live"
  /\ LET gated == IF kind = "call" THEN GateCalls ELSE GatePushes IN
     IF gated /\ ~Ok
       THEN /\ denied' = TRUE
            /\ records' = IF GateRecordsNoEnd THEN records ELSE records + 1
            /\ UNCHANGED bad
       ELSE /\ bad' = (bad \/ ~Ok)
            /\ UNCHANGED <<records, denied>>
  /\ UNCHANGED <<viewOk, offerRev, offerLive, mark, writer, wake, lock, adm,
                 swept, session, dialed, first, cause, misnamed>>

Next ==
  \/ \E k \in {"view", "withdraw", "share"} : WriteBegin(k)
  \/ WriteEnd \/ Hold \/ Refresh \/ Close \/ SweepRead \/ SweepEnd
  \/ \E k \in {"call", "push"} : Act(k)
  \/ \E d \in 1..MaxRev : Admit(d)

Spec == Init /\ [][Next]_vars

Bounded == records <= 2

TypeOK ==
  /\ viewOk \in BOOLEAN /\ offerRev \in 1..MaxRev /\ offerLive \in BOOLEAN
  /\ mark \in 0..MaxRev /\ wake \in BOOLEAN
  /\ session \in {"none", "live", "ended"}

Quiet == writer = "idle" /\ ~wake /\ lock = "free" /\ adm = 0 /\ swept = "none"

\* No gate decision admits a frame on a session whose facts are gone.
NoActOnRemovedFact == ~bad

\* Once writers and sweep are quiet, the live session has its facts.
NoSessionPastSweep == Quiet => (session = "live" => Ok)

\* The session's end is recorded once.
EndedOnce == records <= 1

\* A withdrawal at or above the revision the window dialed ends the session:
\* no refresh moves it onto a later offer.
NoRescue == Quiet => (session = "live" => mark < first)

\* An end record names the cause the sweep read.
RecordedCauseWasRead == ~misnamed

\* Reachability witnesses: each is broken on purpose by a probe.
NoOfferEnd == cause # "offer"
NoViewEnd == cause # "view"
NoDenied == ~denied
NoCloseWhileSwept == ~(cause = "closed" /\ swept # "none")
NoDialAfterRemade == ~(session = "live" /\ first = 2)

Witness == TRUE
==============================================================================
