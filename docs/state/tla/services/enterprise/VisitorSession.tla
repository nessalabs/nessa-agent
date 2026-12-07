---------------- MODULE VisitorSession ----------------
\* Finite safety abstraction of resource org B admitting a visitor: a person
\* of sibling org A who opens work B shared with them. A, the home org, signs
\* a short statement naming the person and the org it is toward. B's roster
\* admits the session only against B's own held view of the enterprise.
\*
\* Authorities, each read where it is used and never copied:
\* - the enterprise: whether A is Joined (`aLeftAt`), whether p is an
\*   Active member of A (`pGoneAt`) and A's published sharing_in
\*   (`aInOffAt`), each stamped with the revision that ended it (0 = still
\*   true);
\* - B's held view: the enterprise facts as of revision `bRev`, and whether
\*   that view is past its maximum age (`bStale`);
\* - B's own policy: `bOut` (sharing_out), read by B at admission;
\* - A's own policy: its sharing_in, which A reads from itself when it
\*   signs and which reaches B only through B's view;
\* - A's held view (`aView`), read only when A signs: "behind" does not
\*   list B as Joined yet, "fresh" lists it, "stale" lists it but is past
\*   its maximum age;
\* - A's registry, at revision `aReg`. Revision 1 has p in a team of A;
\*   revision 2 drops p from it. A statement carries the revision it was
\*   signed at;
\* - B's roster: the one visitor session (`sess`), which keeps the statement
\*   it was admitted on and the principal B gave it, and the newest
\*   registry revision B accepted for (A, p) (`bNewest`).
\*
\* People: p is a member of A and also of B. q is a member of B only.
\* Orgs: A and C are siblings of B. E is outside the enterprise and signs
\* whatever it likes. A may also misbehave: it signs for q, who is not its
\* member, and it signs for p claiming p is B's own person. A statement A
\* signed for p toward C can be replayed at B.
\* Time moves in ticks; a statement lives `Life` ticks from its signing.
\* A's registry moves only while the enterprise has made no change, and the
\* enterprise makes none after it: B's newest-statement check reads nothing
\* from its view. Once it has moved, a statement A signed at revision 1 can
\* be handed to B at any time.

EXTENDS Naturals

Life == 1
Signers == {"A", "E"}
People == {"p", "q"}
Targets == {"B", "C"}
PrincipalOrgs == {"A", "B", "E"}
Claims == {"A", "B"}
BMembers == {"p", "q"}

\* Guards a negative control turns off.
CheckSignerJoined == TRUE
CheckSignerSharingIn == TRUE
CheckEndOnHomeSharingOff == TRUE
CheckMemberOfSigner == TRUE
CheckQualifyBySigner == TRUE
CheckExpiry == TRUE
CheckExpiryCloses == TRUE
CheckTarget == TRUE
CheckViewFresh == TRUE
CheckStaleCloses == TRUE
CheckSharingOut == TRUE
CheckEndOnView == TRUE
CheckEndOnSharingOff == TRUE
CheckHomeSharing == TRUE
CheckHomeView == TRUE
CheckNewest == TRUE
CheckHomeFresh == TRUE

VARIABLES aLeftAt, pGoneAt, aInOffAt, bRev, bStale, bOut, aView, sig,
          sess, late, lateIn, homeBad, aReg, bNewest, staleSign

vars == <<aLeftAt, pGoneAt, aInOffAt, bRev, bStale, bOut, aView, sig,
          sess, late, lateIn, homeBad, aReg, bNewest, staleSign>>

ext == <<aReg, bNewest, staleSign>>

\* The enterprise's newest revision: one per change it committed.
Rev == (IF aLeftAt = 0 THEN 0 ELSE 1) + (IF pGoneAt = 0 THEN 0 ELSE 1)
       + (IF aInOffAt = 0 THEN 0 ELSE 1)

\* A's own sharing_in, as A reads it when it signs.
aIn == aInOffAt = 0

