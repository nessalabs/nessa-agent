use std::fmt;

macro_rules! text_name {
    ($($name:ident),*) => {$(
        #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Self {
                Self(value.into())
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }
    )*};
}

macro_rules! number_name {
    ($($name:ident: $number:ty),*) => {$(
        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
        pub struct $name($number);

        impl $name {
            pub const fn new(value: $number) -> Self {
                Self(value)
            }

            pub const fn get(self) -> $number {
                self.0
            }
        }
    )*};
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Request {
    pub id: RequestId,
    pub ask: String,
}

text_name!(DocId, PersonId, RequestId, ThreadId);
number_name!(SessionNumber: u64, WriterId: u32);
