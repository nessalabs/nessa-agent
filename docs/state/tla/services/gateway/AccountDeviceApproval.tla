---- MODULE AccountDeviceApproval ----
\* One new device N asking one of the person's devices O to let it into the
\* account key, through a service that may be dishonest. The service carries
\* every message, so it can pass the real one on, put its own in its place,
\* answer again with something else, or hide it.
\* A six digit number is a hash of N's public key and nonce and of the answer
\* (O's nonce and the account's public key). Two numbers are the same when
\* both devices hold the same real values, or when the service has aimed: it
\* searched for a value of its own that gives the number the other device
\* already has. It can aim only when it knows everything the other number is
\* made of, so only after the other nonce was sent. A guess without aiming is
\* one in a million for each answer O gives. So O counts its answers, and the
\* service cannot make it forget one by ending an approval early.
\* N keeps the first answer it reads and only then shows its nonce. O keeps
\* the first promise it reads and only then answers. What a device kept is
\* saved before it speaks, so a restart cannot make it take a second value.
EXTENDS Naturals

CONSTANTS MaxRestarts, MaxAnswers

SaveBeforeSpeaking == TRUE
KeepFirst == TRUE
CheckPromise == TRUE
ShowAfterAnswer == TRUE
NewDeviceConfirms == TRUE
CheckOpened == TRUE
CountEveryAnswer == TRUE

VARIABLES
  promise,   \* what O holds as N's promise
  answer,    \* what N holds as the answer
  shown,     \* what O holds as N's public key and nonce
  nSpoke,    \* N has sent its nonce
  oSpoke,    \* O has sent its nonce
  nConfirmed,
  lock,      \* whom O locked the account secret for
  joined,    \* which account N believes it is in
  closed,    \* the approval is over: expired or closed by either side
  restarts,
  kept,      \* the answers O still counts
  answers    \* the answers O really gave, only to state a rule
vars == <<promise, answer, shown, nSpoke, oSpoke, nConfirmed, lock, joined,
          closed, restarts, kept, answers>>

\* "none": nothing held. "real": the honest value. "forged": the service's
\* own value, chosen without knowing the other number. "aimed": the service's
\* own value, searched for until both numbers are the same. "old": O's real
\* answer in an approval that is over for O.
Value == {"none", "real", "forged", "aimed", "old"}

TypeOK ==
  /\ promise \in {"none", "real", "forged"}
  /\ answer \in Value
  /\ shown \in Value
  /\ nSpoke \in BOOLEAN
  /\ oSpoke \in BOOLEAN
  /\ nConfirmed \in BOOLEAN
  /\ lock \in {"none", "new_device", "service"}
  /\ joined \in {"none", "account", "service"}
  /\ closed \in BOOLEAN
  /\ restarts \in 0..MaxRestarts
  /\ kept \in 0..MaxAnswers
  /\ answers \in 0..(MaxAnswers + 1)

Init ==
  /\ promise = "none"
  /\ answer = "none"
  /\ shown = "none"
  /\ nSpoke = FALSE
  /\ oSpoke = FALSE
  /\ nConfirmed = FALSE
  /\ lock = "none"
  /\ joined = "none"
  /\ closed = FALSE
  /\ restarts = 0
  /\ kept = 0
  /\ answers = 0

SameNumber ==
  /\ answer # "none"
  /\ shown # "none"
  /\ \/ answer = "real" /\ shown = "real"
     \/ answer = "aimed"
     \/ shown = "aimed"

\* A value that was aimed at another value no longer fits once that changes.
Missed(value) == IF value = "aimed" THEN "forged" ELSE value

OReadsPromise(value) ==
  /\ ~closed
  /\ promise = "none"
  /\ promise' = value
  /\ UNCHANGED <<answer, shown, nSpoke, oSpoke, nConfirmed, lock, joined, closed, restarts, kept, answers>>

OAnswers ==
  /\ ~closed
  /\ promise # "none"
  /\ ~oSpoke
  /\ kept < MaxAnswers
  /\ answers <= MaxAnswers
  /\ oSpoke' = TRUE
  /\ kept' = kept + 1
  /\ answers' = answers + 1
  /\ UNCHANGED <<promise, answer, shown, nSpoke, nConfirmed, lock, joined, closed, restarts>>

\* The service says this approval is over and shows O another one in the new
\* device's name.
ServiceStartsAnother ==
  /\ ~closed
  /\ oSpoke
  /\ lock = "none"
  /\ promise' = "none"
  /\ shown' = "none"
  /\ oSpoke' = FALSE
  /\ answer' = IF answer = "real" THEN "old" ELSE Missed(answer)
  /\ kept' = IF CountEveryAnswer THEN kept ELSE kept - 1
  /\ UNCHANGED <<nSpoke, nConfirmed, lock, joined, closed, restarts, answers>>

\* The service knows O's number as soon as O has spoken and it has settled
\* what O will be shown, and needs N's nonce to aim at it.
CanAimAnswer == nSpoke /\ oSpoke /\ shown # "none"

