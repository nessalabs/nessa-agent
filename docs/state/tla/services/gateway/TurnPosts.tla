---- MODULE TurnPosts ----
\* What a chat that shows only posts shows of each turn.
\*
\* Owners, one fact each:
\*  - the chat's history owns who started a turn, where in it a message the
\*    person wrote while it ran went in, each post and the place it was made
\*    at, and how the turn ended;
\*  - nothing else is saved: what a turn shows is worked out from those.
\* A place is how many steps the turn had taken. A message that goes in and a
\* post made at the same place have no order between them, so such a post is
\* not taken as an answer.
\* The agent is told a post shows only once it is saved. A gateway restart
\* ends the running turn as failed, and keeps what was saved.
EXTENDS Naturals

VARIABLES st, origin, step, wrote, posts, told, writes
vars == <<st, origin, step, wrote, posts, told, writes>>

\* What a turn shows depends on that turn alone, so one is enough.
Turns == {1}
MaxStep == 2
MaxWrites == 2
States == {"none", "queued", "running", "done", "failed"}
Origins == {"person", "other"}
Places == 0..MaxStep
\* A turn the person stops ends as done here: how it ended changes nothing
\* but whether a failure shows.
Ended == {"done", "failed"}

Init ==
    /\ st = [t \in Turns |-> "none"]
    /\ origin = [t \in Turns |-> "other"]
    /\ step = [t \in Turns |-> 0]
    /\ wrote = [t \in Turns |-> {}]
    /\ posts = [t \in Turns |-> {}]
    /\ told = [t \in Turns |-> {}]
    /\ writes = 0

\* A report or another chat's message starts a turn.
Woken(t) ==
    /\ st[t] = "none"
    /\ st' = [st EXCEPT ![t] = "queued"]
    /\ origin' = [origin EXCEPT ![t] = "other"]
    /\ UNCHANGED <<step, wrote, posts, told, writes>>

\* The person writes, and their message is a turn of its own.
Writes(t) ==
    /\ writes < MaxWrites /\ writes' = writes + 1
    /\ st[t] = "none"
    /\ st' = [st EXCEPT ![t] = "queued"]
    /\ origin' = [origin EXCEPT ![t] = "person"]
    /\ UNCHANGED <<step, wrote, posts, told>>

\* The person writes, and their message goes into the running turn.
\* Only the place of the last one is kept: an answer comes after them all.
WritesInto(t) ==
    /\ writes < MaxWrites /\ writes' = writes + 1
    /\ st[t] = "running"
    /\ wrote' = [wrote EXCEPT ![t] = {step[t]}]
    /\ UNCHANGED <<st, origin, step, posts, told>>

Start(t) ==
    /\ st[t] = "queued"
    /\ st' = [st EXCEPT ![t] = "running"]
    /\ UNCHANGED <<origin, step, wrote, posts, told, writes>>

Works(t) ==
    /\ st[t] = "running" /\ step[t] < MaxStep
    /\ step' = [step EXCEPT ![t] = @ + 1]
    /\ UNCHANGED <<st, origin, wrote, posts, told, writes>>

\* The agent posts: the post is saved at the place the turn has reached. One
\* that could not be saved is refused and changes nothing here. It makes one
\* post at a time, and only the place of the last one is kept.
Posts(t) ==
    /\ st[t] = "running" /\ told[t] = posts[t]
    /\ posts' = [posts EXCEPT ![t] = {step[t]}]
    /\ told' = [told EXCEPT ![t] = {}]
    /\ UNCHANGED <<st, origin, step, wrote, writes>>

\* The agent is told a saved post shows.
Tells(t) ==
    /\ st[t] = "running"
    /\ \E p \in posts[t] \ told[t] : told' = [told EXCEPT ![t] = @ \cup {p}]
    /\ UNCHANGED <<st, origin, step, wrote, posts, writes>>

Ends(t) ==
    /\ st[t] = "running"
    /\ \E how \in Ended : st' = [st EXCEPT ![t] = how]
    /\ UNCHANGED <<origin, step, wrote, posts, told, writes>>

Crash ==
    /\ \E t \in Turns : st[t] = "running"
    /\ st' = [t \in Turns |-> IF st[t] = "running" THEN "failed" ELSE st[t]]
    /\ UNCHANGED <<origin, step, wrote, posts, told, writes>>

Next ==
    \/ Crash
    \/ \E t \in Turns : Woken(t) \/ Writes(t) \/ WritesInto(t) \/ Start(t)
                        \/ Works(t) \/ Posts(t) \/ Tells(t)
                        \/ Ends(t)

Spec == Init /\ [][Next]_vars

\* What the turn shows beside its posts, a failure and the person's own
\* messages, which always show.
AnsweredAfter(t) ==
    IF wrote[t] = {} THEN posts[t] # {}
    ELSE \E p \in posts[t] : \A w \in wrote[t] : p > w
Owes(t) == origin[t] = "person" \/ wrote[t] # {}
Shows(t) ==
    IF st[t] \notin Ended THEN "working"
    ELSE IF Owes(t) /\ ~AnsweredAfter(t) THEN "reply"
    ELSE "posts"

TypeOK ==
    /\ st \in [Turns -> States] /\ origin \in [Turns -> Origins]
    /\ step \in [Turns -> Places]
    /\ wrote \in [Turns -> SUBSET Places] /\ posts \in [Turns -> SUBSET Places]
    /\ told \in [Turns -> SUBSET Places]

\* A turn the person wrote to never ends with only a post made before what
\* they wrote last, or with nothing: its reply shows.
ThePersonIsAnswered ==
    \A t \in Turns :
      st[t] \in Ended /\ (origin[t] = "person" \/ wrote[t] # {}) =>
        \/ Shows(t) = "reply"
        \/ \E p \in posts[t] : \A w \in wrote[t] : p > w

\* A turn nobody wrote to shows nothing but its posts, so it can end silently.
BackgroundIsSilent ==
    \A t \in Turns :
      st[t] \in Ended /\ origin[t] = "other" /\ wrote[t] = {} => Shows(t) = "posts"

\* What the agent was told shows is saved, whatever the turn or the gateway did.
ToldIsSaved == \A t \in Turns : told[t] \subseteq posts[t]

\* A turn that ended never looks like one still working.
EndedIsNotWorking == \A t \in Turns : st[t] \in Ended => Shows(t) # "working"

====
