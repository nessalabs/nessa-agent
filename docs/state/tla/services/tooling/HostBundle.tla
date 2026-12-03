---------------------------- MODULE HostBundle ----------------------------
EXTENDS Naturals
CONSTANT MaxBuild
VARIABLES archive, described, signed, checked, published, accepted
vars == <<archive, described, signed, checked, published, accepted>>
Builds == 0..MaxBuild
None == [a |-> 0, d |-> 0, s |-> 0]
Init == archive = 0 /\ described = 0 /\ signed = 0 /\ checked = FALSE /\ published = None /\ accepted = FALSE
Pack == archive < MaxBuild /\ archive' = archive + 1 /\ checked' = FALSE /\ UNCHANGED <<described, signed, published, accepted>>
Describe == archive > 0 /\ described' = archive /\ checked' = FALSE /\ UNCHANGED <<archive, signed, published, accepted>>
Sign == described > 0 /\ signed' = described /\ checked' = FALSE /\ UNCHANGED <<archive, described, published, accepted>>
Verify == signed > 0 /\ signed = described /\ described = archive /\ checked' = TRUE /\ UNCHANGED <<archive, described, signed, published, accepted>>
Publish == checked /\ published = None /\ published' = [a |-> archive, d |-> described, s |-> signed] /\ UNCHANGED <<archive, described, signed, checked, accepted>>
ClientAccept == published /= None /\ published.s = published.d /\ published.d = published.a /\ accepted' = TRUE /\ UNCHANGED <<archive, described, signed, checked, published>>
Next == Pack \/ Describe \/ Sign \/ Verify \/ Publish \/ ClientAccept
Spec == Init /\ [][Next]_vars
TypeOK == archive \in Builds /\ described \in Builds /\ signed \in Builds /\ checked \in BOOLEAN /\ published \in [a : Builds, d : Builds, s : Builds] /\ accepted \in BOOLEAN
PublishedDescribesItsBytes == published /= None => (published.a > 0 /\ published.d = published.a /\ published.s = published.d)
AcceptedOnlyWhatWasPublished == accepted => published /= None
=============================================================================