NReadsAnswer(value) ==
  /\ ~closed
  /\ ~nConfirmed
  /\ answer = "none" \/ (~KeepFirst /\ joined = "none")
  /\ value = "real" => oSpoke
  /\ value = "aimed" => CanAimAnswer
  /\ answer' = value
  /\ shown' = Missed(shown)
  /\ UNCHANGED <<promise, nSpoke, oSpoke, nConfirmed, lock, joined, closed, restarts, kept, answers>>

NShows ==
  /\ ~closed
  /\ ~nSpoke
  /\ ShowAfterAnswer => answer # "none"
  /\ nSpoke' = TRUE
  /\ UNCHANGED <<promise, answer, shown, oSpoke, nConfirmed, lock, joined, closed, restarts, kept, answers>>

\* A forged key and nonce fit a promise made for them. One searched for after
\* the promise does not.
OReadsShown(value) ==
  /\ ~closed
  /\ oSpoke
  /\ shown = "none" \/ (~KeepFirst /\ lock = "none")
  /\ value = "real" => nSpoke
  /\ value = "aimed" => nSpoke /\ answer # "none"
  /\ CheckPromise => \/ value = "real" /\ promise = "real"
                     \/ value = "forged" /\ promise = "forged"
  /\ shown' = value
  /\ answer' = Missed(answer)
  /\ UNCHANGED <<promise, nSpoke, oSpoke, nConfirmed, lock, joined, closed, restarts, kept, answers>>

\* The person looks at both screens and confirms only equal numbers.
PersonConfirmsOnN ==
  /\ ~closed
  /\ ~nConfirmed
  /\ nSpoke
  /\ SameNumber
  /\ nConfirmed' = TRUE
  /\ UNCHANGED <<promise, answer, shown, nSpoke, oSpoke, lock, joined, closed, restarts, kept, answers>>

PersonConfirmsOnO ==
  /\ ~closed
  /\ lock = "none"
  /\ SameNumber
  /\ lock' = IF shown = "real" THEN "new_device" ELSE "service"
  /\ UNCHANGED <<promise, answer, shown, nSpoke, oSpoke, nConfirmed, joined, closed, restarts, kept, answers>>

\* Anyone can lock a secret of their own for N's public key, so the service
\* can hand N a lock whenever it likes. N may finish after the approval is
\* over: a lock counts, not the approval.
NOpens(whose) ==
  /\ joined = "none"
  /\ answer # "none"
  /\ nSpoke
  /\ NewDeviceConfirms => nConfirmed
  /\ whose = "account" => lock = "new_device"
  /\ CheckOpened => (whose = "account") = (answer \in {"real", "old"})
  /\ joined' = whose
  /\ UNCHANGED <<promise, answer, shown, nSpoke, oSpoke, nConfirmed, lock, closed, restarts, kept, answers>>

Close ==
  /\ ~closed
  /\ closed' = TRUE
  /\ UNCHANGED <<promise, answer, shown, nSpoke, oSpoke, nConfirmed, lock, joined, restarts, kept, answers>>

\* Saved values survive. Otherwise the device forgets what it read, though it
\* already spoke, and reads again.
NRestarts ==
  /\ restarts < MaxRestarts
  /\ joined = "none"
  /\ restarts' = restarts + 1
  /\ answer' = IF SaveBeforeSpeaking THEN answer ELSE "none"
  /\ nConfirmed' = (SaveBeforeSpeaking /\ nConfirmed)
  /\ shown' = IF SaveBeforeSpeaking THEN shown ELSE Missed(shown)
  /\ UNCHANGED <<promise, nSpoke, oSpoke, lock, joined, closed, kept, answers>>

ORestarts ==
  /\ restarts < MaxRestarts
  /\ lock = "none"
  /\ restarts' = restarts + 1
  /\ promise' = IF SaveBeforeSpeaking THEN promise ELSE "none"
  /\ shown' = IF SaveBeforeSpeaking THEN shown ELSE "none"
  /\ answer' = IF SaveBeforeSpeaking THEN answer ELSE Missed(answer)
  /\ UNCHANGED <<nSpoke, oSpoke, nConfirmed, lock, joined, closed, kept, answers>>

Next ==
  \/ \E value \in {"real", "forged"}: OReadsPromise(value)
  \/ OAnswers
  \/ ServiceStartsAnother
  \/ \E value \in {"real", "forged", "aimed"}: NReadsAnswer(value)
  \/ NShows
  \/ \E value \in {"real", "forged", "aimed"}: OReadsShown(value)
  \/ PersonConfirmsOnN
  \/ PersonConfirmsOnO
  \/ \E whose \in {"account", "service"}: NOpens(whose)
  \/ Close
  \/ NRestarts
  \/ ORestarts

Spec == Init /\ [][Next]_vars

\* Must be reachable: checked by a probe that expects it to break.
NobodyEverJoins == joined # "account"

\* The account secret is never locked for the service.
OnlyTheNewDeviceIsLetIn == lock # "service"

\* The service gets no more blind guesses than this at the number.
FewGuesses == answers <= MaxAnswers

\* N never ends up in an account the service made for it.
NeverInAStrangersAccount == joined # "service"

\* N counts as in only when a device of the person let it in and both
\* screens were confirmed.
InMeansLetIn == joined = "account" => lock = "new_device" /\ nConfirmed
====
