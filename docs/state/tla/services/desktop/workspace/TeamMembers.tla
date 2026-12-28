------------------------------ MODULE TeamMembers -----------------------------
\* Settings › Teams adds people to a team, and removes one, from its page.
\* The page shows the team's people as read at a registry revision. Add
\* people… sends one groups.addMember per picked person, in turn: the first
\* names the revision the page read and each next one the revision the last
\* answer gave. The gateway saves a change only from the revision now; any
\* other is refused and the batch stops there, never replayed. A person the
\* team already holds counts as added. After every change, settled or
\* refused, the page reads its people again, so what it shows is never older
\* than its own last change. Another admin may change the team at any time.
EXTENDS Naturals, FiniteSets
CONSTANT MaxRev
People == {"p", "q"}
VARIABLES rev, in, shown, shownRev, reading, readRev, readIn, todo, known,
          picked, mine, needRead, refused, quiet, stale
vars == <<rev, in, shown, shownRev, reading, readRev, readIn, todo, known,
          picked, mine, needRead, refused, quiet, stale>>
reads == <<shown, shownRev, reading, readRev, readIn>>

Init == rev = 0 /\ in = {} /\ shown = {} /\ shownRev = 0
  /\ reading = FALSE /\ readRev = 0 /\ readIn = {}
  /\ todo = {} /\ known = 0 /\ picked = {} /\ mine = 0
  /\ needRead = FALSE /\ refused = FALSE /\ quiet = TRUE /\ stale = FALSE

\* Another admin puts a person in the team or takes them out.
Other(p) == rev < MaxRev
  /\ in' = (IF p \in in THEN in \ {p} ELSE in \cup {p}) /\ rev' = rev + 1
  /\ quiet' = FALSE
  /\ UNCHANGED <<todo, known, picked, mine, needRead, refused, stale>> /\ UNCHANGED reads

\* The page asks for the team's people; the gateway answers what it holds now.
Ask == ~reading /\ reading' = TRUE /\ readRev' = rev /\ readIn' = in /\ needRead' = FALSE
  /\ UNCHANGED <<rev, in, shown, shownRev, todo, known, picked, mine, refused, quiet, stale>>

\* The answer lands. The page's revision is the newest it has learned, from a
\* read or from its own change's answer.
Arrive == reading /\ reading' = FALSE /\ shown' = readIn /\ shownRev' = readRev
  /\ known' = (IF readRev > known THEN readRev ELSE known)
  /\ UNCHANGED <<rev, in, readRev, readIn, todo, picked, mine, needRead, refused,
                 quiet, stale>>

\* Add people…: the person picks some of the organization's people the page
\* does not show in the team, and the batch starts from the revision known.
Start(s) == todo = {} /\ s # {} /\ s \subseteq People \ shown
  /\ todo' = s /\ picked' = s /\ refused' = FALSE /\ quiet' = (known = rev)
  /\ UNCHANGED <<rev, in, known, mine, needRead, stale>> /\ UNCHANGED reads

\* One add, naming the revision the page knows.
Step(p) == p \in todo
  /\ (IF known # rev
       THEN todo' = {} /\ refused' = TRUE /\ needRead' = TRUE
            /\ UNCHANGED <<rev, in, known, mine, stale>>
       ELSE IF p \in in
         THEN todo' = todo \ {p} /\ needRead' = TRUE
              /\ UNCHANGED <<rev, in, known, mine, refused, stale>>
         ELSE rev < MaxRev /\ in' = in \cup {p} /\ rev' = rev + 1 /\ known' = rev + 1
              /\ mine' = rev + 1 /\ todo' = todo \ {p} /\ needRead' = TRUE
              /\ stale' = (stale \/ known # rev)
              /\ UNCHANGED refused)
  /\ UNCHANGED <<picked, quiet>> /\ UNCHANGED reads

\* Remove: one person the page shows, from the revision known.
Remove(p) == todo = {} /\ p \in shown
  /\ quiet' = (known = rev)
  /\ (IF known # rev
       THEN refused' = TRUE /\ UNCHANGED <<rev, in, known, mine, stale>>
       ELSE IF p \in in
         THEN rev < MaxRev /\ in' = in \ {p} /\ rev' = rev + 1 /\ known' = rev + 1
              /\ mine' = rev + 1 /\ stale' = (stale \/ known # rev) /\ refused' = FALSE
         ELSE refused' = FALSE /\ UNCHANGED <<rev, in, known, mine, stale>>)
  /\ needRead' = TRUE
  /\ UNCHANGED <<todo, picked>> /\ UNCHANGED reads

Next == Ask \/ Arrive
  \/ \E p \in People : Other(p) \/ Step(p) \/ Remove(p)
  \/ \E s \in SUBSET People : Start(s)
Spec == Init /\ [][Next]_vars

TypeOK == rev \in 0..MaxRev /\ in \subseteq People /\ shown \subseteq People
  /\ shownRev \in 0..MaxRev /\ reading \in BOOLEAN /\ readRev \in 0..MaxRev
  /\ readIn \subseteq People /\ todo \subseteq People /\ known \in 0..MaxRev
  /\ picked \subseteq People /\ mine \in 0..MaxRev /\ needRead \in BOOLEAN
  /\ refused \in BOOLEAN /\ quiet \in BOOLEAN /\ stale \in BOOLEAN

\* No change is saved from a revision other than the one the registry holds.
SavedFromCurrent == ~stale
\* A refused batch sends nothing more.
StopsWhenRefused == refused => todo = {}
\* Started from the newest revision with nobody else changing the team, a
\* change is never refused: each step names the revision the last one made.
QuietChangesLand == quiet => ~refused
\* Once the page is done changing and reading, it shows its own last change.
ShowsOwnChange == (todo = {} /\ ~needRead /\ ~reading) => shownRev >= mine
==============================================================================
