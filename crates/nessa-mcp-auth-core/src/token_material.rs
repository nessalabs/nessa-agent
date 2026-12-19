/// The private token. `Debug` does not print it.
#[derive(Clone, PartialEq, Eq)]
pub struct TokenMaterialCore<Text = String> {
    pub access_token: Text,
    pub refresh_token: Option<Text>,
    pub generation: u64,
}

pub type TokenMaterial = TokenMaterialCore<String>;

impl<Text> std::fmt::Debug for TokenMaterialCore<Text> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TokenMaterial")
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}
