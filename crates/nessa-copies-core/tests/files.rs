use nessa_copies_core::files::{first_that_fits, parts_of, Room, MOST_FILE_BYTES, PART_BYTES};

fn room(parts: u32, details: usize) -> Room {
    Room { parts, details }
}

#[test]
fn a_file_is_cut_into_parts() {
    assert_eq!(parts_of(0), None);
    assert_eq!(parts_of(1), Some(1));
    assert_eq!(parts_of(PART_BYTES), Some(1));
    assert_eq!(parts_of(PART_BYTES + 1), Some(2));
    assert_eq!(parts_of(MOST_FILE_BYTES), Some(8));
    assert_eq!(parts_of(MOST_FILE_BYTES + 1), None);
}

#[test]
fn only_the_oldest_are_left_out() {
    let files = [room(1, 1), room(3, 1), room(2, 1)];
    assert_eq!(first_that_fits(&files, room(6, 3)), Some(0));
    assert_eq!(first_that_fits(&files, room(5, 3)), Some(1));
    assert_eq!(first_that_fits(&files, room(4, 3)), Some(2));
    assert_eq!(first_that_fits(&files, room(6, 1)), Some(2));
    assert_eq!(first_that_fits(&files, room(1, 3)), None);
    assert_eq!(first_that_fits(&[], room(1, 1)), None);
}
