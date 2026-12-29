---------------- MODULE ConversationStoreReset ----------------
\* Opening the conversations folder: the metadata file and the channels file
\* are each absent, older, near, current or newer than this build. Near is
\* older, but at a version an upgrade step starts from, so the file is brought
\* to the current version in place. Any older file and no newer
\* one moves the whole folder aside in one rename (sessions
\* included) and starts empty; any newer file refuses and leaves everything.
\* A crash can happen between any two steps; the next start runs again.
VARIABLES meta, chan, sessions, aside, phase, meta0, chan0
vars == <<meta, chan, sessions, aside, phase, meta0, chan0>>
Gen == {"none", "old", "near", "cur", "new"}
Older == meta = "old" \/ chan = "old"
Newer == meta = "new" \/ chan = "new"
Held(file) == IF file = "near" THEN "cur" ELSE file
Init ==
  /\ meta \in Gen /\ chan \in Gen
  /\ sessions = Held(meta)
  /\ aside = FALSE /\ phase = "Start"
  /\ meta0 = meta /\ chan0 = chan
Reset ==
  /\ phase = "Start" /\ Older /\ ~Newer
  /\ meta' = "none" /\ chan' = "none" /\ sessions' = "none"
  /\ aside' = TRUE
  /\ UNCHANGED <<phase, meta0, chan0>>
DropAside ==
  /\ aside /\ aside' = FALSE
  /\ UNCHANGED <<meta, chan, sessions, phase, meta0, chan0>>
CreateMeta ==
  /\ phase = "Start" /\ ~Older /\ ~Newer /\ meta = "none"
  /\ meta' = "cur"
  /\ UNCHANGED <<chan, sessions, aside, phase, meta0, chan0>>
CreateChan ==
  /\ phase = "Start" /\ ~Older /\ ~Newer /\ chan = "none"
  /\ chan' = "cur"
  /\ UNCHANGED <<meta, sessions, aside, phase, meta0, chan0>>
UpgradeMeta ==
  /\ phase = "Start" /\ ~Older /\ ~Newer /\ meta = "near"
  /\ meta' = "cur"
  /\ UNCHANGED <<chan, sessions, aside, phase, meta0, chan0>>
UpgradeChan ==
  /\ phase = "Start" /\ ~Older /\ ~Newer /\ chan = "near"
  /\ chan' = "cur"
  /\ UNCHANGED <<meta, sessions, aside, phase, meta0, chan0>>
Open ==
  /\ phase = "Start" /\ ~Older /\ ~Newer /\ meta = "cur" /\ chan = "cur"
  /\ phase' = "Opened"
  /\ UNCHANGED <<meta, chan, sessions, aside, meta0, chan0>>
Write ==
  /\ phase = "Opened" /\ sessions' = "cur"
  /\ UNCHANGED <<meta, chan, aside, phase, meta0, chan0>>
Refuse ==
  /\ phase = "Start" /\ Newer
  /\ phase' = "Refused"
  /\ UNCHANGED <<meta, chan, sessions, aside, meta0, chan0>>
Crash ==
  /\ phase' = "Start"
  /\ UNCHANGED <<meta, chan, sessions, aside, meta0, chan0>>
Next == Reset \/ DropAside \/ CreateMeta \/ CreateChan \/ UpgradeMeta \/ UpgradeChan \/ Open \/ Write \/ Refuse \/ Crash
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ meta \in Gen /\ chan \in Gen /\ sessions \in Gen
  /\ aside \in BOOLEAN /\ phase \in {"Start", "Opened", "Refused"}
NeverOpensOld == phase = "Opened" => meta = "cur" /\ chan = "cur"
NoOrphanSessions == phase = "Opened" => sessions \in {"none", "cur"}
NewerPreserved ==
  /\ meta0 = "new" => meta = "new"
  /\ chan0 = "new" => chan = "new"
  /\ (meta0 = "new" \/ chan0 = "new") =>
       ~aside /\ sessions = Held(meta0)
CurrentKept == 
  (meta0 = "cur" /\ chan0 \notin {"old", "new"}) => meta = "cur" /\ sessions = "cur"
NearKept ==
  /\ (meta0 \notin {"old", "new"} /\ chan0 = "near") => chan \in {"near", "cur"}
  /\ (meta0 = "near" /\ chan0 \notin {"old", "new"}) =>
       meta \in {"near", "cur"} /\ sessions = "cur"
=============================================================================
