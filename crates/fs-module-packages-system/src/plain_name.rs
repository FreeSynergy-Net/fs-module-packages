//! The one spelling check of the names of this contract.
//!
//! Pattern: Value Object (Layer Supertype helper) - a family, a package system and a distro are named alike: 1 to 64 of
//! `a-z 0-9 -`, the first a letter or digit. Written once, so the three names cannot drift apart.

use fs_kernel_types::TypeProblem;

/// The longest name of this contract, in bytes.
pub const NAME_MAX: usize = 64;

/// Checks `text`: 1 to [`NAME_MAX`] of `a-z 0-9 -`, not starting with `-`.
///
/// # Errors
/// `Empty`, `TooLong`, `Character`.
pub(crate) fn check(text: &str) -> Result<(), TypeProblem> {
    if text.is_empty() {
        return Err(TypeProblem::Empty);
    }
    if text.len() > NAME_MAX {
        return Err(TypeProblem::TooLong);
    }
    let inside = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    if text.starts_with('-') || !text.bytes().all(inside) {
        return Err(TypeProblem::Character);
    }
    Ok(())
}

/// Defines a name type of this contract: a `CheckedName` over [`check`].
macro_rules! plain_name {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(String);

        impl ::fs_kernel_types::contract_name::CheckedName for $name {
            fn parse(text: &str) -> Result<Self, ::fs_kernel_types::TypeProblem> {
                $crate::plain_name::check(text)?;
                Ok(Self(text.to_owned()))
            }

            fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}
pub(crate) use plain_name;
