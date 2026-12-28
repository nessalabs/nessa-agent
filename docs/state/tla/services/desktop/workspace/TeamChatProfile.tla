--------------------------- MODULE TeamChatProfile ---------------------------
\* A team chat runs only on a profile its team may use. The gateway owns the
\* binding (sessions.setProfile) and refuses a turn without a usable one
\* (profile_required, profile_not_usable). The composer shows the profile the
\* next message goes with: the one the person picked here, else the one the
\* chat is bound to as the last agentProfiles.list for it said, else the team's only
\* usable profile. Send binds first only when the person picked a profile or
\* the last read showed the chat bound to none; a chat the read showed bound
\* is sent as it is, so a send never silently puts back a profile a teammate
\* changed since. A bind the gateway took is the chat's binding from then on,
\* as a read would say. A pick is the person's word: it is held until a bind
\* of it is taken or a read no longer lists it, and Send always binds it, so
\* neither a late read nor a bind whose answer was lost decides the turn's
\* profile in its place. With no profile to show, Send opens the picker and
\* keeps the draft; a pick finishes the send. A refusal of the bind or of the
\* turn reopens the picker with the draft kept and reads the profiles again.
\* Another team member may bind the chat to another profile (once a run, to
\* stay inside the checker's bound), a profile may stop being usable (removed,
\* or the chat moved to another team), a read (agentProfiles.list for the chat: the
\* binding at the moment it was asked) answers later, and a bind can be taken
\* with its answer lost. A read that fails changes nothing the window holds. A taken bind drops a read asked before it. Fields of
\* one send (sentWith, chose) are cleared when it settles.
EXTENDS Naturals, FiniteSets
CONSTANT None
Profiles == {"p1", "p2"}
VARIABLES usable, bound, feed, list, picked, phase, draft,
          refusedOpen, others, sentWith, mismatch, reverted, chose,
          asked, askedBound
vars == <<usable, bound, feed, list, picked, phase, draft,
          refusedOpen, others, sentWith, mismatch, reverted, chose,
          asked, askedBound>>
reads == <<asked, askedBound>>

Shown == IF picked # None THEN picked
         ELSE IF feed # None THEN feed
         ELSE IF Cardinality(list) = 1 THEN CHOOSE p \in list : TRUE
         ELSE None

Init == usable = Profiles /\ bound = None /\ feed = None /\ list = {}
  /\ picked = None /\ phase = "idle" /\ draft = FALSE
  /\ refusedOpen = FALSE /\ others = FALSE /\ sentWith = None /\ mismatch = FALSE
  /\ reverted = FALSE /\ chose = FALSE
  /\ asked = FALSE /\ askedBound = None

Type == draft' = TRUE /\ phase = "idle"
  /\ UNCHANGED <<usable, bound, feed, list, picked, phase, refusedOpen, others, sentWith, mismatch, reverted, chose>>
  /\ UNCHANGED reads

ReadAsk == ~asked /\ phase = "idle" /\ asked' = TRUE /\ askedBound' = bound
  /\ UNCHANGED <<usable, bound, feed, list, picked, phase, draft, refusedOpen, others, sentWith, mismatch, reverted, chose>>

ReadAnswer == asked /\ list' = usable /\ feed' = askedBound
  /\ picked' = (IF picked \in usable THEN picked ELSE None)
  /\ asked' = FALSE /\ askedBound' = None
  /\ UNCHANGED <<usable, bound, phase, draft, refusedOpen, others, sentWith, mismatch, reverted, chose>>

ReadFails == asked /\ asked' = FALSE /\ askedBound' = None
  /\ UNCHANGED <<usable, bound, feed, list, picked, phase, draft, refusedOpen, others, sentWith, mismatch, reverted, chose>>

OtherBinds(p) == ~others /\ p \in usable /\ p # bound /\ bound' = p /\ others' = TRUE
  /\ UNCHANGED <<usable, feed, list, picked, phase, draft, refusedOpen, sentWith, mismatch, reverted, chose>>
  /\ UNCHANGED reads

Unusable == "p2" \in usable /\ usable' = usable \ {"p2"} /\ others' = TRUE
  /\ UNCHANGED <<bound, feed, list, picked, phase, draft, refusedOpen, sentWith, mismatch, reverted, chose>>
  /\ UNCHANGED reads

