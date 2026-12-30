#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Appearance {
    Light,
    Dark,
}

impl Appearance {
    pub fn parse(told: &str) -> Option<Self> {
        [Self::Light, Self::Dark]
            .into_iter()
            .find(|each| each.as_str() == told)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

const TEXT_SIZES: [&str; 12] = [
    "extra-small",
    "small",
    "medium",
    "large",
    "extra-large",
    "extra-extra-large",
    "extra-extra-extra-large",
    "accessibility-medium",
    "accessibility-large",
    "accessibility-extra-large",
    "accessibility-extra-extra-large",
    "accessibility-extra-extra-extra-large",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TextSize(&'static str);

impl TextSize {
    pub fn all() -> impl Iterator<Item = Self> {
        TEXT_SIZES.into_iter().map(Self)
    }

    pub fn parse(told: &str) -> Option<Self> {
        Self::all().find(|each| each.0 == told)
    }

    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Look {
    pub appearance: Option<Appearance>,
    pub text_size: Option<TextSize>,
}

impl Look {
    pub const fn is_empty(&self) -> bool {
        self.appearance.is_none() && self.text_size.is_none()
    }
}
