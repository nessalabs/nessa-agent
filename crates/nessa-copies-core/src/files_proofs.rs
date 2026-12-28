use crate::files::{first_that_fits, parts_of, Room, MOST_FILE_BYTES, PART_BYTES};

fn any_room() -> Room {
    Room {
        parts: kani::any(),
        details: kani::any(),
    }
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_copy_007_what_is_chosen_fits_and_leaves_out_only_the_oldest() {
    let files = [any_room(), any_room(), any_room()];
    let room = any_room();
    let needs = |first: usize| {
        files[first..].iter().fold((0u128, 0u128), |sum, one| {
            (sum.0 + u128::from(one.parts), sum.1 + one.details as u128)
        })
    };
    let fits = |first: usize| {
        let (parts, details) = needs(first);
        parts <= u128::from(room.parts) && details <= room.details as u128
    };
    let chosen = first_that_fits(&files, room);
    kani::cover!(chosen == Some(0));
    kani::cover!(chosen == Some(2));
    kani::cover!(chosen.is_none());
    match chosen {
        Some(first) => assert!(fits(first) && (first == 0 || !fits(first - 1))),
        None => assert!(!fits(2)),
    }
}

#[kani::proof]
fn proof_copy_007_a_file_has_the_parts_its_bytes_need() {
    let bytes: u64 = kani::any();
    let parts = parts_of(bytes);
    kani::cover!(parts == Some(8));
    match parts {
        Some(parts) => {
            assert!((1..=8).contains(&parts));
            assert!(u64::from(parts) * PART_BYTES >= bytes);
            assert!(u64::from(parts - 1) * PART_BYTES < bytes);
        }
        None => assert!(bytes == 0 || bytes > MOST_FILE_BYTES),
    }
}
