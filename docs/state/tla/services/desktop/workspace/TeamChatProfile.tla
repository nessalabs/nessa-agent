--------------------------- MODULE TeamChatProfile ---------------------------
\* A team chat runs only on a profile its team may use. The gateway owns the
\* binding (conversation.setProfile) and refuses a turn without a usable one
\* (profile_required, profile_not_usable). The composer shows the profile the
\* next message goes with: the one the person picked here, else the one the
\* chat is bound to as the last profile.list for it said, else the team's only
\* usable profile. Send binds that profile first, every time, then submits:
\* the feed may be late, so a send that trusted it to skip the bind would run
\* on a profile the composer no longer shows. A pick is held until a read shows the chat bound
\* to it, so a late read never puts an older profile back in its place. With no profile to show, Send opens the picker and
\* keeps the draft; a pick finishes the send. A refusal of the bind or of the
\* turn reopens the picker with the draft kept and reads the profiles again.
\* Another team member may bind the chat to another profile, a profile may
\* stop being usable (removed, or the chat moved to another team), and the
\* read (profile.list for the chat: the usable profiles and the binding, at
\* one moment) arrives late.
EXTENDS Naturals, FiniteSets
CONSTANT None
Profiles == {"p1", "p2"}
VARIABLES usable, bound, feed, list, picked, phase, draft,
          refusedOpen, others, sentWith, mismatch
vars == <<usable, bound, feed, list, picked, phase, draft,
          refusedOpen, others, sentWith, mismatch>>

Shown == IF picked # None THEN picked
         ELSE IF feed # None THEN feed
         ELSE IF Cardinality(list) = 1 THEN CHOOSE p \in list : TRUE
         ELSE None

Init == usable = Profiles /\ bound = None /\ feed = None /\ list = {}
  /\ picked = None /\ phase = "idle" /\ draft = FALSE
  /\ refusedOpen = FALSE /\ others = FALSE /\ sentWith = None /\ mismatch = FALSE

Type == draft' = TRUE /\ phase = "idle"
  /\ UNCHANGED <<usable, bound, feed, list, picked, phase, refusedOpen, others, sentWith, mismatch>>

ReadList == list' = usable /\ feed' = bound
  /\ picked' = (IF bound = picked THEN None ELSE picked)
  /\ UNCHANGED <<usable, bound, phase, draft, refusedOpen, others, sentWith, mismatch>>

OtherBinds(p) == p \in usable /\ bound' = p /\ others' = TRUE
  /\ UNCHANGED <<usable, feed, list, picked, phase, draft, refusedOpen, sentWith, mismatch>>

Unusable == "p2" \in usable /\ usable' = usable \ {"p2"} /\ others' = TRUE
  /\ UNCHANGED <<bound, feed, list, picked, phase, draft, refusedOpen, sentWith, mismatch>>

Go(p) == phase' = "binding"

Send == phase = "idle" /\ draft
  /\ (IF Shown = None
       THEN phase' = "picking" /\ UNCHANGED sentWith
       ELSE Go(Shown) /\ sentWith' = Shown)
  /\ UNCHANGED <<usable, bound, feed, list, picked, draft, refusedOpen, others, mismatch>>

Pick(p) == p \in list /\ phase \in {"idle", "picking"}
  /\ picked' = (IF p = feed THEN None ELSE p)
  /\ (IF phase = "picking"
       THEN Go(p) /\ sentWith' = p
       ELSE UNCHANGED <<phase, sentWith>>)
  /\ refusedOpen' = FALSE
  /\ UNCHANGED <<usable, bound, feed, list, draft, others, mismatch>>

Cancel == phase = "picking" /\ phase' = "idle" /\ refusedOpen' = FALSE
  /\ UNCHANGED <<usable, bound, feed, list, picked, draft, others, sentWith, mismatch>>

Refused == phase' = "picking" /\ picked' = None /\ refusedOpen' = TRUE
  /\ list' = usable

BindAnswer == phase = "binding"
  /\ (IF sentWith \in usable
       THEN bound' = sentWith /\ phase' = "submitting"
            /\ UNCHANGED <<picked, refusedOpen, list>>
       ELSE Refused /\ UNCHANGED bound)
  /\ UNCHANGED <<usable, feed, draft, others, sentWith, mismatch>>

SubmitAnswer == phase = "submitting"
  /\ (IF bound \in usable
       THEN draft' = FALSE /\ phase' = "idle" /\ mismatch' = (mismatch \/ bound # sentWith)
            /\ UNCHANGED <<refusedOpen, list, picked>>
       ELSE Refused /\ UNCHANGED <<draft, mismatch>>)
  /\ UNCHANGED <<usable, bound, feed, others, sentWith>>

Next == Type \/ ReadList \/ Unusable \/ Send \/ Cancel \/ BindAnswer \/ SubmitAnswer
  \/ \E p \in Profiles : OtherBinds(p) \/ Pick(p)
Spec == Init /\ [][Next]_vars

TypeOK == usable \subseteq Profiles /\ bound \in Profiles \cup {None}
  /\ feed \in Profiles \cup {None} /\ list \subseteq Profiles
  /\ picked \in Profiles \cup {None}
  /\ phase \in {"idle", "picking", "binding", "submitting"}
  /\ draft \in BOOLEAN /\ refusedOpen \in BOOLEAN
  /\ others \in BOOLEAN /\ sentWith \in Profiles \cup {None} /\ mismatch \in BOOLEAN

\* Nothing is sent without a profile chosen; the draft stays until a turn is taken.
SendsWithProfile == phase \in {"binding", "submitting"} => sentWith # None
DraftKept == phase # "idle" => draft
\* A refused send never leaves the composer quiet: the picker is open.
RefusalAsks == refusedOpen => phase = "picking"
\* The team's default is used only when it is the team's one usable profile.
DefaultOnlyWhenOne == (picked = None /\ feed = None /\ Shown # None) => Cardinality(list) = 1
\* With nobody else changing anything, a send is never refused.
QuietSendLands == ~others => ~refusedOpen
\* With nobody else binding, a turn runs on the profile the composer showed.
RunsOnShown == ~others => ~mismatch
\* A pick stays only until a read shows the chat bound to it.
PickClears == picked # None => feed # picked
==============================================================================
