--------------------------- MODULE DecisionTenets ---------------------------
EXTENDS Integers

CONSTANTS MaxRev, MaxGuesses

VARIABLES
  ruleState,
  rev,
  confirmedBy,
  propBaseRev,
  askState,
  askBasis,
  askCitedRev,
  shownStatus,
  guessDecisions,
  questionsOpened,
  openQuestions,
  lostEdit,
  askAcceptedBad,
  autoSettledStale,
  questionAfterDecline

vars == <<
  ruleState,
  rev,
  confirmedBy,
  propBaseRev,
  askState,
  askBasis,
  askCitedRev,
  shownStatus,
  guessDecisions,
  questionsOpened,
  openQuestions,
  lostEdit,
  askAcceptedBad,
  autoSettledStale,
  questionAfterDecline
>>

LiveBasis(rs, r, aSt, aB, aRev) ==
  IF aSt = "waiting" /\ aB = "rule" THEN
    IF rs = "confirmed" /\ r = aRev THEN "current"
    ELSE IF rs = "confirmed" THEN "changed"
    ELSE "retired"
  ELSE "none"

Init ==
  /\ ruleState = "none"
  /\ rev = 0
  /\ confirmedBy = "none"
  /\ propBaseRev = -1
  /\ askState = "none"
  /\ askBasis = "none"
  /\ askCitedRev = 0
  /\ shownStatus = "none"
  /\ guessDecisions = 0
  /\ questionsOpened = 0
  /\ openQuestions = 0
  /\ lostEdit = FALSE
  /\ askAcceptedBad = FALSE
  /\ autoSettledStale = FALSE
  /\ questionAfterDecline = FALSE

HelperPropose ==
  /\ propBaseRev = -1
  /\ ruleState \in {"none", "confirmed"}
  /\ propBaseRev' = rev
  /\ UNCHANGED <<ruleState, rev, confirmedBy, askState, askBasis, askCitedRev, shownStatus, guessDecisions, questionsOpened, openQuestions, lostEdit, askAcceptedBad, autoSettledStale, questionAfterDecline>>

ConfirmRule(actor) ==
  /\ actor \in {"person", "helper"}
  /\ actor = "person"
  /\ ruleState = "none"
  /\ rev < MaxRev
  /\ ruleState' = "confirmed"
  /\ rev' = rev + 1
  /\ confirmedBy' = actor
  /\ shownStatus' = LiveBasis("confirmed", rev + 1, askState, askBasis, askCitedRev)
  /\ UNCHANGED <<propBaseRev, askState, askBasis, askCitedRev, guessDecisions, questionsOpened, openQuestions, lostEdit, askAcceptedBad, autoSettledStale, questionAfterDecline>>

AcceptProposal(actor) ==
  /\ actor \in {"person", "helper"}
  /\ actor = "person"
  /\ propBaseRev /= -1
  /\ propBaseRev = rev
  /\ ruleState \in {"none", "confirmed"}
  /\ LET nextRev == IF rev < MaxRev THEN rev + 1 ELSE rev IN
     /\ ruleState' = "confirmed"
     /\ rev' = nextRev
     /\ confirmedBy' = actor
     /\ propBaseRev' = -1
     /\ lostEdit' = (lostEdit \/ (propBaseRev /= rev))
     /\ shownStatus' = LiveBasis("confirmed", nextRev, askState, askBasis, askCitedRev)
  /\ UNCHANGED <<askState, askBasis, askCitedRev, guessDecisions, questionsOpened, openQuestions, askAcceptedBad, autoSettledStale, questionAfterDecline>>

RejectProposal ==
  /\ propBaseRev /= -1
  /\ propBaseRev' = -1
  /\ UNCHANGED <<ruleState, rev, confirmedBy, askState, askBasis, askCitedRev, shownStatus, guessDecisions, questionsOpened, openQuestions, lostEdit, askAcceptedBad, autoSettledStale, questionAfterDecline>>

EditRule(baseRev) ==
  /\ baseRev \in 1..MaxRev
  /\ ruleState = "confirmed"
  /\ rev < MaxRev
  /\ baseRev = rev
  /\ rev' = rev + 1
  /\ confirmedBy' = "person"
  /\ lostEdit' = (lostEdit \/ (baseRev /= rev))
  /\ shownStatus' = LiveBasis("confirmed", rev + 1, askState, askBasis, askCitedRev)
  /\ UNCHANGED <<ruleState, propBaseRev, askState, askBasis, askCitedRev, guessDecisions, questionsOpened, openQuestions, askAcceptedBad, autoSettledStale, questionAfterDecline>>

RetireRule ==
  /\ ruleState = "confirmed"
  /\ rev < MaxRev
  /\ ruleState' = "retired"
  /\ rev' = rev + 1
  /\ shownStatus' = LiveBasis("retired", rev + 1, askState, askBasis, askCitedRev)
  /\ UNCHANGED <<confirmedBy, propBaseRev, askState, askBasis, askCitedRev, guessDecisions, questionsOpened, openQuestions, lostEdit, askAcceptedBad, autoSettledStale, questionAfterDecline>>

AskWithGuess ==
  /\ askState = "none"
  /\ askState' = "waiting"
  /\ askBasis' = "guess"
  /\ askCitedRev' = 0
  /\ shownStatus' = "none"
  /\ UNCHANGED <<ruleState, rev, confirmedBy, propBaseRev, guessDecisions, questionsOpened, openQuestions, lostEdit, askAcceptedBad, autoSettledStale, questionAfterDecline>>

