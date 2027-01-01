use super::*;

const LOCKED: Refusal = Refusal::Unavailable(-25308);

struct Keychain {
    build: u8,
    locked: bool,
    held: Option<(u8, Vec<u8>)>,
    writes: u8,
}
impl Keychain {
    fn holding(build: u8, secret: &[u8]) -> Self {
        Self {
            build,
            locked: false,
            held: Some((build, secret.into())),
            writes: 0,
        }
    }
    fn after_an_update(mut self) -> Self {
        self.build += 1;
        self
    }
}
impl Item for Keychain {
    fn read(&mut self) -> Result<Option<Zeroizing<Vec<u8>>>, Refusal> {
        if self.locked {
            return Err(LOCKED);
        }
        match &self.held {
            Some((maker, _)) if *maker != self.build => Err(Refusal::AnotherBuild),
            Some((_, secret)) => Ok(Some(Zeroizing::new(secret.clone()))),
            None => Ok(None),
        }
    }
    fn write(&mut self, secret: &[u8]) -> Result<(), Refusal> {
        let maker = self.held.as_ref().map_or(self.build, |(maker, _)| *maker);
        self.held = Some((maker, secret.into()));
        self.writes += 1;
        Ok(())
    }
    fn delete(&mut self) -> Result<(), Refusal> {
        self.held = None;
        Ok(())
    }
}

fn readable(keychain: &mut Keychain) -> Option<Vec<u8>> {
    keychain.read().unwrap().map(|secret| secret.to_vec())
}

#[test]
fn spec_touchid_002_a_secret_of_another_build_is_replaced_and_then_readable() {
    let mut keychain = Keychain::holding(1, b"old").after_an_update();
    assert_eq!(keychain.read().unwrap_err(), Refusal::AnotherBuild);
    keep_in(&mut keychain, b"new").unwrap();
    assert_eq!(readable(&mut keychain).as_deref(), Some(&b"new"[..]));
}

#[test]
fn spec_touchid_002_a_locked_keychain_keeps_what_it_holds() {
    let mut keychain = Keychain::holding(1, b"old");
    keychain.locked = true;
    assert_eq!(keep_in(&mut keychain, b"new"), Err(LOCKED));
    keychain.locked = false;
    assert_eq!(readable(&mut keychain).as_deref(), Some(&b"old"[..]));
}

#[test]
fn a_secret_of_this_build_is_updated_and_an_equal_one_is_left_alone() {
    let mut keychain = Keychain::holding(1, b"old");
    keep_in(&mut keychain, b"old").unwrap();
    assert_eq!(keychain.writes, 0);
    keep_in(&mut keychain, b"new").unwrap();
    assert_eq!(readable(&mut keychain).as_deref(), Some(&b"new"[..]));
    keychain.held = None;
    keep_in(&mut keychain, b"first").unwrap();
    assert_eq!(readable(&mut keychain).as_deref(), Some(&b"first"[..]));
}
