---- MODULE BrowserBridgeGrant ----
\* Gateway side of the agent browser bridge: who may use which site, how.
\* An agent asks to read a site (page text, picture) or act on it (navigate,
\* click, type). The gateway decides; the desktop host accepts the grant.
\*
\* Owners:
\*   - the permission-rule store owns `rules`: remembered "always allow
\*     <site>" rows, each for one tool kind on one site;
\*   - the chat owns its access mode (Ask, Auto or Full access); Cedar
\*     `browser.skipReview` owns which kinds a mode lets skip the card;
\*   - the browser policy owns `allowed` and its revision `rev`; the desktop
\*     host holds an applied copy (`hostAllowed`, `hostRev`) synced from it;
\*   - the person owns each review answer.
\* A grant carries the policy revision Cedar decided it under (stamped at
\* Decide, kept through the review card), and the gateway sends it only if
\* that revision is still current. The host
\* accepts it only if its applied copy has that same revision.
EXTENDS Naturals, TLC

CONSTANTS a, b
Sites == {a, b}
Sym == Permutations(Sites)
\* "look" stands for reading and opening a page (Auto skips both); "act"
\* for clicking, typing and the other page steps (Auto asks).
Kinds == {"look", "act"}
Modes == {"ask", "auto", "full"}
MaxRev == 1
None == "none"

VARIABLES mode, rules, allowed, rev, hostAllowed, hostRev, st, kind, site, by, gRev, bad, late
vars == <<mode, rules, allowed, rev, hostAllowed, hostRev, st, kind, site, by, gRev, bad, late>>

TypeOK ==
  /\ mode \in Modes
  /\ rules \subseteq (Kinds \X Sites)
  /\ allowed \subseteq Sites /\ hostAllowed \subseteq Sites
  /\ rev \in 0..MaxRev /\ hostRev \in 0..MaxRev /\ gRev \in 0..MaxRev
  /\ st \in {"idle", "review", "granted", "sent", "refused"}
  /\ kind \in Kinds /\ site \in Sites
  /\ by \in {"person", "rule", "mode", None}
  /\ bad \in {"no", "askSkipped", "actSkipped", "otherRule", "staleHost"}
  /\ late \in BOOLEAN

Init ==
  /\ mode = "ask" /\ rules = {}
  /\ allowed = Sites /\ rev = 0 /\ hostAllowed = Sites /\ hostRev = 0
  /\ st = "idle" /\ kind = "look" /\ site \in Sites /\ by = None /\ gRev = 0
  /\ bad = "no" /\ late = FALSE

\* The one rule matcher, used when deciding and again when sending.
RuleCovers(k, s) == <<k, s>> \in rules

\* Cedar `browser.skipReview`: Full access skips every card; Auto skips
\* reading and opening a page; Ask skips none.
Skips(k, m) == m = "full" \/ (m = "auto" /\ k = "look")

\* An agent asks for one kind on one site, and the gateway decides at once.
\* Cedar: the site must be allowed. A rule for this kind on this site, or a
\* mode that skips this kind, grants without the card. The stamp is the
\* revision in force now.
Ask(k, s) ==
  /\ st = "idle"
  /\ kind' = k /\ site' = s /\ late' = FALSE
  /\ IF s \notin allowed THEN st' = "refused" /\ by' = None /\ gRev' = gRev
     ELSE IF RuleCovers(k, s)
       THEN st' = "granted" /\ by' = "rule" /\ gRev' = rev
     ELSE IF Skips(k, mode)
       THEN st' = "granted" /\ by' = "mode" /\ gRev' = rev
     ELSE st' = "review" /\ by' = None /\ gRev' = rev
  /\ UNCHANGED <<mode, rules, allowed, rev, hostAllowed, hostRev, bad>>

\* A finished request leaves nothing behind but what it recorded in `bad`.
\* The host accepting a command finishes it the same way (`Accept`).
Done ==
  /\ st = "refused"
  /\ st' = "idle" /\ kind' = "look" /\ by' = None /\ gRev' = 0 /\ late' = FALSE
  /\ UNCHANGED <<mode, rules, allowed, rev, hostAllowed, hostRev, site, bad>>

Approve ==
  /\ st = "review"
  /\ st' = "granted" /\ by' = "person"
  /\ UNCHANGED <<mode, rules, allowed, rev, hostAllowed, hostRev, kind, site, gRev, bad, late>>

