#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Place {
    pub owner: String,
    pub gateway: String,
    pub artifact: String,
}
