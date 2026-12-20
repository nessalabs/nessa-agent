---- MODULE VisitorWindows -----------------------------------------------------
\* Enterprise layer, ENT-4 PR 1: one person of home organization A holds
\* visitor sessions on resource organization B from two windows, each with its
\* own key and its own statement. A signs at the registry revision it reads,
\* so statements for an unchanged membership share a revision. A's registry
\* may move on and drop the person from a team while a statement signed
\* before that is still in hand, and any window can replay it within its
\* life. B keeps the newest statement it accepted for (A, person) until that
\* statement's issue time plus the longest life any statement may have,
\* whether or not a session is live on it, and every call uses the newest
\* statement's groups. B's roster lives in one process: a restart forgets it,
\* so B admits no visitor until every statement signed before the restart
\* has expired.
EXTENDS Integers, FiniteSets, TLC

Windows == {"w1", "w2"}

\* Design choices; a negative control is one edit.
KeepNewest == TRUE    \* FALSE: the newest statement is forgotten when the last session on it ends
KeepToMaxLife == TRUE \* FALSE: the newest is forgotten at its own expiry, which may be early
WarmUp == TRUE        \* FALSE: after a restart B admits visitors at once
RefuseOlder == TRUE   \* FALSE: B admits a statement older than the newest it kept
PersonGroups == TRUE  \* FALSE: each window calls with the groups of its own statement
PerWindow == TRUE     \* FALSE: one session per person, a new window replaces the first

VARIABLES
  reg,       \* A's registry revision                      owner: A
  epoch,     \* B's process generation, 0 or 1
  validFrom, \* statements signed in an earlier epoch have expired
  warming,   \* B is waiting out statements signed before its restart
  signed,    \* statements A signed: <<revision, epoch>>   in someone's hands
  session,   \* per window: "none", "live", "ended"        owner: B's visitor roster
  stmt,      \* per window: revision of its statement
  cause,     \* per window: end cause, "none" until ended
  newest,    \* newest revision B keeps for (A, person), 0 for none   owner: roster
  accepted,  \* ghost: statements B admitted
  stale,     \* ghost: a call used groups older than B accepted
  older      \* ghost: B admitted a statement older than one it accepted

vars == <<reg, epoch, validFrom, warming, signed, session, stmt, cause, newest,
          accepted, stale, older>>

Max(a, b) == IF a > b THEN a ELSE b
MaxOf(S) == IF S = {} THEN 0 ELSE CHOOSE m \in S : \A o \in S : m >= o
Valid(st) == st[2] >= validFrom
Kept == MaxOf({a[1] : a \in {a \in accepted : Valid(a)}})

Init ==
  /\ reg = 1 /\ epoch = 0 /\ validFrom = 0 /\ warming = FALSE
  /\ signed = {} /\ session = [w \in Windows |-> "none"]
  /\ stmt = [w \in Windows |-> 0] /\ cause = [w \in Windows |-> "none"]
  /\ newest = 0 /\ accepted = {} /\ stale = FALSE /\ older = FALSE

\* A's registry drops the person from a team.
RegistryMoves ==
  /\ reg = 1 /\ reg' = 2
  /\ UNCHANGED <<epoch, validFrom, warming, signed, session, stmt, cause,
                 newest, accepted, stale, older>>

\* A signs a statement at the revision it reads.
Sign ==
  /\ <<reg, epoch>> \notin signed
  /\ signed' = signed \cup {<<reg, epoch>>}
  /\ UNCHANGED <<reg, epoch, validFrom, warming, session, stmt, cause, newest,
                 accepted, stale, older>>

