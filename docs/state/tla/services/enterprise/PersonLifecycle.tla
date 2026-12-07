---- MODULE PersonLifecycle ---------------------------------------------------
\* Enterprise layer, E0: who a person is across the enterprise. The
\* enterprise owns person ids, the (issuer, subject) bindings to them, each
\* person's standing (Active, Suspended, Removed) and the enterprise admins.
\* Every change commits as the next enterprise revision. An org holds a
\* signed view of those facts at some revision, applies a newer one at its
\* own pace, and may be handed an old one again.
\*
\* Offboarding is immediate. An enterprise admin asks to suspend or remove a
\* person; the request commits at once at the enterprise, which checks again
\* at commit that an Active enterprise admin remains. No org is asked first.
\* So an org can be left with no Active admin. Then an enterprise admin can
\* recover it: appoint an Active member of that org as its admin. The org
\* checks this against the revision the enterprise admin names, not its own
\* held view, and the enterprise audits it.
\*
\* Two Joined orgs and two people. o1 has admins pa and pb and serves pa: it
\* admits pa's sessions and signs visitor statements for pa. o2 has admin pb
\* and member pa. pa and pb are members of both orgs and are the enterprise
\* admins. pa may be suspended, put back, or removed; pb's standing never
\* changes. One (issuer, subject) pair k signs in for the first time at
\* either org or both at once; the enterprise mints its person id from n1, n2.
\* o1 is the org that lags: its view is a variable.
EXTENDS Integers, TLC

Orgs == {"o1", "o2"}
People == {"pa", "pb"}
NewIds == {"n1", "n2"}
Outs == {"suspended", "removed"}
None == "none"
MaxRev == 3

\* Design choices; a negative control is one edit.
CheckBound == TRUE          \* FALSE: the enterprise mints a new person for a pair it already bound
RemovedTerminal == TRUE     \* FALSE: a removed person is put back to Active
DropOlder == TRUE           \* FALSE: an org applies an older view over a newer one
EndOnApply == TRUE          \* FALSE: applying a view does not end sessions or vouching
CheckStanding == TRUE       \* FALSE: an org admits or vouches without checking its view
RecheckAtCommit == TRUE     \* FALSE: the last-enterprise-admin check is made only when asked
AllowRecover == TRUE        \* FALSE: no one can appoint an admin for an org that has none
RecoverWhenNone == TRUE     \* FALSE: recovery is allowed only while the org still has an admin
RecoverOnNamedRev == TRUE   \* FALSE: the org checks recovery against the view it holds

NoReq == [to |-> None]
NoView == [rev |-> 0, st |-> "active"]

VARIABLES
  rev,      \* enterprise revision                              owner: the enterprise
  st,       \* pa's standing                                    owner: the enterprise
  req,      \* [to]: a suspend or remove request not yet committed  owner: the enterprise
  eadm,     \* enterprise admins                                owner: the enterprise
  bound,    \* person bound to pair k, or None                  owner: the enterprise
  audit,    \* people appointed by a recover-admin action       owner: the enterprise
  vw,       \* [rev, st]: the view o1 applied                   owner: o1
  adm1,     \* o1's admins (o2's admin pb never changes)        owner: o1
  serve,    \* o1 serves pa: a live session, or statements it signs for pa  owner: o1
  res,      \* [Orgs -> person or None]: what k resolved to     owner: each org
  wentBack, \* ghost: o1 applied an older view than the one it held
  gone,     \* ghost: pa has been Removed
  refused   \* ghost: a request was refused at commit

vars == <<rev, st, req, eadm, bound, audit, vw, adm1, serve, res,
          wentBack, gone, refused>>

Members(o) == People
Admins(o) == IF o = "o1" THEN adm1 ELSE {"pb"}
Standing(p) == IF p = "pa" THEN st ELSE "active"
ViewActive == vw.st = "active"
ViewStanding(p) == IF p = "pa" THEN vw.st ELSE "active"

\* Another Active enterprise admin than p remains.
EAdminRemains(p) == \E q \in eadm \ {p} : Standing(q) = "active"

\* The org has no Active admin, by the enterprise's standing.
NoActiveAdmin(o) == \A a \in Admins(o) : Standing(a) # "active"

