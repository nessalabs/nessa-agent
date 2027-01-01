#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::{forget, keep, read, with_dialogs};

use zeroize::Zeroizing;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    AnotherBuild,
    Unavailable(i32),
}

trait Item {
    fn read(&mut self) -> Result<Option<Zeroizing<Vec<u8>>>, Refusal>;
    fn write(&mut self, secret: &[u8]) -> Result<(), Refusal>;
    fn delete(&mut self) -> Result<(), Refusal>;
}

fn keep_in(item: &mut impl Item, secret: &[u8]) -> Result<(), Refusal> {
    match item.read() {
        Ok(Some(held)) if held.as_slice() == secret => return Ok(()),
        Ok(_) => {}
        Err(Refusal::AnotherBuild) => item.delete()?,
        Err(unavailable) => return Err(unavailable),
    }
    item.write(secret)
}

#[cfg(test)]
#[path = "../../tests/unit/quiet.rs"]
mod tests;