\* What a view at revision r says. A view keeps the member rows it had for
\* an org after that org leaves, so the signer check is not implied by the
\* member check.
ViewJoined(o, r) == o = "A" /\ (aLeftAt = 0 \/ aLeftAt > r)
ViewMember(o, x, r) ==
  \/ o = "A" /\ x = "p" /\ (pGoneAt = 0 \/ pGoneAt > r)
  \/ o = "B" /\ x \in BMembers
ViewSharingIn(o, r) == o = "A" /\ (aInOffAt = 0 \/ aInOffAt > r)

\* `claims` is the org the statement itself says the person belongs to. An
\* honest signer claims itself; B never reads it.
NoStmt == [has |-> FALSE, signer |-> "A", person |-> "p", claims |-> "A",
           toward |-> "B", age |-> 0]
Stmt == [has: BOOLEAN, signer: Signers, person: People, claims: Claims,
         toward: Targets, age: 0..Life]

NoSess == [has |-> FALSE, signer |-> "A", person |-> "p", org |-> "A",
           toward |-> "B", age |-> 0, sj |-> TRUE, mem |-> TRUE, out |-> TRUE,
           hin |-> TRUE, reg |-> 1]
Sess == [has: BOOLEAN, signer: Signers, person: People, org: PrincipalOrgs,
         toward: Targets, age: 0..Life, sj: BOOLEAN, mem: BOOLEAN,
         out: BOOLEAN, hin: BOOLEAN, reg: 1..2]

TypeOK ==
  /\ aLeftAt \in 0..3 /\ pGoneAt \in 0..3 /\ aInOffAt \in 0..3
  /\ bRev \in 0..3 /\ bStale \in BOOLEAN /\ bOut \in BOOLEAN
  /\ aView \in {"behind", "fresh", "stale"} /\ sig \in Stmt /\ sess \in Sess
  /\ late \in BOOLEAN /\ lateIn \in BOOLEAN /\ homeBad \in BOOLEAN
  /\ aReg \in 1..2 /\ bNewest \in 1..2 /\ staleSign \in BOOLEAN

Init ==
  /\ aLeftAt = 0 /\ pGoneAt = 0 /\ aInOffAt = 0 /\ bRev = 0
  /\ bStale = FALSE /\ bOut = TRUE /\ aView = "behind"
  /\ sig = NoStmt /\ sess = NoSess
  /\ late = FALSE /\ lateIn = FALSE /\ homeBad = FALSE
  /\ aReg = 1 /\ bNewest = 1 /\ staleSign = FALSE

\* The enterprise commits A leaving, p no longer an Active member of A
\* (removed from A, or Suspended or Removed as a person), or A's newer
\* publication with sharing_in Off. A turns its own sharing_in Off at once;
\* nothing reaches B until B applies a view.
ALeaves ==
  /\ aReg = 1
  /\ aLeftAt = 0 /\ aLeftAt' = Rev + 1
  /\ UNCHANGED <<pGoneAt, aInOffAt, bRev, bStale, bOut, aView, sig, sess,
                 late, lateIn, homeBad>>
  /\ UNCHANGED ext

PGone ==
  /\ aReg = 1
  /\ pGoneAt = 0 /\ pGoneAt' = Rev + 1
  /\ UNCHANGED <<aLeftAt, aInOffAt, bRev, bStale, bOut, aView, sig, sess,
                 late, lateIn, homeBad>>
  /\ UNCHANGED ext

SetInOff ==
  /\ aReg = 1
  /\ aInOffAt = 0 /\ aInOffAt' = Rev + 1
  /\ UNCHANGED <<aLeftAt, pGoneAt, bRev, bStale, bOut, aView, sig, sess,
                 late, lateIn, homeBad>>
  /\ UNCHANGED ext

\* The facts a session rests on, read from a view at revision r.
Rests(s, r) == ViewJoined(s.signer, r) /\ ViewMember(s.signer, s.person, r)

