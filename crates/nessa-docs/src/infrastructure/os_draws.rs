use crate::application::{DocLogError, Draws};

pub struct OsDraws;

impl Draws for OsDraws {
    fn draw(&self) -> Result<u32, DocLogError> {
        getrandom::u32().map_err(|error| DocLogError::Unavailable(error.to_string()))
    }
}
