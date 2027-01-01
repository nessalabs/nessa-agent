use crate::{Mark, ScreenSpot};

names!(CardBody {
    Drawing = "drawing",
    Trips = "trips",
    Question = "question",
    Click = "click",
});

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenShown {
    pub text: String,
    pub body: Option<CardBody>,
    pub at: Option<ScreenSpot>,
    pub marks: Vec<Mark>,
    pub step: Option<u32>,
    pub guess: Option<u32>,
}
