---- MODULE BrowserBridgeGrant ----
\* Gateway side of the agent browser bridge: who may use which site, how.
\* An agent asks to read a site (page text, picture) or act on it (navigate,
\* click, type). The gateway decides; the desktop host accepts the grant.
\*
\* Owners:
\*   - the permission-rule store owns `rules`: remembered "always allow
\*     reading <site>" rows, always scoped to one site, never for actions;
\*   - the chat owns its access mode (Ask or Full access);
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
Kinds == {"read", "act"}
MaxRev == 1
None == "none"

VARIABLES mode, rules, allowed, rev, hostAllowed, hostRev, st, kind, site, by, gRev, bad, late
vars == <<mode, rules, allowed, rev, hostAllowed, hostRev, st, kind, site, by, gRev, bad, late>>

TypeOK ==
  /\ mode \in {"ask", "full"}
  /\ rules \subseteq Sites
  /\ allowed \subseteq Sites /\ hostAllowed \subseteq Sites
  /\ rev \in 0..MaxRev /\ hostRev \in 0..MaxRev /\ gRev \in 0..MaxRev
  /\ st \in {"idle", "asked", "review", "granted", "sent", "accepted", "refused"}
  /\ kind \in Kinds /\ site \in Sites
  /\ by \in {"person", "rule", "mode", None}
  /\ bad \in {"no", "actRemembered", "otherSite", "staleHost", "staleMode"}
  /\ late \in BOOLEAN

Init ==
  /\ mode = "ask" /\ rules = {}
  /\ allowed = Sites /\ rev = 0 /\ hostAllowed = Sites /\ hostRev = 0
  /\ st = "idle" /\ kind = "read" /\ site \in Sites /\ by = None /\ gRev = 0
  /\ bad = "no" /\ late = FALSE

\* The one rule matcher, used when deciding and again when sending.
RuleCovers(s) == s \in rules

Ask(k, s) ==
  /\ st \in {"idle", "accepted", "refused"}
  /\ st' = "asked" /\ kind' = k /\ site' = s /\ by' = None /\ late' = FALSE
  /\ UNCHANGED <<mode, rules, allowed, rev, hostAllowed, hostRev, gRev, bad>>

\* Cedar: site must be allowed. Reads: a site rule or Full access grants.
\* Actions: always reviewed.
Decide ==
  /\ st = "asked"
  /\ IF site \notin allowed THEN st' = "refused" /\ by' = by /\ gRev' = gRev
     ELSE IF kind = "read" /\ RuleCovers(site)
       THEN st' = "granted" /\ by' = "rule" /\ gRev' = rev
     ELSE IF kind = "read" /\ mode = "full"
       THEN st' = "granted" /\ by' = "mode" /\ gRev' = rev
     ELSE st' = "review" /\ by' = by /\ gRev' = rev
  /\ UNCHANGED <<mode, rules, allowed, rev, hostAllowed, hostRev, kind, site, bad, late>>

Approve ==
  /\ st = "review"
  /\ st' = "granted" /\ by' = "person"
  /\ UNCHANGED <<mode, rules, allowed, rev, hostAllowed, hostRev, kind, site, gRev, bad, late>>

\* "Always allow reading this site": offered for reads only.
ApproveAlways ==
  /\ st = "review" /\ kind = "read"
  /\ st' = "granted" /\ by' = "person"
  /\ rules' = rules \cup {site}
  /\ bad' = IF kind = "act" THEN "actRemembered" ELSE bad
  /\ UNCHANGED <<mode, allowed, rev, hostAllowed, hostRev, kind, site, gRev, late>>

Decline ==
  /\ st = "review"
  /\ st' = "refused"
  /\ UNCHANGED <<mode, rules, allowed, rev, hostAllowed, hostRev, kind, site, by, gRev, bad, late>>

\* Gateway sends the command on the same ordered stream that carries policy
\* updates to the host, after checking the grant's revision is still live.
Send ==
  /\ st = "granted"
  /\ st' = IF gRev = rev /\ (by = "rule" => RuleCovers(site)) /\ (by = "mode" => mode = "full")
            THEN "sent" ELSE "refused"
  /\ UNCHANGED <<mode, rules, allowed, rev, hostAllowed, hostRev, kind, site, by, gRev, bad, late>>

\* Host: accepts only a grant decided under the revision it has applied.
Accept ==
  /\ st = "sent"
  /\ IF gRev = hostRev /\ site \in hostAllowed
     THEN /\ st' = "accepted"
          /\ bad' = IF bad # "no" THEN bad
                    ELSE IF site \notin allowed /\ ~late THEN "staleHost"
                    ELSE IF by = "rule" /\ site \notin rules /\ ~late THEN "otherSite"
                    ELSE IF by \in {"rule", "mode"} /\ kind = "act" THEN "actRemembered"
                    ELSE IF by = "mode" /\ mode # "full" /\ ~late THEN "staleMode"
                    ELSE bad
     ELSE st' = "refused" /\ bad' = bad
  /\ UNCHANGED <<mode, rules, allowed, rev, hostAllowed, hostRev, kind, site, by, gRev, late>>

Revoke(s) ==
  /\ s \in rules
  /\ rules' = rules \ {s}
  /\ late' = (late \/ st = "sent")
  /\ UNCHANGED <<mode, allowed, rev, hostAllowed, hostRev, st, kind, site, by, gRev, bad>>

\* The person changes the chat's access mode at any time.
SetMode(m) ==
  /\ mode # m
  /\ mode' = m
  /\ late' = (late \/ st = "sent")
  /\ UNCHANGED <<rules, allowed, rev, hostAllowed, hostRev, st, kind, site, by, gRev, bad>>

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
  \/ Decide \/ Approve \/ ApproveAlways \/ Decline \/ Send \/ Accept \/ Sync
  \/ \E s \in Sites : Revoke(s) \/ Shrink(s)
  \/ \E m \in {"ask", "full"} : SetMode(m)

Spec == Init /\ [][Next]_vars

\* No remembered rule and no access mode ever covers an action, and no
\* action is ever remembered.
ActsAlwaysAsked == bad # "actRemembered"
\* A rule-granted read is on a site whose rule still stood when it was sent.
RulesScopedToSite == bad # "otherSite"
\* A Full-access grant is used only while the chat is still in Full access.
ModeStillFull == bad # "staleMode"
\* The host never accepts a grant for a site the policy removed before the
\* command was sent (a removal after sending is ordered after it).
HostFollowsPolicy == bad # "staleHost"
====
