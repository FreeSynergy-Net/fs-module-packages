//! Rows of the package name (card K8 of Advisor3, decision of C6): a text that `dnf` or `apt` would read as a LOCAL FILE is no name.

use fs_module_packages_system::{PackageName, PackageNameRefusal};

#[test]
fn a_plain_name_passes() {
    for name in ["fs-demo", "libfoo2.1", "python3_pip", "a"] {
        assert!(PackageName::parse(name).is_ok(), "{name}");
    }
}

#[test]
fn a_name_that_ends_like_a_package_file_is_refused() {
    for name in [
        "x.rpm",
        "x.deb",
        "x.tar.gz",
        "x.tgz",
        "x.tar.zst",
        "X.RPM",
        "pkg-1.0.DEB",
    ] {
        assert_eq!(
            PackageName::parse(name),
            Err(PackageNameRefusal::LooksLikeAFile),
            "{name}"
        );
    }
}

#[test]
fn a_path_or_an_option_or_a_hidden_name_is_refused() {
    assert_eq!(
        PackageName::parse("../x"),
        Err(PackageNameRefusal::NotPlain)
    );
    assert_eq!(
        PackageName::parse("/tmp/x.rpm"),
        Err(PackageNameRefusal::NotPlain)
    );
    assert_eq!(
        PackageName::parse("dir/x"),
        Err(PackageNameRefusal::NotPlain)
    );
    assert_eq!(
        PackageName::parse("-y"),
        Err(PackageNameRefusal::LeadingDashOrDot)
    );
    assert_eq!(
        PackageName::parse("--root=x"),
        Err(PackageNameRefusal::NotPlain)
    );
    assert_eq!(
        PackageName::parse(".hidden"),
        Err(PackageNameRefusal::LeadingDashOrDot)
    );
    assert_eq!(PackageName::parse(""), Err(PackageNameRefusal::NotPlain));
    assert!(
        PackageName::new("x.rpm").is_none(),
        "`new` keeps its Option shape"
    );
}
