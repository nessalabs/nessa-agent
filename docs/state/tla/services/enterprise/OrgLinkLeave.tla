---- MODULE OrgLinkLeave -------------------------------------------------------
\* Enterprise layer, E2 (ENT-2c): the organization's link publishes its
\* membership to the enterprise and leaves it without losing anyone.
\*
\* The organization's registry owns who its members are and numbers every
\* change by its registry revision. The link reads the registry, binds at the
\* authority every member its held view does not list as this organization's
\* member, and then publishes the members at that registry revision. The
\* authority's store keeps the newest publication, adds every person this
\* organization binds to what it carries (while Joined or Leaving), and folds
\* the kept publication into it when the leave commits. The authority finishes
\* the leave no sooner than the view's maximum age after the leave committed
\* (the served authority's rule, contracts section 10). Requests and answers
\* can be late or reordered; the link gives up on an answer at any moment and
\* tries again on its next pass, so a late answer stands in for a lost one.
\* An admin's own leave holds the registry fence from its read of the
\* members until the leave's answer or a timeout, so no member changes
\* between the publication and the leave.
EXTENDS Integers, FiniteSets, TLC

CONSTANTS People

\* Design choices; a negative control is one edit.
BindUnlisted == TRUE        \* FALSE: the link publishes members without binding them first
PublishBeforeLeave == TRUE  \* FALSE: the leave is asked without a committed publication
HoldFence == TRUE           \* FALSE: the registry may change during the admin's leave
BindWhileLeaving == TRUE    \* FALSE: a Leaving link stops binding new members
FinishAfterMaxAge == TRUE   \* FALSE: the authority finishes the leave at once

VARIABLES
  members,   \* the organization's members              owner: the organization registry
  rev,       \* the registry revision                   owner: the organization registry
  fence,     \* this pass is the admin's leave, holding the registry  owner: the link
  phase,     \* "idle", "binding", "publishing", "asking"  owner: the link
  learned,   \* the link knows the organization is Leaving  owner: the link
  snap,      \* <<revision, members>> of this pass      owner: the link
  waitBinds, \* binds of this pass not answered yet      owner: the link
  done,      \* highest registry revision the authority answered for   owner: the link
  net,       \* requests in flight                      owner: the network
  answers,   \* answers in flight                       owner: the network
  st,        \* "Joined", "Leaving", "Left"              owner: the authority's store
  kept,      \* <<revision, members>> of the kept publication  owner: the authority's store
  carried,   \* people the finished leave keeps          owner: the authority's store
  final,     \* people the new enterprise of one holds   owner: the authority's store
  short,     \* ghost: members a leave answered inside the hold did not carry
  atFinish   \* ghost: members when the leave finished

vars == <<members, rev, fence, phase, learned, snap, waitBinds,
          done, net, answers, st, kept, carried, final, short, atFinish>>

Init ==
  /\ members = {} /\ rev = 1 /\ fence = FALSE
  /\ phase = "idle" /\ learned = FALSE
  /\ snap = <<0, {}>> /\ waitBinds = {} /\ done = 0
  /\ net = {} /\ answers = {}
  /\ st = "Joined" /\ kept = <<0, {}>> /\ carried = {}
  /\ final = {} /\ short = {} /\ atFinish = {}

Frozen == fence /\ HoldFence

\* ---- the organization registry ----

Add(p) ==
  /\ ~Frozen /\ p \notin members /\ st # "Left"
  /\ members' = members \cup {p} /\ rev' = rev + 1
  /\ UNCHANGED <<fence, phase, learned, snap, waitBinds, done,
                 net, answers, st, kept, carried, final, short, atFinish>>

Drop(p) ==
  /\ ~Frozen /\ p \in members /\ st # "Left"
  /\ members' = members \ {p} /\ rev' = rev + 1
  /\ UNCHANGED <<fence, phase, learned, snap, waitBinds, done,
                 net, answers, st, kept, carried, final, short, atFinish>>

\* ---- the link ----

Req(kind, r, body) == [kind |-> kind, rev |-> r, body |-> body]

\* The link's held view lists the kept publication's members as this
\* organization's own; every other member is bound first.
Unlisted(s) ==
  IF ~BindUnlisted \/ (learned /\ ~BindWhileLeaving) THEN {} ELSE s \ kept[2]

SendPublish ==
  IF learned THEN {} ELSE {Req("publish", snap[1], snap[2])}

\* A pass starts when the registry moved past what the authority answered,
\* or when the admin asks to leave.
StartPass(isLeave) ==
  /\ phase = "idle" /\ st # "Left"
  /\ IF isLeave THEN ~learned ELSE rev > done
  /\ LET s == <<rev, members>> IN
     /\ snap' = s
     /\ waitBinds' = Unlisted(s[2])
     /\ net' = net \cup {Req("bind", s[1], p) : p \in Unlisted(s[2])}
              \cup (IF Unlisted(s[2]) = {} /\ ~(isLeave /\ ~PublishBeforeLeave)
                       /\ ~learned
                    THEN {Req("publish", s[1], s[2])} ELSE {})
              \cup (IF isLeave /\ ~PublishBeforeLeave
                    THEN {Req("leave", s[1], {})} ELSE {})
     /\ phase' = IF isLeave /\ ~PublishBeforeLeave THEN "asking"
                 ELSE IF Unlisted(s[2]) # {} THEN "binding"
                 ELSE IF learned THEN "idle"
                 ELSE "publishing"
     /\ done' = IF Unlisted(s[2]) = {} /\ learned THEN s[1] ELSE done
  /\ fence' = isLeave
  /\ UNCHANGED <<members, rev, learned, answers, st, kept, carried,
                 final, short, atFinish>>

\* The link reads one answer. An answer for an older pass is dropped by its
\* registry revision.
Hear(a) ==
  /\ a \in answers
  /\ answers' = answers \ {a}
  /\ IF a.rev # snap[1] \/ phase = "idle" THEN
       UNCHANGED <<fence, phase, learned, waitBinds, done, net>>
     ELSE IF a.kind = "notJoined" THEN
       /\ learned' = TRUE /\ phase' = "idle" /\ fence' = FALSE
       /\ UNCHANGED <<waitBinds, done, net>>
     ELSE IF a.kind = "bound" /\ phase = "binding" THEN
       LET rest == waitBinds \ {a.body} IN
       /\ waitBinds' = rest
       /\ IF rest = {} THEN
            IF learned THEN
              /\ phase' = "idle" /\ done' = snap[1]
              /\ UNCHANGED <<net>>
            ELSE
              /\ phase' = "publishing"
              /\ net' = net \cup {Req("publish", snap[1], snap[2])}
              /\ UNCHANGED done
          ELSE UNCHANGED <<phase, done, net>>
       /\ UNCHANGED <<fence, learned>>
     ELSE IF a.kind = "published" /\ phase = "publishing" THEN
       IF fence THEN
         /\ phase' = "asking"
         /\ net' = net \cup {Req("leave", snap[1], {})}
         /\ done' = snap[1]
         /\ UNCHANGED <<fence, learned, waitBinds>>
       ELSE
         /\ phase' = "idle" /\ done' = snap[1]
         /\ UNCHANGED <<fence, learned, waitBinds, net>>
     ELSE IF a.kind = "left" /\ phase = "asking" THEN
       /\ learned' = TRUE /\ phase' = "idle" /\ fence' = FALSE
       /\ UNCHANGED <<waitBinds, done, net>>
     ELSE UNCHANGED <<fence, phase, learned, waitBinds, done, net>>
  /\ UNCHANGED <<members, rev, snap, st, kept, carried, final,
                 short, atFinish>>

\* No answer in time: the pass ends and the fence is let go. The next pass
\* starts again from the registry.
GiveUp ==
  /\ phase # "idle"
  /\ \A a \in answers : a.rev # snap[1]
  /\ phase' = "idle" /\ fence' = FALSE /\ waitBinds' = {}
  /\ UNCHANGED <<members, rev, learned, snap, done, net, answers,
                 st, kept, carried, final, short, atFinish>>

\* ---- the authority's store ----

Answer(r, kind, body) == [kind |-> kind, rev |-> r, body |-> body]

Deliver(m) ==
  /\ m \in net
  /\ net' = net \ {m}
  /\ CASE m.kind = "bind" ->
            IF st \in {"Joined", "Leaving"} THEN
              /\ carried' = carried \cup {m.body}
              /\ answers' = answers \cup {Answer(m.rev, "bound", m.body)}
              /\ UNCHANGED <<st, kept, short>>
            ELSE
              /\ answers' = answers \cup {Answer(m.rev, "notJoined", {})}
              /\ UNCHANGED <<st, kept, carried, short>>
       [] m.kind = "publish" ->
            IF st # "Joined" THEN
              /\ answers' = answers \cup {Answer(m.rev, "notJoined", {})}
              /\ UNCHANGED <<st, kept, carried, short>>
            ELSE
              /\ kept' = IF m.rev > kept[1] THEN <<m.rev, m.body>> ELSE kept
              /\ answers' = answers \cup {Answer(m.rev, "published", {})}
              /\ UNCHANGED <<st, carried, short>>
       [] m.kind = "leave" ->
            IF st = "Joined" THEN
              /\ st' = "Leaving"
              /\ carried' = carried \cup kept[2]
              /\ short' = IF fence /\ phase = "asking" /\ m.rev = snap[1] THEN members \ (carried \cup kept[2]) ELSE short
              /\ answers' = answers \cup {Answer(m.rev, "left", {})}
              /\ UNCHANGED kept
            ELSE
              /\ answers' = answers \cup {Answer(m.rev, "left", {})}
              /\ UNCHANGED <<st, kept, carried, short>>
  /\ UNCHANGED <<members, rev, fence, phase, learned, snap, waitBinds,
                 done, final, atFinish>>

\* The authority finishes a leave no sooner than the view's maximum age after
\* it committed, and in that time the link ends every pass the registry
\* asks for (it is reachable, and each pass ends or gives up well within
\* the maximum age). The model keeps that consequence, not the clock: a
\* leave finishes only once the link has nothing left to do. That the
\* authority waits so long is AuthorityLeaveFinish's NoFreshJoinedAtFinish
\* (enterprise-authority-leave-finish#NoFreshJoinedAtFinish).
Settled ==
  /\ phase = "idle" /\ rev <= done
  /\ \A m \in net : m.kind # "bind"
  /\ \A a \in answers : a.kind # "bound"

Finish ==
  /\ st = "Leaving"
  /\ FinishAfterMaxAge => Settled
  /\ st' = "Left" /\ final' = carried /\ atFinish' = members
  /\ UNCHANGED <<members, rev, fence, phase, learned, snap, waitBinds,
                 done, net, answers, kept, carried, short>>

\* ---- rules ----

\* A leave the link asked for and heard back from inside its hold commits
\* with every member already published or bound, so it carries them even
\* if the authority finished it at once.
AnsweredLeaveKeepsMembers == short = {}

\* The new enterprise of one holds everyone who is a member when the leave
\* finishes.
LeaveKeepsEveryMember == st = "Left" => atFinish \subseteq final

TypeOK ==
  /\ members \subseteq People /\ rev \in Nat /\ fence \in BOOLEAN
  /\ phase \in {"idle", "binding", "publishing", "asking"}
  /\ st \in {"Joined", "Leaving", "Left"}
  /\ carried \subseteq People /\ final \subseteq People
  /\ short \subseteq People /\ atFinish \subseteq People

Healthy == AnsweredLeaveKeepsMembers /\ LeaveKeepsEveryMember

Next ==
  /\ Healthy
  /\ \/ \E p \in People : Add(p) \/ Drop(p)
     \/ StartPass(FALSE) \/ StartPass(TRUE)
     \/ \E a \in answers : Hear(a)
     \/ \E m \in net : Deliver(m)
     \/ GiveUp \/ Finish

Spec == Init /\ [][Next]_vars

StateBound == rev <= 2 /\ Cardinality(net) <= 2 /\ Cardinality(answers) <= 1

\* Witnesses (each must be breakable).
NoFinish == st # "Left"
NoMemberFinish == ~(st = "Left" /\ final # {})
NoLateMember == ~(st = "Left" /\ atFinish \ kept[2] # {})
NoLateLeave == ~(st # "Joined" /\ ~learned /\ phase # "asking")
NoBindWhileLeaving == ~(st = "Leaving" /\ \E m \in net : m.kind = "bind")

Witness == TRUE
=============================================================================
