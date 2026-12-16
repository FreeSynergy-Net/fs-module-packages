//! Pattern: Test double - the entries of the catalog beside the program.

use fs_kernel_catalogs::software::{Compare, PackageName, Release, Requirement};

/// Another entry of the catalog, or of the set.
pub struct Other {
    pub version: &'static str,
    /// What the catalog says it requires: name, and at least this version if one is given.
    pub wants: Vec<Want>,
    /// `fs:kind`.
    pub kind: &'static str,
    /// Offered by another source than the program's.
    pub elsewhere: bool,
    /// The catalog has no file of it.
    pub no_file: bool,
    /// What its file requires and provides.
    pub needs: Vec<&'static str>,
    pub provides: Vec<&'static str>,
}

pub type Want = (&'static str, Option<&'static str>);

impl Other {
    pub fn component(version: &'static str) -> Self {
        Self {
            version,
            wants: Vec::new(),
            kind: "component",
            elsewhere: false,
            no_file: false,
            needs: Vec::new(),
            provides: Vec::new(),
        }
    }

    pub fn wanting(mut self, wants: &[Want]) -> Self {
        self.wants = wants.to_vec();
        self
    }
}

pub fn required((name, least): &Want) -> Requirement {
    let name = PackageName::new(name).unwrap();
    least.map_or_else(
        || Requirement::any(name.clone()),
        |v| Requirement::of(name.clone(), Compare::Ge, Release::new(v).unwrap()),
    )
}
