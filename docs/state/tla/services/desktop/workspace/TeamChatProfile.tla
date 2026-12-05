--------------------------- MODULE TeamChatProfile ---------------------------
\* A team chat runs only on a profile its team may use. The gateway owns the
\* binding (conversation.setProfile) and refuses a turn without a usable one
\* (profile_required, profile_not_usable). The composer shows the profile the
\* next message goes with: the one the person picked here, else the one the
\* chat is bound to as the last profile.list for it said, else the team's only
\* usable profile. Send binds first only when the person picked a profile or
\* the last read showed the chat bound to none; a chat the read showed bound
\* is sent as it is, so a send never silently puts back a profile a teammate
\* changed since. A bind the gateway took is the chat's binding from then on,
\* as a read would say. A pick is held until a read shows the chat bound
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
          refusedOpen, others, sentWith, mismatch, reverted, chose
vars == <<usable, bound, feed, list, picked, phase, draft,
          refusedOpen, others, sentWith, mismatch, reverted, chose>>

Shown == IF picked # None THEN picked
         ELSE IF feed # None THEN feed
         ELSE IF Cardinality(list) = 1 THEN CHOOSE p \in list : TRUE
         ELSE None

Init == usable = Profiles /\ bound = None /\ feed = None /\ list = {}
  /\ picked = None /\ phase = "idle" /\ draft = FALSE
  /\ refusedOpen = FALSE /\ others = FALSE /\ sentWith = None /\ mismatch = FALSE
  /\ reverted = FALSE /\ chose = FALSE

Type == draft' = TRUE /\ phase = "idle"
  /\ UNCHANGED <<usable, bound, feed, list, picked, phase, refusedOpen, others, sentWith, mismatch, reverted, chose>>

ReadList == list' = usable /\ feed' = bound
  /\ picked' = (IF bound = picked THEN None ELSE picked)
  /\ UNCHANGED <<usable, bound, phase, draft, refusedOpen, others, sentWith, mismatch, reverted, chose>>

OtherBinds(p) == p \in usable /\ bound' = p /\ others' = TRUE
  /\ UNCHANGED <<usable, feed, list, picked, phase, draft, refusedOpen, sentWith, mismatch, reverted, chose>>

Unusable == "p2" \in usable /\ usable' = usable \ {"p2"} /\ others' = TRUE
  /\ UNCHANGED <<bound, feed, list, picked, phase, draft, refusedOpen, sentWith, mismatch, reverted, chose>>

Go(p) == phase' = "binding"

Send == phase = "idle" /\ draft
  /\ (IF Shown = None
       THEN phase' = "picking" /\ UNCHANGED sentWith
       ELSE IF picked = None /\ feed # None
       THEN phase' = "submitting" /\ sentWith' = Shown
       ELSE Go(Shown) /\ sentWith' = Shown)
  /\ chose' = (picked # None \/ feed = None)
  /\ UNCHANGED <<usable, bound, feed, list, picked, draft, refusedOpen, others, mismatch, reverted>>

Pick(p) == p \in list /\ phase \in {"idle", "picking"}
  /\ picked' = (IF p = feed THEN None ELSE p)
  /\ (IF phase = "picking"
       THEN Go(p) /\ sentWith' = p /\ chose' = TRUE
       ELSE UNCHANGED <<phase, sentWith, chose>>)
  /\ refusedOpen' = FALSE
  /\ UNCHANGED <<usable, bound, feed, list, draft, others, mismatch, reverted>>

Cancel == phase = "picking" /\ phase' = "idle" /\ refusedOpen' = FALSE
  /\ UNCHANGED <<usable, bound, feed, list, picked, draft, others, sentWith, mismatch, reverted, chose>>

Refused == phase' = "picking" /\ picked' = None /\ refusedOpen' = TRUE
  /\ list' = usable

BindAnswer == phase = "binding"
  /\ (IF sentWith \in usable
       THEN bound' = sentWith /\ feed' = sentWith /\ phase' = "submitting"
            /\ picked' = (IF picked = sentWith THEN None ELSE picked)
            /\ reverted' = (reverted \/ (~chose /\ bound # None /\ bound # sentWith))
            /\ UNCHANGED <<refusedOpen, list>>
       ELSE Refused /\ UNCHANGED <<bound, feed, reverted>>)
  /\ UNCHANGED <<usable, draft, others, sentWith, mismatch, chose>>

SubmitAnswer == phase = "submitting"
  /\ (IF bound \in usable
       THEN draft' = FALSE /\ phase' = "idle" /\ mismatch' = (mismatch \/ bound # sentWith)
            /\ UNCHANGED <<refusedOpen, list, picked>>
       ELSE Refused /\ UNCHANGED <<draft, mismatch>>)
  /\ UNCHANGED <<usable, bound, feed, others, sentWith, reverted, chose>>

Next == Type \/ ReadList \/ Unusable \/ Send \/ Cancel \/ BindAnswer \/ SubmitAnswer
  \/ \E p \in Profiles : OtherBinds(p) \/ Pick(p)
Spec == Init /\ [][Next]_vars

TypeOK == usable \subseteq Profiles /\ bound \in Profiles \cup {None}
  /\ feed \in Profiles \cup {None} /\ list \subseteq Profiles
  /\ picked \in Profiles \cup {None}
  /\ phase \in {"idle", "picking", "binding", "submitting"}
  /\ draft \in BOOLEAN /\ refusedOpen \in BOOLEAN
  /\ others \in BOOLEAN /\ sentWith \in Profiles \cup {None} /\ mismatch \in BOOLEAN
  /\ reverted \in BOOLEAN /\ chose \in BOOLEAN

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
\* A send without a pick never rebinds a chat the last read showed bound.
NoSilentRevert == ~reverted
\* A pick stays only until a read shows the chat bound to it.
PickClears == picked # None => feed # picked
==============================================================================