\* B applies a newer view, or a fresh copy of the newest one. A view older
\* than the held one is dropped. A session whose signer or person the new
\* view no longer supports, or whose signer's sharing_in it shows Off, ends
\* in the same step.
ApplyView(r) ==
  /\ r \in bRev..Rev
  /\ r > bRev \/ (r = Rev /\ bStale)
  /\ bRev' = r
  /\ bStale' = (IF r = Rev THEN FALSE ELSE bStale)
  /\ sess' = (IF \/ CheckEndOnView /\ sess.has /\ ~Rests(sess, r)
                 \/ CheckEndOnHomeSharingOff /\ sess.has
                      /\ ~ViewSharingIn(sess.signer, r)
                THEN NoSess ELSE sess)
  /\ late' = (late \/ (sess'.has /\ (~Rests(sess', r)
                                     \/ ~ViewSharingIn(sess'.signer, r))))
  /\ lateIn' = (lateIn \/ (sess'.has /\ ~ViewSharingIn(sess'.signer, r)))
  /\ UNCHANGED <<aLeftAt, pGoneAt, aInOffAt, bOut, aView, sig, homeBad>>
  /\ UNCHANGED ext

\* B's held view passes its maximum age: B stops all cross-org work, the
\* live visitor sessions included.
ViewAges ==
  /\ ~bStale /\ bStale' = TRUE
  /\ sess' = (IF CheckStaleCloses THEN NoSess ELSE sess)
  /\ late' = (late \/ sess'.has)
  /\ UNCHANGED <<aLeftAt, pGoneAt, aInOffAt, bRev, bOut, aView, sig,
                 lateIn, homeBad>>
  /\ UNCHANGED ext

\* B turns its sharing_out Off. It is B's own fact, so the session ends in
\* the same step.
SetOutOff ==
  /\ bOut /\ bOut' = FALSE
  /\ sess' = (IF CheckEndOnSharingOff THEN NoSess ELSE sess)
  /\ late' = (late \/ sess'.has)
  /\ UNCHANGED <<aLeftAt, pGoneAt, aInOffAt, bRev, bStale, aView, sig,
                 lateIn, homeBad>>
  /\ UNCHANGED ext

\* A applies a view that lists B as Joined.
ASeesB ==
  /\ aView = "behind" /\ aView' = "fresh"
  /\ UNCHANGED <<aLeftAt, pGoneAt, aInOffAt, bRev, bStale, bOut, sig, sess,
                 late, lateIn, homeBad>>
  /\ UNCHANGED ext

AViewLists(t) == IF t = "B" THEN aView # "behind" ELSE TRUE

\* A's held view passes its maximum age, or a fresh copy reaches A.
AViewAges ==
  /\ aView = "fresh" /\ aView' = "stale"
  /\ UNCHANGED <<aLeftAt, pGoneAt, aInOffAt, bRev, bStale, bOut, sig, sess,
                 late, lateIn, homeBad>>
  /\ UNCHANGED ext

ARefresh ==
  /\ aView = "stale" /\ aView' = "fresh"
  /\ UNCHANGED <<aLeftAt, pGoneAt, aInOffAt, bRev, bStale, bOut, sig, sess,
                 late, lateIn, homeBad>>
  /\ UNCHANGED ext

\* A's registry moves to revision 2, which drops p from A's team. No
\* statement A signed at revision 1 is live in A's latest slot; one may
\* still be in someone's hands (see Replayed).
ADropsTeam ==
  /\ aReg = 1 /\ Rev = 0 /\ ~(sig.has /\ sig.age < Life)
  /\ aReg' = 2
  /\ UNCHANGED <<aLeftAt, pGoneAt, aInOffAt, bRev, bStale, bOut, aView, sig,
                 sess, late, lateIn, homeBad, bNewest, staleSign>>

\* A signs a statement for its member p toward org t. A may be behind the
\* enterprise (it signs even after it left or p was removed); its own rule
\* is the only thing it is trusted to hold.
Sign(t) ==
  /\ CheckHomeSharing => aIn
  /\ CheckHomeView => AViewLists(t)
  /\ CheckHomeFresh => aView # "stale"
  /\ sig' = [has |-> TRUE, signer |-> "A", person |-> "p", claims |-> "A",
             toward |-> t, age |-> 0]
  /\ homeBad' = (homeBad \/ (t = "B" /\ (~aIn \/ ~AViewLists(t))))
  /\ staleSign' = (staleSign \/ aView = "stale")
  /\ UNCHANGED <<aLeftAt, pGoneAt, aInOffAt, bRev, bStale, bOut, aView,
                 sess, late, lateIn, aReg, bNewest>>

\* Statements anyone can hand to B at any time: E, outside the enterprise,
\* vouches for p or q as A's people; A vouches for q, who is B's member and
\* not A's; A vouches for its member p and claims p is B's own person.
Forged ==
  {[has |-> TRUE, signer |-> "E", person |-> x, claims |-> "A",
    toward |-> "B", age |-> 0] : x \in People}
  \cup {[has |-> TRUE, signer |-> "A", person |-> "q", claims |-> "A",
         toward |-> "B", age |-> 0],
        [has |-> TRUE, signer |-> "A", person |-> "p", claims |-> "B",
         toward |-> "B", age |-> 0],
        [has |-> TRUE, signer |-> "A", person |-> "p", claims |-> "A",
         toward |-> "C", age |-> 0]}

\* A statement A signed for p toward B at registry revision 1, kept by
\* someone and handed to B after the registry moved.
Replayed == [has |-> TRUE, signer |-> "A", person |-> "p", claims |-> "A",
             toward |-> "B", age |-> 0]

\* The registry revision a statement carries. A signs at its current one.
RegOf(s, replay) == IF replay THEN 1 ELSE IF s.signer = "A" THEN aReg ELSE 1

\* What B checks, all against its own held view and its own policy.
Accepts(s) ==
  /\ s.has
  /\ CheckSignerJoined => ViewJoined(s.signer, bRev)
  /\ CheckMemberOfSigner => ViewMember(s.signer, s.person, bRev)
  /\ CheckSignerSharingIn => ViewSharingIn(s.signer, bRev)
  /\ CheckExpiry => s.age < Life
  /\ CheckTarget => s.toward = "B"
  /\ CheckViewFresh => ~bStale
  /\ CheckSharingOut => bOut

\* B keeps the newest registry revision it accepted for A's p and refuses
\* an older one.
Newest(s, g) ==
  CheckNewest /\ s.signer = "A" /\ s.person = "p" => g >= bNewest

\* The principal `org:<signer>/<person>` is qualified by the org whose key
\* signed, never by what the statement claims.
PrincipalOrg(s) == IF CheckQualifyBySigner THEN s.signer ELSE s.claims

\* A statement is handed to B: A's latest (perhaps late), one A signed
\* toward C, a forged one, or one A signed before its registry moved.
\* B admits the session only if it accepts it.
Admit ==
  /\ \E s \in {sig} \cup Forged \cup (IF aReg = 2 THEN {Replayed} ELSE {}),
       replay \in BOOLEAN :
       LET g == RegOf(s, replay) IN
       /\ replay => aReg = 2 /\ s = Replayed
       /\ Accepts(s)
       /\ Newest(s, g)
       /\ sess' = [has |-> TRUE, signer |-> s.signer, person |-> s.person,
                   org |-> PrincipalOrg(s), toward |-> s.toward,
                   age |-> s.age,
                   sj |-> ViewJoined(s.signer, bRev),
                   mem |-> ViewMember(s.signer, s.person, bRev),
                   out |-> bOut,
                   hin |-> ViewSharingIn(s.signer, bRev), reg |-> g]
       /\ bNewest' = (IF s.signer = "A" /\ s.person = "p" /\ g > bNewest
                      THEN g ELSE bNewest)
  /\ UNCHANGED <<aLeftAt, pGoneAt, aInOffAt, bRev, bStale, bOut, aView, sig,
                 late, lateIn, homeBad, aReg, staleSign>>

