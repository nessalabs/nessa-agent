pub fn landing(from: usize, length: usize, to: usize) -> Option<usize> {
    let end = from.checked_add(length)?;
    if to <= from {
        Some(to)
    } else if to >= end {
        Some(to - length)
    } else {
        None
    }
}

pub fn deep_enough(above: usize, tall: usize, most: usize) -> bool {
    above.checked_add(tall).is_some_and(|depth| depth <= most)
}
