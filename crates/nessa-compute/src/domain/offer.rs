#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Regions {
    NotTold,
    WithRoom(Vec<String>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Offer {
    pub shape: String,
    pub gpu: Option<String>,
    pub gpus: u16,
    pub cents_per_hour: Option<u32>,
    pub regions: Regions,
}