\* A signed statement stays in its holder's hands after it expires.
Kept(s) == IF s.has /\ s.age < Life THEN [s EXCEPT !.age = @ + 1] ELSE s

Aged(s) ==
  IF ~s.has THEN s
  ELSE IF s.age + 1 < Life THEN [s EXCEPT !.age = @ + 1]
  ELSE IF CheckExpiryCloses THEN NoSess
  ELSE [s EXCEPT !.age = Life]

\* Time passes. A session whose statement expires ends.
Tick ==
  /\ (sig.has /\ sig.age < Life) \/ sess.has
  /\ sig' = Kept(sig)
  /\ sess' = Aged(sess)
  /\ UNCHANGED <<aLeftAt, pGoneAt, aInOffAt, bRev, bStale, bOut, aView,
                 late, lateIn, homeBad>>
  /\ UNCHANGED ext

\* ---- rules ----

\* Every admitted session was signed by an org B's view listed as Joined.
SignerIsJoinedSibling == sess.has => sess.sj

\* ... for a person B's view listed as an Active member of that signer.
VouchedPersonIsMemberOfSigner == sess.has => sess.mem

\* A visitor's principal is qualified by its signer, so it is never one of
\* B's member principals and never one of another org's.
NoSpeakingForOthers ==
  sess.has => /\ sess.org = sess.signer
              /\ sess.org # "B"

