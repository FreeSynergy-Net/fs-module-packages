//! Pattern: Value Object - why a package cannot be installed, as one text object: the sentence in every language the
//! module ships, built from the packed words (`texts/*.mf2`) by the code of a refusal.

use fs_components_mf2::{Mf2Texts, NoDates, PackedBytes};
use fs_components_words::{Args, Locale, TextId, Words as _};
use fs_interfaces::module::Value;
use fs_package::Reason;
use fs_types::{BasicValue as _, Language, Line, Text};

use crate::catalog::FILES;

/// The sentence for a code nobody wrote one for.
const GENERAL: &str = "unresolved";
/// The language of the plain text, for a reader of the old shape.
const PLAIN: &str = "en";

/// The languages there are packed words for.
fn shipped() -> impl Iterator<Item = &'static str> {
    let words = FILES.iter().filter_map(|f| f.name.strip_suffix(".mf2b"));
    words.filter_map(|name| name.split('.').next())
}

/// The sentence of `why` in the language `tag`; `name` is what it is about.
fn said(tag: &str, why: &Reason, name: &str) -> Option<String> {
    let files: Vec<(&str, &[u8])> = FILES.iter().map(|f| (f.name, f.bytes)).collect();
    let locale = Locale::parse(tag).ok()?;
    let texts = Mf2Texts::from_files(&PackedBytes::new(&files), &locale, &NoDates).ok()?;
    let args = Args::new().text("name", name);
    [why.code(), GENERAL].into_iter().find_map(|code| {
        let said = texts.say(&TextId::new(format!("packages.why.{code}")), &args);
        said.is_found().then(|| said.text().to_owned())
    })
}

/// The value `reason` of a page: why `package` cannot be installed.
pub(crate) fn reason(why: &Reason, package: &str) -> Value {
    let name = why.args().first().map_or(package, String::as_str);
    let mut all = Line::default();
    let mut plain = String::new();
    for tag in shipped() {
        let Some(sentence) = said(tag, why, name) else {
            continue;
        };
        if tag == PLAIN {
            plain.clone_from(&sentence);
        }
        if let (Ok(language), Ok(text)) = (Language::parse(tag), Text::parse(&sentence)) {
            all.set(Some(language), text);
        }
    }
    let mut value = Value::new("reason", &plain);
    value.text_map = all;
    value
}
