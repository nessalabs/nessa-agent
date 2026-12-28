#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Compared<Device, Key> {
    pub device: Device,
    pub signing: Key,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card<'a, Device, Key> {
    pub device: Device,
    pub signing: Key,
    pub introduced_by: &'a [Key],
}

#[must_use]
pub fn trusted_devices<Device: PartialEq, Key: PartialEq>(
    mine: &Key,
    compared: &[Compared<Device, Key>],
    cards: &[Card<'_, Device, Key>],
) -> Vec<bool> {
    let mut known: Vec<bool> = cards
        .iter()
        .map(|card| {
            compared
                .iter()
                .any(|one| one.device == card.device && one.signing == card.signing)
        })
        .collect();
    let stands_for = |known: &[bool], card: &Card<'_, Device, Key>| {
        cards
            .iter()
            .zip(known)
            .any(|(one, known)| *known && card.introduced_by.contains(&one.signing))
    };
    for _ in 0..cards.len() {
        let next = cards.iter().zip(&known).position(|(card, is_known)| {
            !is_known
                && !compared.iter().any(|one| one.device == card.device)
                && stands_for(&known, card)
        });
        let Some(next) = next else {
            break;
        };
        known[next] = true;
    }
    cards
        .iter()
        .zip(&known)
        .map(|(card, is_known)| {
            *is_known && (card.introduced_by.contains(mine) || stands_for(&known, card))
        })
        .collect()
}