Init ==
  /\ rev = 0 /\ st = "active" /\ req = NoReq
  /\ eadm = People /\ bound = None /\ audit = {}
  /\ vw = NoView /\ adm1 = People /\ serve = FALSE
  /\ res = [o \in Orgs |-> None]
  /\ wentBack = FALSE /\ gone = FALSE /\ refused = FALSE

Org == <<vw, adm1, serve, res, wentBack>>

\* ---- the enterprise ----

\* An enterprise admin asks to suspend or remove pa, reading the current
\* revision. No org is asked.
Ask(to) ==
  /\ rev < MaxRev /\ req = NoReq
  /\ IF to = "suspended" THEN st = "active" ELSE st # "removed"
  /\ "pa" \in eadm => EAdminRemains("pa")
  /\ req' = [to |-> to]
  /\ UNCHANGED <<rev, st, eadm, bound, audit, gone, refused>> /\ UNCHANGED Org

\* The request commits as the next revision, unless pa is now the last
\* Active enterprise admin.
Commit ==
  /\ req # NoReq
  /\ req' = NoReq
  /\ IF RecheckAtCommit /\ "pa" \in eadm /\ ~EAdminRemains("pa") THEN
       /\ refused' = TRUE
       /\ UNCHANGED <<rev, st, gone>>
     ELSE
       /\ rev' = rev + 1 /\ st' = req.to
       /\ gone' = (gone \/ req.to = "removed")
       /\ UNCHANGED refused
  /\ UNCHANGED <<eadm, bound, audit>> /\ UNCHANGED Org

Reinstate ==
  /\ rev < MaxRev /\ req = NoReq
  /\ st = "suspended" \/ (~RemovedTerminal /\ st = "removed")
  /\ rev' = rev + 1 /\ st' = "active"
  /\ UNCHANGED <<req, eadm, bound, audit, gone, refused>> /\ UNCHANGED Org

\* An enterprise admin stops being one. The last Active one cannot.
EDemote(p) ==
  /\ rev < MaxRev /\ p \in eadm /\ EAdminRemains(p)
  /\ rev' = rev + 1 /\ eadm' = eadm \ {p}
  /\ UNCHANGED <<st, req, bound, audit, gone, refused>> /\ UNCHANGED Org

\* First sign-in of pair k at org o asks the enterprise, which decides in
\* one step: an existing binding is returned, else a new id is minted. A
\* bind commits its own revision; the model leaves it off `rev` because no
\* view in the model carries bindings, so it would only add states.
SignIn(o) ==
  /\ res[o] = None
  /\ IF CheckBound /\ bound # None THEN
       /\ res' = [res EXCEPT ![o] = bound]
       /\ UNCHANGED bound
     ELSE
       /\ LET n == CHOOSE n \in NewIds : n # bound
          IN bound' = n /\ res' = [res EXCEPT ![o] = n]
  /\ UNCHANGED <<rev, st, req, eadm, audit, vw, adm1, serve, wentBack, gone, refused>>

\* ---- recover an org's admin ----

\* Enterprise admin e appoints q, an Active member of org o, as o's admin.
\* The org checks that it has no Active admin at the revision e names (the
\* current one), and the enterprise audits the appointment. Only o1's roles
\* change in the model.
Recover(o, e, q) ==
  /\ AllowRecover /\ o = "o1"
  /\ e \in eadm /\ Standing(e) = "active"
  /\ q \in Members(o) \ Admins(o) /\ Standing(q) = "active"
  /\ LET none == IF RecoverOnNamedRev THEN NoActiveAdmin(o)
                 ELSE \A a \in Admins(o) : ViewStanding(a) # "active"
     IN IF RecoverWhenNone THEN none ELSE ~none
  /\ adm1' = adm1 \cup {q}
  /\ audit' = audit \cup {q}
  /\ UNCHANGED <<rev, st, req, eadm, bound, vw, serve, res, wentBack, gone, refused>>

RecoverEnabled(o) == ENABLED (\E e \in People, q \in People : Recover(o, e, q))

\* ---- the orgs ----

