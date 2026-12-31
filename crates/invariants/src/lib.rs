use std::fmt;

pub trait Ignore: Copy + fmt::Display {}

pub trait Ignoring<Value, Failure>: Into<Result<Value, Failure>> {
    fn ignoring(self, _: impl Ignore) -> Option<Value> {
        self.into().into_iter().next()
    }
}

impl<Value, Failure> Ignoring<Value, Failure> for Result<Value, Failure> {}

#[macro_export]
macro_rules! ignored {
    ($(#[$meta:meta])* $vis:vis enum $name:ident { $($variant:ident => $said:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        $vis enum $name {
            $($variant),+
        }

        impl ::core::fmt::Display for $name {
            fn fmt(&self, formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                match self {
                    $(Self::$variant => formatter.write_str($said)),+
                }
            }
        }

        impl $crate::Ignore for $name {}
    };
}