\* A window dials once with a statement still in its life, maybe an older
\* one replayed.
Admit(w, st) ==
  /\ session[w] = "none" /\ st \in signed /\ Valid(st)
  /\ WarmUp => ~warming
  /\ RefuseOlder => st[1] >= newest
  /\ session' = [v \in Windows |->
       IF v = w THEN "live"
       ELSE IF ~PerWindow /\ session[v] = "live" THEN "ended" ELSE session[v]]
  /\ cause' = [v \in Windows |->
       IF ~PerWindow /\ v # w /\ session[v] = "live" THEN "replaced" ELSE cause[v]]
  /\ stmt' = [stmt EXCEPT ![w] = st[1]]
  /\ newest' = Max(newest, st[1])
  /\ older' = (older \/ st[1] < Kept)
  /\ accepted' = accepted \cup {st}
  /\ UNCHANGED <<reg, epoch, validFrom, warming, signed, stale>>

LiveStatements(gone) == {stmt[v] : v \in {v \in Windows : v # gone /\ session[v] = "live"}}

\* The window closes its session.
Close(w) ==
  /\ session[w] = "live"
  /\ session' = [session EXCEPT ![w] = "ended"]
  /\ cause' = [cause EXCEPT ![w] = "closed"]
  /\ newest' = IF KeepNewest THEN newest ELSE MaxOf(LiveStatements(w))
  /\ UNCHANGED <<reg, epoch, validFrom, warming, signed, stmt, accepted, stale,
                 older>>

\* A short-lived newest statement reaches its own expiry while an older one
\* signed in the same epoch is still in its life.
ForgetEarly ==
  /\ ~KeepToMaxLife /\ newest > 0 /\ newest' = 0
  /\ UNCHANGED <<reg, epoch, validFrom, warming, signed, session, stmt, cause,
                 accepted, stale, older>>

\* B restarts: its roster is empty and every session ends.
Restart ==
  /\ epoch = 0 /\ epoch' = 1 /\ newest' = 0 /\ warming' = TRUE
  /\ session' = [w \in Windows |-> IF session[w] = "live" THEN "ended" ELSE session[w]]
  /\ cause' = [w \in Windows |-> IF session[w] = "live" THEN "restart" ELSE cause[w]]
  /\ UNCHANGED <<reg, validFrom, signed, stmt, accepted, stale, older>>

\* The longest statement life passes after the restart.
Warm ==
  /\ warming /\ warming' = FALSE /\ validFrom' = epoch
  /\ UNCHANGED <<reg, epoch, signed, session, stmt, cause, newest, accepted,
                 stale, older>>

\* A call on a live session.
Call(w) ==
  /\ session[w] = "live"
  /\ stale' = (stale \/ (IF PersonGroups THEN newest ELSE stmt[w]) < Kept)
  /\ UNCHANGED <<reg, epoch, validFrom, warming, signed, session, stmt, cause,
                 newest, accepted, older>>

Next ==
  \/ RegistryMoves \/ Sign \/ ForgetEarly \/ Restart \/ Warm
  \/ \E w \in Windows : Close(w) \/ Call(w) \/ \E st \in signed : Admit(w, st)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ reg \in 1..2 /\ epoch \in 0..1 /\ newest \in 0..2
  /\ session \in [Windows -> {"none", "live", "ended"}]

\* While B admits visitors, it keeps the newest statement it accepted that is
\* still in its life.
NewestSurvivesEnd == ~warming => newest >= Kept

\* Every call uses the groups of the newest statement B accepted for the
\* person, whichever window's statement it came on.
NewestGroupsOnly == ~stale

\* B admits no statement older than one it accepted that is still in its life.
DropsOlder == ~older

\* A second window never ends the first.
WindowsIndependent == \A w \in Windows : cause[w] # "replaced"

\* Reachability witnesses: each is broken on purpose by a probe.
NotBothLive == ~(\A w \in Windows : session[w] = "live")
NoSameRevisionPair == ~(\A w \in Windows : session[w] = "live" /\ stmt[w] = 1)
NoAdmitAfterRestart == ~(epoch = 1 /\ \E w \in Windows : session[w] = "live")
NoOlderLiveBesideNewer == ~(\E v, w \in Windows :
  session[v] = "live" /\ session[w] = "live" /\ stmt[v] < stmt[w])

Witness == TRUE
==============================================================================