\* A signed view reaches o1: the enterprise's current one, or the first one
\* again. With DropOlder, o1 keeps only a newer one.
Apply(v) ==
  /\ v.rev # vw.rev
  /\ DropOlder => v.rev > vw.rev
  /\ vw' = v
  /\ wentBack' = (wentBack \/ v.rev < vw.rev)
  /\ IF EndOnApply /\ v.st # "active" THEN serve' = FALSE ELSE UNCHANGED serve
  /\ UNCHANGED <<rev, st, req, eadm, bound, audit, adm1, res, gone, refused>>

Current == [rev |-> rev, st |-> st]

\* o1 demotes one of its admins; it keeps another its view shows Active.
\* Only pb is demoted in the model, which is what leaves pa as o1's last admin.
Demote(p) ==
  /\ p \in adm1
  /\ \E q \in adm1 \ {p} : ViewStanding(q) = "active"
  /\ adm1' = adm1 \ {p}
  /\ UNCHANGED <<rev, st, req, eadm, bound, audit, vw, serve, res,
                 wentBack, gone, refused>>

\* o1 admits a session for pa as its member, or signs a visitor statement
\* for pa toward another org. Both take the same check, so one step.
Admit ==
  /\ ~serve /\ (CheckStanding => ViewActive)
  /\ serve' = TRUE
  /\ UNCHANGED <<rev, st, req, eadm, bound, audit, vw, adm1, res,
                 wentBack, gone, refused>>

\* ---- rules ----

\* Pair k resolves to at most one person, and every org that resolved it
\* resolved it to that person.
OneBindingOnePerson == \A o \in Orgs : res[o] \in {None, bound}

\* Once pa is Removed, pa stays Removed.
RemovedIsTerminal == gone => st = "removed"

\* An org whose view has pa out of Active admits no session for pa and
\* vouches for pa no more. (This covers Suspended too.)
RemovedNotAdmitted == ~ViewActive => ~serve

\* Whenever a Joined org has an Active member but no Active admin, an
\* enterprise admin can appoint one.
OrgAdminRecoverable ==
  \A o \in Orgs :
    ((\E q \in Members(o) : Standing(q) = "active") /\ NoActiveAdmin(o))
    => RecoverEnabled(o)

\* The enterprise keeps an Active enterprise admin.
EnterpriseKeepsAnAdmin == \E p \in eadm : Standing(p) = "active"

\* An org never applies an older revision over a newer one.
StandingNeverGoesBack == ~wentBack

TypeOK ==
  /\ rev \in 0..MaxRev + 1
  /\ st \in {"active"} \cup Outs
  /\ req = NoReq \/ req.to \in Outs
  /\ eadm \subseteq People /\ audit \subseteq People
  /\ bound \in NewIds \cup {None}
  /\ adm1 \subseteq People
  /\ vw.rev \in 0..rev
  /\ \A o \in Orgs : res[o] \in NewIds \cup {None}
  /\ serve \in BOOLEAN

Healthy ==
  /\ OneBindingOnePerson /\ RemovedIsTerminal /\ RemovedNotAdmitted
  /\ EnterpriseKeepsAnAdmin /\ StandingNeverGoesBack

Next ==
  /\ Healthy
  /\ \/ \E to \in Outs : Ask(to)
     \/ Commit \/ Reinstate
     \/ EDemote("pb") \/ Demote("pb")
     \/ \E o \in Orgs : SignIn(o)
     \/ \E e \in People, q \in People : Recover("o1", e, q)
     \/ Apply(Current) \/ Apply(NoView)
     \/ Admit

Spec == Init /\ [][Next]_vars

\* Witnesses (each must be breakable).
NoRemoval == st # "removed"
NoReinstate == ~(st = "active" /\ vw.st = "suspended")
NoBothBound == ~(\A o \in Orgs : res[o] # None)
NoLaggingSession == ~(st # "active" /\ serve)
NoRemovalAfterDemote == ~(st = "removed" /\ adm1 = {"pa"})
NoEDemote == eadm = People
NoOrphanOrg == ~NoActiveAdmin("o1")
NoRecover == audit = {}
NoRefusedAtCommit == ~refused

Witness == TRUE
=============================================================================