AskWithRule(citedRev) ==
  /\ citedRev \in 0..MaxRev
  /\ askState = "none"
  /\ ruleState = "confirmed" /\ citedRev = rev
  /\ askState' = "waiting"
  /\ askBasis' = "rule"
  /\ askCitedRev' = citedRev
  /\ askAcceptedBad' = (askAcceptedBad \/ ~(ruleState = "confirmed" /\ citedRev = rev))
  /\ shownStatus' = LiveBasis(ruleState, rev, "waiting", "rule", citedRev)
  /\ UNCHANGED <<ruleState, rev, confirmedBy, propBaseRev, guessDecisions, questionsOpened, openQuestions, lostEdit, autoSettledStale, questionAfterDecline>>

SettleAsk(actor) ==
  /\ actor \in {"person", "auto"}
  /\ askState = "waiting"
  /\ actor = "auto" => (askBasis /= "rule" \/ (ruleState = "confirmed" /\ rev = askCitedRev))
  /\ askState' = "none"
  /\ askBasis' = "none"
  /\ askCitedRev' = 0
  /\ shownStatus' = "none"
  /\ guessDecisions' = IF askBasis = "guess" /\ guessDecisions < MaxGuesses THEN guessDecisions + 1 ELSE guessDecisions
  /\ autoSettledStale' = (autoSettledStale \/ (actor = "auto" /\ askBasis = "rule" /\ ~(ruleState = "confirmed" /\ rev = askCitedRev)))
  /\ UNCHANGED <<ruleState, rev, confirmedBy, propBaseRev, questionsOpened, openQuestions, lostEdit, askAcceptedBad, questionAfterDecline>>

OpenRuleQuestion ==
  /\ openQuestions = 0
  /\ questionsOpened < guessDecisions
  /\ ruleState /= "declined"
  /\ openQuestions' = openQuestions + 1
  /\ questionsOpened' = questionsOpened + 1
  /\ questionAfterDecline' = (questionAfterDecline \/ (ruleState = "declined"))
  /\ UNCHANGED <<ruleState, rev, confirmedBy, propBaseRev, askState, askBasis, askCitedRev, shownStatus, guessDecisions, lostEdit, askAcceptedBad, autoSettledStale>>

AnswerRuleQuestion(ans) ==
  /\ openQuestions > 0
  /\ ans \in {"confirm", "decline"}
  /\ openQuestions' = openQuestions - 1
  /\ IF ans = "confirm" /\ ruleState /= "confirmed" /\ rev < MaxRev THEN
       /\ ruleState' = "confirmed"
       /\ rev' = rev + 1
       /\ confirmedBy' = "person"
       /\ shownStatus' = LiveBasis("confirmed", rev + 1, askState, askBasis, askCitedRev)
     ELSE IF ans = "decline" THEN
       /\ ruleState' = "declined"
       /\ rev' = rev
       /\ confirmedBy' = confirmedBy
       /\ shownStatus' = LiveBasis("declined", rev, askState, askBasis, askCitedRev)
     ELSE
       /\ UNCHANGED <<ruleState, rev, confirmedBy, shownStatus>>
  /\ UNCHANGED <<propBaseRev, askState, askBasis, askCitedRev, guessDecisions, questionsOpened, lostEdit, askAcceptedBad, autoSettledStale, questionAfterDecline>>

Next ==
  \/ HelperPropose
  \/ \E actor \in {"person", "helper"} : ConfirmRule(actor)
  \/ \E actor \in {"person", "helper"} : AcceptProposal(actor)
  \/ RejectProposal
  \/ \E baseRev \in 1..MaxRev : EditRule(baseRev)
  \/ RetireRule
  \/ AskWithGuess
  \/ \E citedRev \in 0..MaxRev : AskWithRule(citedRev)
  \/ \E actor \in {"person", "auto"} : SettleAsk(actor)
  \/ OpenRuleQuestion
  \/ \E ans \in {"confirm", "decline"} : AnswerRuleQuestion(ans)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ ruleState \in {"none", "confirmed", "retired", "declined"}
  /\ rev \in 0..MaxRev
  /\ confirmedBy \in {"none", "person", "helper"}
  /\ propBaseRev \in (-1)..MaxRev
  /\ askState \in {"none", "waiting"}
  /\ askBasis \in {"none", "guess", "rule"}
  /\ askCitedRev \in 0..MaxRev
  /\ shownStatus \in {"none", "current", "changed", "retired"}
  /\ guessDecisions \in 0..MaxGuesses
  /\ questionsOpened \in 0..MaxGuesses
  /\ openQuestions \in 0..MaxGuesses
  /\ lostEdit \in BOOLEAN
  /\ askAcceptedBad \in BOOLEAN
  /\ autoSettledStale \in BOOLEAN
  /\ questionAfterDecline \in BOOLEAN

ConfirmedOnlyByPerson ==
  confirmedBy \in {"none", "person"}

AcceptedBasisWasCurrent ==
  ~askAcceptedBad

ShownTenetIsCurrent ==
  (askState = "waiting" /\ askBasis = "rule") =>
    (shownStatus = "current" <=> (ruleState = "confirmed" /\ rev = askCitedRev))

OneQuestionAtATime ==
  openQuestions <= 1

QuestionsFollowGuesses ==
  questionsOpened <= guessDecisions

NoLostEdit ==
  ~lostEdit

NoQuestionAfterDecline ==
  ~questionAfterDecline

NoAutoOnChangedTenet ==
  ~autoSettledStale

=============================================================================
