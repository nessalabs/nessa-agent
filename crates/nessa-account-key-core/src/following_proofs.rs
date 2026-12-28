use crate::{follows_from, Following, Known, Step};

#[kani::proof]
#[kani::unwind(5)]
fn proof_acctkey_026_no_step_is_followed_without_the_code_or_a_yes() {
    let version = || u32::from(kani::any::<u8>());
    let known = Known {
        newest: version(),
        approved: version(),
    };
    kani::assume(known.approved >= 1 && known.approved <= known.newest);
    let steps: [Step; 3] = [(); 3].map(|()| Step {
        version: version(),
        follows: kani::any::<bool>().then(version),
        continues: kani::any(),
        approved: kani::any(),
    });
    let count: usize = kani::any();
    kani::assume(count <= steps.len());
    let line = &steps[..count];
    let found = follows_from(known, line);
    kani::cover!(found == Following::ByItself { is_approved: true } && count == 3);
    kani::cover!(found == Following::ByItself { is_approved: false });
    kani::cover!(found == Following::AfterAYes);
    if found == Following::Never {
        return;
    }
    let is_known = |one: &u32| *one == known.newest || *one == known.approved;
    let end = line
        .iter()
        .position(|step| step.follows.as_ref().is_some_and(is_known))
        .unwrap();
    let walked = &line[..=end];
    assert!(walked[0].version > known.newest);
    for (at, step) in walked.iter().enumerate() {
        assert!(step.continues);
        assert!(step.follows.unwrap() < step.version);
        if at > 0 {
            assert_eq!(walked[at - 1].follows, Some(step.version));
        }
    }
    let all_approved = walked.iter().all(|step| step.approved);
    assert_eq!(all_approved, found != Following::AfterAYes);
    if let Following::ByItself { is_approved } = found {
        assert_eq!(is_approved, walked[end].follows == Some(known.approved));
    }
}