\* "Always allow <site>": remembers this kind on this site only. The model
\* keeps at most one rule (a second is the same check again), which still
\* lets a rule for one kind or site meet a request for another.
ApproveAlways ==
  /\ st = "review" /\ rules = {}
  /\ st' = "granted" /\ by' = "person"
  /\ rules' = rules \cup {<<kind, site>>}
  /\ UNCHANGED <<mode, allowed, rev, hostAllowed, hostRev, kind, site, gRev, bad, late>>

Decline ==
  /\ st = "review"
  /\ st' = "refused"
  /\ UNCHANGED <<mode, rules, allowed, rev, hostAllowed, hostRev, kind, site, by, gRev, bad, late>>

\* Gateway sends the command on the same ordered stream that carries policy
\* updates to the host, after checking the grant's revision is still live,
\* and that the rule or the mode that let it skip the card still does. The
\* rule and the mode are the gateway's own, so what they say at the send is
\* what counts: a later change is after the send. `bad` records a send the
\* facts at that moment did not allow.
Send ==
  /\ st = "granted"
  /\ st' = IF gRev = rev /\ (by = "rule" => RuleCovers(kind, site)) /\ (by = "mode" => Skips(kind, mode))
            THEN "sent" ELSE "refused"
  /\ bad' = IF bad # "no" \/ st' # "sent" THEN bad
            ELSE IF by = "rule" /\ <<kind, site>> \notin rules THEN "otherRule"
            ELSE IF by = "mode" /\ mode = "ask" THEN "askSkipped"
            ELSE IF by = "mode" /\ kind = "act" /\ mode # "full" THEN "actSkipped"
            ELSE bad
  /\ UNCHANGED <<mode, rules, allowed, rev, hostAllowed, hostRev, kind, site, by, gRev, late>>

\* Host: accepts only a grant decided under the revision it has applied.
Accept ==
  /\ st = "sent"
  /\ IF gRev = hostRev /\ site \in hostAllowed
     THEN /\ st' = "idle" /\ kind' = "look" /\ by' = None /\ gRev' = 0 /\ late' = FALSE
          /\ bad' = IF bad # "no" THEN bad
                    ELSE IF site \notin allowed /\ ~late THEN "staleHost"
                    ELSE bad
     ELSE st' = "refused" /\ bad' = bad /\ UNCHANGED <<kind, by, gRev, late>>
  /\ UNCHANGED <<mode, rules, allowed, rev, hostAllowed, hostRev, site>>

\* A rule or mode change matters only before a request is decided or
\* between the grant and its send: during the card the person's answer
\* is the basis, and after the send the change is ordered after it.
Revoke(r) ==
  /\ r \in rules /\ st \in {"idle", "granted"}
  /\ rules' = rules \ {r}
  /\ UNCHANGED <<mode, allowed, rev, hostAllowed, hostRev, st, kind, site, by, gRev, bad, late>>

\* The person changes the chat's access mode at any time.
SetMode(m) ==
  /\ mode # m /\ st \in {"idle", "granted"}
  /\ mode' = m
  /\ UNCHANGED <<rules, allowed, rev, hostAllowed, hostRev, st, kind, site, by, gRev, bad, late>>

Shrink(s) ==
  /\ s \in allowed /\ rev < MaxRev
  /\ allowed' = allowed \ {s} /\ rev' = rev + 1
  /\ late' = (late \/ st = "sent")
  /\ UNCHANGED <<mode, rules, hostAllowed, hostRev, st, kind, site, by, gRev, bad>>

Sync ==
  /\ hostRev # rev
  /\ hostAllowed' = allowed /\ hostRev' = rev
  /\ UNCHANGED <<mode, rules, allowed, rev, st, kind, site, by, gRev, bad, late>>

Next ==
  \/ \E k \in Kinds, s \in Sites : Ask(k, s)
  \/ Done \/ Approve \/ ApproveAlways \/ Decline \/ Send \/ Accept \/ Sync
  \/ \E r \in rules : Revoke(r)
  \/ \E s \in Sites : Shrink(s)
  \/ \E m \in Modes : SetMode(m)

Spec == Init /\ [][Next]_vars

\* In Ask mode nothing skips the card: every grant is the person's or a
\* rule's.
AskAlwaysAsks == bad # "askSkipped"
\* A rule-granted use is for the same kind and site as a rule that still
\* stood when it was sent: reading a site does not let the agent act there.
RulesScopedToKindAndSite == bad # "otherRule"
\* Below Full access an action is never sent on the mode alone: Auto asks
\* before clicking or typing, unless the person remembered that site.
ActsAskBelowFull == bad # "actSkipped"
\* The host never accepts a grant for a site the policy removed before the
\* command was sent (a removal after sending is ordered after it).
HostFollowsPolicy == bad # "staleHost"
====