NoSessionPastExpiry == sess.has => sess.age < Life

StatementOnlyForItsTarget == sess.has => sess.toward = "B"

\* No session outlives its cause: B applies a view in which the signer is
\* not Joined, the person is not an Active member of it, or the signer's
\* sharing_in is Off; B turns its sharing_out Off; or B's view passes its
\* maximum age. Each ends the session in the same step.
SessionEndsWithItsCause == ~late

\* A never signs toward B while its sharing_in is Off or its view does not
\* list B as Joined.
HomeOrgRuleHolds == ~homeBad

StaleViewAdmitsNoVisitor == sess.has => ~bStale

\* B admits only while its own sharing_out is On.
ResourceOrgRuleHolds == sess.has => sess.out

\* B also reads the signer's sharing_in from its view: it admits only while
\* that view shows it On, and ends the session once a view shows it Off.
ResourceOrgSeesHomeRule == (sess.has => sess.hin) /\ ~lateIn

\* No live session rests on a statement older than the newest B accepted
\* for that signer and person, so a replayed statement cannot bring back a
\* team membership A's registry dropped.
NewestStatementWins ==
  sess.has /\ sess.signer = "A" /\ sess.person = "p" => sess.reg >= bNewest

\* A signs only while its own held view is within its maximum age.
VouchNeedsFreshView == ~staleSign

Healthy ==
  /\ SignerIsJoinedSibling /\ VouchedPersonIsMemberOfSigner
  /\ NoSpeakingForOthers /\ NoSessionPastExpiry /\ StatementOnlyForItsTarget
  /\ SessionEndsWithItsCause /\ HomeOrgRuleHolds /\ StaleViewAdmitsNoVisitor
  /\ ResourceOrgRuleHolds /\ ResourceOrgSeesHomeRule
  /\ NewestStatementWins /\ VouchNeedsFreshView

Next ==
  /\ Healthy
  /\ \/ ALeaves \/ PGone \/ SetInOff \/ ViewAges \/ SetOutOff \/ ASeesB
     \/ Admit \/ Tick \/ AViewAges \/ ARefresh \/ ADropsTeam
     \/ \E r \in 0..3 : ApplyView(r)
     \/ Sign("B")

Spec == Init /\ [][Next]_vars

\* Witnesses (each must be breakable).
NeverAdmitted == ~sess.has
NeverDualMemberVisits == ~(sess.has /\ sess.person = "p" /\ sess.org = "A")
NeverLiveAfterSignerLeft == ~(sess.has /\ aLeftAt # 0)
NeverLiveAfterPersonGone == ~(sess.has /\ pGoneAt # 0)
NeverLiveAfterHomeTurnsOff == ~(sess.has /\ aInOffAt # 0)
NeverLiveStatementRefused ==
  ~(sig.has /\ sig.age < Life /\ sig.toward = "B" /\ ~sess.has
    /\ ~ViewJoined("A", bRev) /\ ~bStale /\ bOut)
NeverExpiredInHand == ~(sig.has /\ sig.age = Life)
NeverStale == ~bStale
NeverTeamDropped == ~(sess.has /\ sess.reg = 2)
NeverNewerAccepted == bNewest = 1
NeverHomeStale == aView # "stale"

Witness == TRUE
=============================================================================
