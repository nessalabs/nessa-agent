---- MODULE CloudArea ----
\* One call that the gateway's cloud area answers, and the vault codes the area
\* works with. The person can sign out, somebody else can sign in, and the vault
\* can lock and open again, at any moment. What a call asked of Nessa Cloud can
\* still happen there after the call was answered.
EXTENDS Naturals

CONSTANTS MaxOpenings

AskWhoseAccount == TRUE
LookBeforeAsking == TRUE
LookBeforeShowing == TRUE
SayUnknownWhenUnsure == TRUE
HearOfEachOpening == TRUE
LookBeforeUsingCodes == TRUE

VARIABLES
  signedIn, \* the account signed in to Nessa Cloud, 0 for none. Never comes back
  vault,    \* "open" or "locked"
  openings, \* how often the vault opened
  hears,    \* the area has still to hear of the newest opening
  lent,     \* the opening whose codes the area was lent
  person,   \* whose account the person asking may use
  kind,     \* "read" or "change"
  call,     \* "asked", "held" or "over"
  held,     \* the sign-in the call works for
  change,   \* "none", "asked", "made" or "refused", at Nessa Cloud
  told,     \* what the person heard
  strayed   \* something was asked, shown or read for a sign-in or opening that ended
vars == <<signedIn, vault, openings, hears, lent, person, kind, call, held, change, told,
          strayed>>

Accounts == 1..2

TypeOK ==
  /\ signedIn \in 0..2
  /\ vault \in {"open", "locked"}
  /\ openings \in 0..MaxOpenings
  /\ hears \in BOOLEAN
  /\ lent \in 0..MaxOpenings
  /\ person \in Accounts
  /\ kind \in {"read", "change"}
  /\ call \in {"asked", "held", "over"}
  /\ held \in 0..2
  /\ change \in {"none", "asked", "made", "refused"}
  /\ told \in {"nothing", "shown", "done", "no", "unknown"}
  /\ strayed \in BOOLEAN

Init ==
  /\ signedIn = 1
  /\ vault = "locked"
  /\ openings = 0
  /\ hears = FALSE
  /\ lent = 0
  /\ person \in Accounts
  /\ kind \in {"read", "change"}
  /\ call = "asked"
  /\ held = 0
  /\ change = "none"
  /\ told = "nothing"
  /\ strayed = FALSE

StillCounts == held = signedIn /\ vault = "open"

SignInChanges ==
  /\ signedIn < 2
  /\ \/ signedIn' = 0
     \/ signedIn' = 2
  /\ signedIn' # signedIn
  /\ UNCHANGED <<vault, openings, hears, lent, person, kind, call, held, change, told, strayed>>

VaultLocks ==
  /\ vault = "open"
  /\ vault' = "locked"
  /\ hears' = FALSE
  /\ UNCHANGED <<signedIn, openings, lent, person, kind, call, held, change, told, strayed>>

VaultOpens ==
  /\ vault = "locked"
  /\ openings < MaxOpenings
  /\ vault' = "open"
  /\ openings' = openings + 1
  /\ hears' = (HearOfEachOpening \/ openings = 0)
  /\ UNCHANGED <<signedIn, lent, person, kind, call, held, change, told, strayed>>

AreaHears ==
  /\ hears
  /\ hears' = FALSE
  /\ lent' = openings
  /\ UNCHANGED <<signedIn, vault, openings, person, kind, call, held, change, told, strayed>>

\* The area reads a code from the vault, to work on the account key.
AreaUsesCodes ==
  /\ lent # 0
  /\ LookBeforeUsingCodes => vault = "open" /\ lent = openings
  /\ strayed' = (strayed \/ vault # "open" \/ lent # openings)
  /\ UNCHANGED <<signedIn, vault, openings, hears, lent, person, kind, call, held, change, told>>

Ends(what) ==
  /\ call' = "over"
  /\ told' = what

\* Cedar is asked whether this account is the person's own.
IsLetIn ==
  /\ call = "asked"
  /\ vault = "open"
  /\ signedIn # 0
  /\ AskWhoseAccount => person = signedIn
  /\ held' = signedIn
  /\ call' = "held"
  /\ UNCHANGED <<signedIn, vault, openings, hears, lent, person, kind, change, told, strayed>>

IsRefused ==
  /\ call = "asked"
  /\ Ends("no")
  /\ UNCHANGED <<signedIn, vault, openings, hears, lent, person, kind, held, change, strayed>>

AsksTheCloud ==
  /\ call = "held"
  /\ kind = "change"
  /\ change = "none"
  /\ LookBeforeAsking => StillCounts
  /\ change' = "asked"
  /\ strayed' = (strayed \/ ~StillCounts)
  /\ UNCHANGED <<signedIn, vault, openings, hears, lent, person, kind, call, held, told>>

\* It may happen long after the call was answered.
TheCloudDecides ==
  /\ change = "asked"
  /\ change' \in {"made", "refused"}
  /\ UNCHANGED <<signedIn, vault, openings, hears, lent, person, kind, call, held, told, strayed>>

Shows ==
  /\ call = "held"
  /\ kind = "read"
  /\ LookBeforeShowing => StillCounts
  /\ Ends("shown")
  /\ strayed' = (strayed \/ ~StillCounts)
  /\ UNCHANGED <<signedIn, vault, openings, hears, lent, person, kind, held, change>>

AnswersTheChange ==
  /\ call = "held"
  /\ \/ change = "made" /\ StillCounts /\ Ends("done")
     \/ change = "refused" /\ Ends("no")
     \/ /\ change \in {"asked", "made"}
        /\ Ends(IF SayUnknownWhenUnsure THEN "unknown" ELSE "no")
  /\ UNCHANGED <<signedIn, vault, openings, hears, lent, person, kind, held, change, strayed>>

EndsWithNothingAsked ==
  /\ call = "held"
  /\ change = "none"
  /\ Ends("no")
  /\ UNCHANGED <<signedIn, vault, openings, hears, lent, person, kind, held, change, strayed>>

Next ==
  /\ ~strayed
  /\ \/ SignInChanges
     \/ VaultLocks
     \/ VaultOpens
     \/ AreaHears
     \/ AreaUsesCodes
     \/ IsLetIn
     \/ IsRefused
     \/ AsksTheCloud
     \/ TheCloudDecides
     \/ Shows
     \/ AnswersTheChange
     \/ EndsWithNothingAsked

Spec == Init /\ [][Next]_vars

\* Must be reachable: a probe expects each to break.
NeverMadeUnheard == ~(told = "unknown" /\ change = "made")
NeverLentAgain == ~(lent = 2 /\ vault = "open")

\* A call works for the account of the person who asked.
OnlyTheirOwn == held # 0 => held = person

\* Nothing is asked, shown or read for a sign-in or an opening that ended.
NothingAfterItsEnd == ~strayed

\* "No" is said only when the change is not made, and never will be.
NoIsTrue == told = "no" => change \in {"none", "refused"}

\* "Done" is said only when it is made.
DoneIsTrue == told = "done" => change = "made"

\* While the vault is open, the area has its codes or is about to be lent them.
ReadyOnceOpen == vault = "open" => hears \/ lent = openings
====
