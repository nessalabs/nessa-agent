# Sign in to AWS with the browser

## User intent

A person connects their AWS account from Settings without a terminal, the AWS
CLI, or pasted keys. Nessa opens AWS in the browser, the person allows it, and
the account is there to pick. Someone whose company signs in through IAM
Identity Center gives the company's address, then picks an account and a role.

The profile this leaves is an ordinary AWS profile, so the AWS CLI and other
AWS tools on the same computer use it too. What Nessa then does with it is
[A team gateway in the team's own AWS account](aws-team-gateway.md).

## Requirements

- **AWSSIGN-001**: Signing in with the browser leaves an AWS profile that works at once and says its account and who it is. There is one profile for each identity.
  Required scenarios: signing-in-with-the-browser-leaves-a-profile-that-works, a-browser-that-comes-back-to-this-machine-leaves-a-profile, a-signed-in-profile-says-its-account-and-who-it-is
- **AWSSIGN-002**: The gateway on the person's computer holds one sign-in. Only the newest attempt moves, and one that is over stays over. A window that shows a question follows the sign-in while it waits for the answer. A sign-in ends when AWS refuses it, when the person leaves it, when another starts, or ten minutes after it began, unless it is already saving. AWS sends the browser back to `127.0.0.1` on a port opened for that attempt; a tab that belongs to another attempt is told no, and the wait goes on.
  Required scenarios: only-the-newest-attempt-moves-and-one-that-is-over-stays-over, a-sign-in-ends-when-it-is-refused-left-or-replaced, nobody-coming-back-ends-it, a-question-goes-away-when-its-sign-in-ends, an-answer-that-comes-after-the-ten-minutes-saves-nothing, choosing-does-not-start-the-ten-minutes-again, a-stale-tab-is-told-no-and-waited-past, aws-sends-the-browser-back-to-this-machine-by-number
- **AWSSIGN-003**: Writing a profile leaves everything else in the AWS config file as it was: comments, order, other profiles, and fields Nessa does not name. A config file that is a link stays one, and its permissions stay.
  Required scenarios: a-new-profile-goes-to-the-end-and-the-rest-stays-as-it-was, a-profile-that-is-there-changes-only-the-named-fields, a-config-file-that-is-a-link-stays-one-and-keeps-its-permissions
- **AWSSIGN-004**: What a sign-in keeps can be read only by this person, and is kept the way AWS's own tools read it. Keys near their end are renewed without asking. A renewal finishes and is saved even when the call that needed it is given up; one that cannot be saved is held and saved later; one that another AWS tool made first is taken from the file. Each renewal of a console sign-in proves that it holds the key the sign-in was made with.
  Required scenarios: a-renewal-outlives-whoever-asked-for-it, a-renewal-that-could-not-be-saved-is-kept-and-saved-later, a-sign-in-another-tool-renewed-first-is-taken-from-it, only-this-person-can-read-what-a-sign-in-keeps, the-key-is-kept-the-way-aws-tools-read-it, keys-near-their-end-are-renewed-without-asking-the-person, a-proof-is-signed-by-the-key-it-names
- **AWSSIGN-005**: A company sign-in needs only the company's address, however it was pasted. The person then picks an account and, when there is more than one, a role. An address AWS does not know is said to be unknown.
  Required scenarios: a-company-address-reads-however-it-was-pasted, a-company-sign-in-needs-only-its-address-then-an-account-and-a-role, a-company-sign-in-shows-the-accounts-then-the-roles, a-list-of-roles-that-was-cut-says-so, an-address-aws-does-not-know-says-so
- **AWSSIGN-006**: Only an account or role that was shown for the current attempt can be chosen.
  Required scenarios: only-what-was-shown-can-be-chosen
- **AWSSIGN-007**: A sign-in is recorded before anything is saved: who asked, the account with its role or identity (also when there was nothing to choose), and how it ended, with no secret. A save that has started cannot be left, and is recorded when it ends even if another sign-in has begun. When it cannot be recorded, nothing is saved. When only its end cannot be recorded, the sign-in does not count as done: the person is told, and the end is kept and recorded before anything else is. When the profile cannot be written, the person is told and the record says so. The record is `sign-ins.jsonl` beside the setup's own (AWSDEP-017).
  Required scenarios: nothing-is-saved-that-was-not-recorded-first, a-saved-sign-in-that-was-not-recorded-is-said-and-recorded-later, a-file-that-cannot-be-written-is-said-and-recorded, the-record-holds-who-and-what-and-no-secret, the-record-names-the-account-and-role-nobody-had-to-choose, a-save-that-lands-after-another-sign-in-began-is-still-recorded
- **AWSSIGN-008**: Signing in again brings the same profile back. It writes no region the profile did not have. When a person signs in to an AWS account as someone else, that identity gets its own profile, the first one stays as it was, and a setup that belongs to the first one does not go on. A company sign-in is shared by every profile of that company, as the AWS CLI keeps it; signing in again is saved only when it reaches the account and role of the profile it was for, and the profile still names them. A sign-in that ends in the middle of a setup is said to have ended, and the person can sign in again there. A profile that uses access keys has no browser sign-in.
  Required scenarios: signing-in-again-names-no-region-of-its-own, a-company-sign-in-that-cannot-reach-the-profile-saves-nothing, a-profile-that-changed-while-signing-in-again-saves-nothing, a-sign-in-that-ends-in-the-middle-of-a-setup-is-said-to-have-ended, does-not-go-on-with-a-setup-when-someone-else-signed-in, signing-in-again-brings-the-same-profile-back, a-profile-with-keys-has-no-browser-sign-in

## Plan

- [x] `sign-in` The two sign-ins, the profile they leave, and its renewal, in `crates/nessa-aws-setup`.
- [x] `methods` `awsSignIn.*`, offered only by a gateway that serves its own computer.
- [x] `desktop` Settings › Teams, Nessa on AWS: sign in, pick an account, add another.
- [ ] `live-run` A sign-in to a real AWS account, by a root or IAM user and through IAM Identity Center.

## Verification

- AWSSIGN-001 to AWSSIGN-008: `crates/nessa-aws-setup/tests/sign_in.rs` runs each sign-in against a stand-in that checks the key proofs and refuses what AWS documents it refuses. The rules about attempts, choices and files are walked in `src/domain/sign_in.rs`, `src/domain/profile_file.rs` and `src/infrastructure/{aws_files,dpop}.rs` of the same crate.
- The methods: `crates/nessa-gateway-machines/tests/aws_sign_in.rs`, with a real browser return to `127.0.0.1`.
- The window: `src/desktop/devices/ui/aws-setup.test.tsx` and `src/desktop/devices/model/aws-sign-in.test.ts`.
- The whole way, through a running gateway and its window: `verification/eval/enterprise/stories/aws-browser-sign-in.ts`.

## What a run against a real account still has to show

- AWS's console sign-in accepts the app the way it accepts `aws login`. An IAM
  user needs AWS's policy `SignInLocalDevelopmentAccess`.
- The AWS CLI on the same computer uses the profile Nessa left, and renews it.
- What AWS answers when a session has reached its longest life.
