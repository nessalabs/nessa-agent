-------------------------- MODULE SpeechModelFile --------------------------
EXTENDS Naturals, FiniteSets

VARIABLE s

NoJob == 0

Init ==
    s = [open |-> TRUE, runs |-> 1, tries |-> 0, attempts |-> 0, job |-> NoJob,
         phase |-> "None", live |-> {}, parts |-> {}, file |-> "None",
         waiting |-> 0, left |-> FALSE, asked |-> {}, dropped |-> {}, fault |-> "None"]

Part(job) == {part \in s.parts : part.path = job}

Speak ==
    /\ s.open /\ s.waiting = 0 /\ s.attempts < 2
    /\ LET attempt == s.attempts + 1
           begin == s.file = "None" /\ s.job = NoJob
           job == s.tries + 1
       IN s' = IF s.file # "None"
               THEN [s EXCEPT !.attempts = attempt, !.asked = @ \cup {attempt}]
               ELSE [s EXCEPT !.attempts = attempt, !.waiting = attempt,
                       !.job = IF begin THEN job ELSE @,
                       !.tries = IF begin THEN job ELSE @,
                       !.phase = IF begin THEN "Getting" ELSE @,
                       !.live = IF begin THEN @ \cup {job} ELSE @,
                       !.parts = IF begin THEN {p \in @ : p.path # job} \cup {[path |-> job, by |-> {job}]} ELSE @]

StopWaiting(state) ==
    [state EXCEPT !.dropped = @ \cup ({state.waiting} \ {0}), !.waiting = 0]

Cancel ==
    /\ s.open /\ s.waiting # 0
    /\ s' = [StopWaiting(s) EXCEPT !.job = NoJob, !.phase = "None"]

Leave ==
    /\ s.open /\ s.waiting # 0
    /\ s' = StopWaiting(s)

Ended(job) ==
    /\ job \in s.live /\ job # s.job
    /\ s' = [s EXCEPT !.live = @ \ {job}, !.parts = {p \in @ : p.path # job}]

Fetched(job) ==
    /\ job \in s.live
    /\ IF job = s.job /\ s.phase = "Getting"
       THEN s' = [s EXCEPT !.phase = "Checking"]
       ELSE UNCHANGED s

Failed(job) ==
    /\ job \in s.live /\ job = s.job
    /\ s' = [StopWaiting(s) EXCEPT !.job = NoJob, !.phase = "None"]

Checked(job, good) ==
    /\ job \in s.live
    /\ LET current == job = s.job /\ s.phase = "Checking"
           apply == current
           own == \A part \in Part(job) : part.by = {job}
           keep == good
       IN IF ~apply THEN UNCHANGED s
          ELSE IF ~keep THEN s' = [StopWaiting(s) EXCEPT !.job = NoJob, !.phase = "None"]
          ELSE s' = [s EXCEPT !.job = NoJob, !.phase = "None",
                       !.live = @ \ {job}, !.parts = {p \in @ : p.path # job},
                       !.file = IF good /\ own THEN "Good" ELSE "Bad",
                       !.asked = @ \cup ({s.waiting} \ {0}), !.waiting = 0,
                       !.fault = IF ~current THEN "StaleResult" ELSE @]

Quit ==
    /\ s.open /\ s.runs < 2
    /\ s' = [StopWaiting(s) EXCEPT !.open = FALSE, !.job = NoJob, !.phase = "None", !.live = {}]

Open ==
    /\ ~s.open
    /\ s' = [s EXCEPT !.open = TRUE, !.runs = @ + 1, !.parts = {}]

Unreadable ==
    /\ s.open /\ s.file # "None" /\ s.tries < 2
    /\ s' = [s EXCEPT !.file = "None"]

Next ==
    /\ s.fault = "None"
    /\ \/ Speak \/ Cancel \/ Leave \/ Quit \/ Open \/ Unreadable
       \/ \E job \in 1..3: Ended(job) \/ Fetched(job) \/ Failed(job)
            \/ \E good \in BOOLEAN: Checked(job, good)

OnlyACheckedFileIsUsed == s.file # "Bad"
OnlyTheCurrentDownloadCounts == s.fault # "StaleResult"
DroppedNeverAsks == s.asked \cap s.dropped = {}
WaitingHasADownload == s.waiting # 0 => s.job # NoJob /\ s.job \in s.live
NoPartLeftBehind == s.open /\ s.live = {} => s.parts = {}
EachDownloadHasItsOwnPart == \A part \in s.parts : Cardinality(part.by) = 1

=============================================================================
