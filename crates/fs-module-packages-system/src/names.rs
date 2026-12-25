//! The names of this contract.
//!
//! Pattern: Value Object - parsed once at the edge (parse, don't validate), then an object; the spelling is the one of
//! `plain_name`.

use crate::plain_name::plain_name;

plain_name! {
    /// Pattern: Value Object - a package system's name (`rpm`, `deb`, `msi`, `own-files`).
    PackageSystemName
}
