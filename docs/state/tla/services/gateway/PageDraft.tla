---- MODULE PageDraft ----
\* The one draft of a page that two builders share. Each reads the page, then
\* asks for one change, and may stop or lose the answer in between. What is
\* live is a number that grows with each publish.
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS Builders, MaxMade, MaxPublishes, MaxRepeats

VARIABLES page, op, made, count, unseen, lost, ended
vars == <<page, op, made, count, unseen, lost, ended>>

\* page.live: how many publishes there were. page.draft: the draft's release, 0
\* for none. page.over: the publish that release has in it. made[r]: the
\* publish a release has in it. op[b]: what b asked for, with the draft and
\* publish they saw. It stays until the answer arrives, and is sent again if
\* that is lost. Ghosts: unseen: a draft was replaced or closed by someone who had not
\* seen it. lost: a draft went live without the live version in it. ended: a
\* draft went live after it was closed or replaced.

Idle == [k |-> "idle", r |-> 0, saw |-> 0, at |-> 0]

Init ==
  /\ page = [live |-> 1, draft |-> 0, over |-> 0]
  /\ op = [b \in Builders |-> Idle] /\ made = <<>>
  /\ count = [publishes |-> 0, repeats |-> 0] /\ unseen = FALSE /\ lost = FALSE /\ ended = FALSE

\* Controls replace these.
Replaces(b) == op[b].saw = page.draft
Already(b) == page.draft = op[b].r
Closes(b) == op[b].r = page.draft
HasLive == page.over = page.live
MayGo(r) == page.draft = r /\ HasLive
Unmoved(b) == op[b].at = page.live
StillDraft(b) == op[b].r = page.draft

\* A new release, tried as the draft. It has in it what was live when it began.
Try(b) ==
  /\ op[b].k = "idle" /\ Len(made) < MaxMade
  /\ made' = Append(made, page.live)
  /\ op' = [op EXCEPT ![b] = [k |-> "set", r |-> Len(made) + 1, saw |-> page.draft, at |-> page.live]]
  /\ UNCHANGED <<page, count, unseen, lost, ended>>

Set(b) ==
  /\ op[b].k = "set"
  /\ IF Already(b) THEN UNCHANGED <<page, unseen>>
     ELSE IF Replaces(b)
     THEN /\ page' = [page EXCEPT !.draft = op[b].r, !.over = op[b].at]
          /\ unseen' = (unseen \/ page.draft # op[b].saw)
     ELSE UNCHANGED <<page, unseen>>
  /\ UNCHANGED <<made, lost, ended>>

WantClose(b) ==
  /\ op[b].k = "idle" /\ page.draft # 0
  /\ op' = [op EXCEPT ![b] = [k |-> "close", r |-> page.draft, saw |-> 0, at |-> 0]]
  /\ UNCHANGED <<page, made, count, unseen, lost, ended>>

Close(b) ==
  /\ op[b].k = "close"
  /\ IF Closes(b)
     THEN /\ page' = [page EXCEPT !.draft = 0, !.over = 0]
          /\ unseen' = (unseen \/ page.draft # op[b].r)
     ELSE UNCHANGED <<page, unseen>>
  /\ UNCHANGED <<made, lost, ended>>

\* Any builder may put the draft live, also one they did not make. The window
\* they press it in can be old, so they may name any draft there ever was.
WantLive(b) ==
  /\ op[b].k = "idle"
  /\ \E r \in 1..Len(made) :
       /\ MayGo(r)
       /\ op' = [op EXCEPT ![b] = [k |-> "live", r |-> r, saw |-> 0, at |-> page.live]]
  /\ UNCHANGED <<page, made, count, unseen, lost, ended>>

GoLive(b) ==
  /\ op[b].k = "live"
  /\ IF Unmoved(b) /\ StillDraft(b)
     THEN /\ page' = [live |-> page.live + 1,
                      draft |-> IF page.draft = op[b].r THEN 0 ELSE page.draft,
                      over |-> IF page.draft = op[b].r THEN 0 ELSE page.over]
          /\ ended' = (ended \/ page.draft # op[b].r)
          /\ lost' = (lost \/ made[op[b].r] # page.live)
     ELSE UNCHANGED <<page, lost, ended>>
  /\ UNCHANGED <<made, unseen>>

Ask(b, again) ==
  /\ count.repeats + (IF again THEN 1 ELSE 0) <= MaxRepeats
  /\ Set(b) \/ Close(b) \/ GoLive(b)
  /\ op' = IF again THEN op ELSE [op EXCEPT ![b] = Idle]
  /\ count' = [count EXCEPT !.repeats = @ + (IF again THEN 1 ELSE 0)]

\* Someone publishes a version of their own.
Publish ==
  /\ count.publishes < MaxPublishes
  /\ count' = [count EXCEPT !.publishes = @ + 1]
  /\ page' = [page EXCEPT !.live = @ + 1]
  /\ UNCHANGED <<op, made, unseen, lost, ended>>

\* A control that breaks a rule stops there, so the other rules stay checkable.
Broken == unseen \/ lost \/ ended

Next ==
  /\ ~Broken
  /\ \/ Publish
     \/ \E b \in Builders : Try(b) \/ WantClose(b) \/ WantLive(b)
          \/ \E again \in BOOLEAN : Ask(b, again)

Both == Permutations(Builders)

Spec == Init /\ [][Next]_vars

DraftSeen == ~unseen

NothingLost == ~lost

OnlyTheDraft == ~ended

\* A draft says which live version it has in it, and tells the truth.
OverIsTrue == page.draft # 0 => page.over = made[page.draft]
====
