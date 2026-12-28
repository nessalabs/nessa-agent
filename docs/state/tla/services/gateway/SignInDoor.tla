---- MODULE SignInDoor ----
\* One owner of "this sign-in to Nessa Cloud still counts". Whoever works for
\* the signed-in person gets a pass with a number that is never used again, and
\* holds it from before the first write until the last.
\* Signing out, and signing in over a sign-in, shut the door first, wait for
\* those who hold a pass, stop what takes too long, and only then change what
\* the vault says. When that change fails the same person stays signed in, with
\* a new pass.
\* Who is signed in is read from the vault. A read can end after the sign-in
\* it found is already ending.
EXTENDS Naturals

CONSTANTS MaxPass, Nobody

CompareTheNumber == TRUE
ShutTheDoorFirst == TRUE
WaitForHolders == TRUE
DropAReadWhileItEnds == TRUE
DropAnOldRead == TRUE

People == {"ann", "bob"}
Works == {"one", "two"}

VARIABLES
  number,  \* how many passes there were
  saved,   \* who the vault says is signed in, or Nobody
  known,   \* whose pass the door gives, or Nobody
  door,    \* "none" while nobody was read, "open", "shut" while a sign-in ends
  leaving, \* whether somebody is signing out, or somebody else signing in
  read,    \* whom a read found that has not ended, or Nobody
  work,    \* what each piece of work is doing
  wrong    \* whether a change was made for somebody who was not signed in
vars == <<number, saved, known, door, leaving, read, work, wrong>>

Idle == [at |-> "idle", for |-> Nobody, pass |-> 0]

TypeOK ==
  /\ number \in 0..MaxPass
  /\ saved \in People \cup {Nobody}
  /\ known \in People \cup {Nobody}
  /\ door \in {"none", "open", "shut"}
  /\ read \in People \cup {Nobody}
  /\ leaving \in BOOLEAN
  /\ work \in [Works -> [at : {"idle", "started", "holds"},
                         for : People \cup {Nobody}, pass : 0..MaxPass]]
  /\ wrong \in BOOLEAN

Init ==
  /\ number = 0
  /\ saved = "ann"
  /\ known = Nobody
  /\ door = "none"
  /\ leaving = FALSE
  /\ read = Nobody
  /\ work = [w \in Works |-> Idle]
  /\ wrong = FALSE

Looks ==
  /\ door = "none"
  /\ read = Nobody
  /\ read' = saved
  /\ UNCHANGED <<number, saved, known, door, leaving, work, wrong>>

\* The read ends. It opens the door unless somebody is signing out.
Knows ==
  /\ read # Nobody
  /\ number < MaxPass
  /\ read' = Nobody
  /\ IF ~DropAReadWhileItEnds \/ door = "none"
     THEN /\ door' = "open"
          /\ number' = number + 1
          /\ known' = read
     ELSE UNCHANGED <<door, number, known>>
  /\ UNCHANGED <<saved, leaving, work, wrong>>

Starts(w) ==
  /\ door = "open"
  /\ work[w].at = "idle"
  /\ work' = [work EXCEPT ![w] = [at |-> "started", for |-> known, pass |-> number]]
  /\ UNCHANGED <<number, saved, known, door, leaving, read, wrong>>

Current(w) ==
  IF CompareTheNumber THEN work[w].pass = number ELSE work[w].for = known

\* Work that comes too late is refused.
Holds(w) ==
  /\ work[w].at = "started"
  /\ work' = [work EXCEPT ![w] =
       IF door = "open" /\ Current(w) THEN [@ EXCEPT !.at = "holds"] ELSE Idle]
  /\ UNCHANGED <<number, saved, known, door, leaving, read, wrong>>

Writes(w) ==
  /\ work[w].at = "holds"
  /\ wrong' = (wrong \/ work[w].for # saved \/ work[w].pass # number)
  /\ work' = [work EXCEPT ![w] = Idle]
  /\ UNCHANGED <<number, saved, known, door, leaving, read>>

SomebodyHolds == \E w \in Works : work[w].at = "holds"

Ends ==
  /\ door # "shut"
  /\ saved # Nobody
  /\ door' = "shut"
  /\ leaving' = TRUE
  /\ UNCHANGED <<number, saved, known, read, work, wrong>>

Stops(w) ==
  /\ door = "shut"
  /\ work[w].at = "holds"
  /\ work' = [work EXCEPT ![w] = Idle]
  /\ UNCHANGED <<number, saved, known, door, leaving, read, wrong>>

\* The person is signed out, somebody else is signed in instead, or the vault
\* could not be changed and everything is as it was. A read from before that
\* counts for nothing.
Ended(who) ==
  /\ IF ShutTheDoorFirst THEN door = "shut" ELSE door # "none"
  /\ ~WaitForHolders \/ ~ShutTheDoorFirst \/ ~SomebodyHolds
  /\ saved' = who
  /\ known' = Nobody
  /\ door' = "none"
  /\ leaving' = FALSE
  /\ read' = IF DropAnOldRead THEN Nobody ELSE read
  /\ UNCHANGED <<number, work, wrong>>

SignsIn(who) ==
  /\ saved = Nobody
  /\ saved' = who
  /\ UNCHANGED <<number, known, door, leaving, read, work, wrong>>

\* After a wrong change there is nothing more to learn.
Next ==
  /\ ~wrong
  /\ \/ Looks \/ Knows \/ Ends
     \/ \E w \in Works : Starts(w) \/ Holds(w) \/ Writes(w) \/ Stops(w)
     \/ \E who \in People \cup {Nobody} : Ended(who)
     \/ \E who \in People : SignsIn(who)

Spec == Init /\ [][Next]_vars
        /\ \A w \in Works : WF_vars(Stops(w))
        /\ WF_vars(\E who \in People \cup {Nobody} : Ended(who))

NothingChangedForAnother == ~wrong
\* While work holds its pass, its person stays signed in.
HeldSignInStays ==
  \A w \in Works : work[w].at = "holds" =>
    saved = work[w].for /\ known = work[w].for /\ work[w].pass = number
NoPassWhileItEnds == leaving => door = "shut"
ThePassIsForWhoIsSignedIn == door = "open" => known = saved
SignOutEnds == (door = "shut") ~> (door # "shut")
====