Go(p) == phase' = "binding"

Send == phase = "idle" /\ draft
  /\ (IF Shown = None
       THEN phase' = "picking" /\ UNCHANGED sentWith
       ELSE IF picked = None /\ feed # None
       THEN phase' = "submitting" /\ sentWith' = Shown
       ELSE Go(Shown) /\ sentWith' = Shown)
  /\ chose' = (picked # None \/ feed = None)
  /\ UNCHANGED <<usable, bound, feed, list, picked, draft, refusedOpen, others, mismatch, reverted>>
  /\ UNCHANGED reads

Pick(p) == p \in list /\ phase \in {"idle", "picking"}
  /\ picked' = p
  /\ (IF phase = "picking"
       THEN Go(p) /\ sentWith' = p /\ chose' = TRUE
       ELSE UNCHANGED <<phase, sentWith, chose>>)
  /\ refusedOpen' = FALSE
  /\ UNCHANGED <<usable, bound, feed, list, draft, others, mismatch, reverted>>
  /\ UNCHANGED reads

Settle == sentWith' = None /\ chose' = FALSE

Cancel == phase = "picking" /\ phase' = "idle" /\ refusedOpen' = FALSE /\ Settle
  /\ UNCHANGED <<usable, bound, feed, list, picked, draft, others, mismatch, reverted>>
  /\ UNCHANGED reads

Refused == phase' = "picking" /\ picked' = None /\ refusedOpen' = TRUE
  /\ list' = usable

BindAnswer == phase = "binding"
  /\ (IF sentWith \in usable
       THEN bound' = sentWith /\ feed' = sentWith /\ phase' = "submitting"
            /\ picked' = (IF picked = sentWith THEN None ELSE picked)
            /\ reverted' = (reverted \/ (~chose /\ bound # None /\ bound # sentWith))
            /\ asked' = FALSE /\ askedBound' = None
            /\ UNCHANGED <<refusedOpen, list>>
       ELSE Refused /\ UNCHANGED <<bound, feed, reverted>> /\ UNCHANGED reads)
  /\ UNCHANGED <<usable, draft, others, sentWith, mismatch, chose>>

BindLost == phase = "binding" /\ sentWith \in usable
  /\ bound' = sentWith /\ phase' = "idle" /\ Settle
  /\ reverted' = (reverted \/ (~chose /\ bound # None /\ bound # sentWith))
  /\ UNCHANGED <<usable, feed, list, picked, draft, refusedOpen, others, mismatch>>
  /\ UNCHANGED reads

SubmitAnswer == phase = "submitting"
  /\ (IF bound \in usable
       THEN draft' = FALSE /\ phase' = "idle" /\ mismatch' = (mismatch \/ bound # sentWith)
            /\ Settle /\ UNCHANGED <<refusedOpen, list, picked>>
       ELSE Refused /\ UNCHANGED <<draft, mismatch, sentWith, chose>>)
  /\ UNCHANGED <<usable, bound, feed, others, reverted>>
  /\ UNCHANGED reads

Next == Type \/ ReadAsk \/ ReadAnswer \/ ReadFails \/ Unusable \/ Send \/ Cancel \/ BindAnswer
  \/ BindLost \/ SubmitAnswer
  \/ \E p \in Profiles : OtherBinds(p) \/ Pick(p)
Spec == Init /\ [][Next]_vars

TypeOK == usable \subseteq Profiles /\ bound \in Profiles \cup {None}
  /\ feed \in Profiles \cup {None} /\ list \subseteq Profiles
  /\ picked \in Profiles \cup {None}
  /\ phase \in {"idle", "picking", "binding", "submitting"}
  /\ draft \in BOOLEAN /\ refusedOpen \in BOOLEAN
  /\ others \in BOOLEAN /\ sentWith \in Profiles \cup {None} /\ mismatch \in BOOLEAN
  /\ reverted \in BOOLEAN /\ chose \in BOOLEAN
  /\ asked \in BOOLEAN /\ askedBound \in Profiles \cup {None}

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
\* A turn is never sent with a pick held: the pick is bound first.
PickBinds == phase = "submitting" => picked = None
==============================================================================
