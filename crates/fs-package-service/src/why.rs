//! Pattern: Value Object - why a package cannot be installed, as one text object: the sentence in every language the
//! module ships, built from the packed words (`texts/*.mf2`) by the code of a refusal.

use fs_components_mf2::{Mf2Texts, NoDates, PackedBytes};
use fs_components_words::{Args, Locale, TextId, Words as _};
use fs_kernel_interfaces::module::Value;
use fs_kernel_types::{BasicValue as _, Language, Line, Text};
use fs_package::Reason;

use crate::catalog::FILES;
use crate::jobs::Progress;

/// The sentence for a code nobody wrote one for.
const GENERAL: &str = "unresolved";
/// The language of the plain text, for a reader of the old shape.
const PLAIN: &str = "en";

/// The languages there are packed words for.
fn shipped() -> impl Iterator<Item = &'static str> {
    let words = FILES.iter().filter_map(|f| f.name.strip_suffix(".mf2b"));
    words.filter_map(|name| name.split('.').next())
}

/// What the program `pkexec` answers with when no password was given (pkexec(1), a fact of the standard): the question was
/// closed, or the person is not allowed. Matched on the start of the detail the package system gives (`dnf 126: ...`).
const AUTHORISATION: [(&str, &str); 2] = [
    ("dnf 126", "authorisation-dismissed"),
    ("dnf 127", "authorisation-denied"),
];

/// The codes whose sentence is to be tried, the most special first: the code of the gate inside `refused <gate> <code>`,
/// the answer of the password question inside `system <kind> <detail>`, then the code itself, then the general one.
fn codes<'a>(code: &'a str, args: &'a [String]) -> Vec<&'a str> {
    let mut all = Vec::new();
    match (code, args) {
        ("refused", [_, inner, ..]) => all.push(inner.as_str()),
        // The job line has the detail cut at its spaces: it starts after the kind.
        ("system", [_, detail @ ..]) => {
            let detail = detail.join(" ");
            all.extend(
                AUTHORISATION
                    .iter()
                    .filter(|(start, _)| detail.starts_with(start))
                    .map(|(_, word)| *word),
            );
        }
        _ => {}
    }
    all.extend([code, GENERAL]);
    all
}

/// The values of the code itself: a refusal of a gate carries the gate and its code first.
fn values<'a>(code: &str, args: &'a [String]) -> &'a [String] {
    match (code, args) {
        ("refused", [_, _, rest @ ..]) => rest,
        ("refused", _) => &[],
        _ => args,
    }
}

/// The sentence for `code` and `args` in the language `tag`; `name` is what it is about.
fn said(tag: &str, code: &str, args: &[String], name: &str) -> Option<String> {
    let files: Vec<(&str, &[u8])> = FILES.iter().map(|f| (f.name, f.bytes)).collect();
    let locale = Locale::parse(tag).ok()?;
    let texts = Mf2Texts::from_files(&PackedBytes::new(&files), &locale, &NoDates).ok()?;
    // `value` is the first value of the code (a version, a kind); texts that need none do not name it.
    let value = values(code, args).first().map_or("", String::as_str);
    let said_args = Args::new().text("name", name).text("value", value);
    codes(code, args).into_iter().find_map(|word| {
        let said = texts.say(&TextId::new(format!("packages.why.{word}")), &said_args);
        said.is_found().then(|| said.text().to_owned())
    })
}

/// The value `reason` for a code and its values: the sentence in every language there is, the plain one in English.
fn value_of(code: &str, args: &[String], package: &str) -> Value {
    let name = values(code, args).first().map_or(package, String::as_str);
    let mut all = Line::default();
    let mut plain = String::new();
    for tag in shipped() {
        let Some(sentence) = said(tag, code, args, name) else {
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

/// The value `reason` of a page: why `package` cannot be installed.
pub(crate) fn reason(why: &Reason, package: &str) -> Value {
    value_of(why.code(), why.args(), package)
}

/// The value `note` of a row: a sentence beside the commands it offers (what the person says yes to), in every language.
pub(crate) fn note(what: &Reason, package: &str) -> Value {
    let mut value = value_of(what.code(), what.args(), package);
    "note".clone_into(&mut value.path);
    value
}

/// The value `why` of a job (beside its `reason`, the code a program can act on): the sentence of its failure or its
/// cancel; empty while it runs or when it is done.
pub(crate) fn of_job(progress: &Progress, package: &str) -> Value {
    let mut value = match progress {
        Progress::Failed(line) => {
            let mut words = line.split_whitespace();
            let code = words.next().unwrap_or(GENERAL);
            let args: Vec<String> = words.map(str::to_owned).collect();
            value_of(code, &args, package)
        }
        Progress::Cancelled => value_of("cancelled", &[], package),
        Progress::Running | Progress::Done => Value::new("why", ""),
    };
    "why".clone_into(&mut value.path);
    value
}

#[cfg(test)]
#[path = "why_tests.rs"]
mod why_tests;
