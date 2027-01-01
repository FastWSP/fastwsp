//! The crate keeps the shape the design gives it: its files, its strata order, no unsafe code,
//! no dependencies. Checks that span the Rust crate and the Python package live outside both,
//! in the repository's tests/.

use fastwsp::registry::{Stratum, CAPABILITIES};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn names_in(dir: &Path) -> BTreeSet<String> {
    fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| {
            e.expect("a directory entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

/// The `pub mod x;` lines of a file.
fn declared_modules(source: &str) -> BTreeSet<String> {
    source
        .lines()
        .filter_map(|l| l.trim().strip_prefix("pub mod "))
        .filter_map(|l| l.strip_suffix(';'))
        .map(str::to_owned)
        .collect()
}

#[test]
fn unsafe_code_is_forbidden_at_the_root() {
    assert!(read(&root().join("src/lib.rs")).contains("#![forbid(unsafe_code)]"));
}

#[test]
fn the_crate_depends_on_nothing() {
    let manifest = read(&root().join("Cargo.toml"));
    for line in manifest.lines().map(str::trim) {
        assert!(
            !(line.starts_with("[dependencies")
                || line.starts_with("[build-dependencies")
                || line.starts_with("[target.")),
            "the standard library only: {line}"
        );
    }
}

#[test]
fn src_holds_the_root_files_and_one_folder_per_stratum() {
    let mut want: BTreeSet<String> = ["lib.rs", "error.rs", "choice.rs", "registry.rs"]
        .map(String::from)
        .into();
    want.extend(Stratum::ALL.iter().map(|s| s.name().to_owned()));
    assert_eq!(names_in(&root().join("src")), want);

    let mut declared: BTreeSet<String> = ["error", "choice", "registry"].map(String::from).into();
    declared.extend(Stratum::ALL.iter().map(|s| s.name().to_owned()));
    assert_eq!(
        declared_modules(&read(&root().join("src/lib.rs"))),
        declared
    );
}

#[test]
fn each_stratum_folder_holds_exactly_its_modules() {
    for s in Stratum::ALL {
        let dir = root().join("src").join(s.name());
        let modules: BTreeSet<String> = s.modules().iter().map(|m| m.to_string()).collect();
        let mut files: BTreeSet<String> = modules.iter().map(|m| format!("{m}.rs")).collect();
        files.insert("mod.rs".into());
        assert_eq!(names_in(&dir), files, "src/{}", s.name());
        assert_eq!(declared_modules(&read(&dir.join("mod.rs"))), modules);
    }
}

#[test]
fn a_stratum_uses_only_the_strata_before_it() {
    for s in Stratum::ALL {
        for file in names_in(&root().join("src").join(s.name())) {
            let source = read(&root().join("src").join(s.name()).join(&file));
            for (i, _) in source.match_indices("crate::") {
                let used: String = source[i + "crate::".len()..]
                    .chars()
                    .take_while(|c| c.is_ascii_lowercase() || *c == '_')
                    .collect();
                if let Some(other) = Stratum::ALL.iter().find(|o| o.name() == used) {
                    assert!(
                        other.rank() <= s.rank(),
                        "src/{}/{file} uses the later stratum {used}",
                        s.name()
                    );
                }
            }
        }
    }
}

/// The words of a text that can be capability codes: maximal runs of capitals, digits and dashes,
/// so that a code is never found inside a longer one.
fn words(text: &str) -> BTreeSet<&str> {
    text.split(|ch: char| !(ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '-'))
        .map(|w| w.trim_matches('-'))
        .filter(|w| w.contains('-'))
        .collect()
}

#[test]
fn each_module_names_exactly_its_capabilities() {
    for s in Stratum::ALL {
        for m in s.modules() {
            let source = read(&root().join("src").join(s.name()).join(format!("{m}.rs")));
            let named: BTreeSet<&str> = CAPABILITIES
                .iter()
                .filter(|c| words(&source).contains(c.code))
                .map(|c| c.code)
                .collect();
            let own: BTreeSet<&str> = CAPABILITIES
                .iter()
                .filter(|c| c.module() == *m)
                .map(|c| c.code)
                .collect();
            assert_eq!(named, own, "src/{}/{m}.rs", s.name());
        }
    }
}

/// The identifier a text starts with.
fn ident(text: &str) -> String {
    text.chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect()
}

/// The type an `impl` line implements for: `impl<T> Network<T> {` and `impl Display for Rational {`
/// give `Network` and `Rational`.
fn impl_target(line: &str) -> Option<String> {
    let mut rest = line.strip_prefix("impl")?;
    if rest.starts_with('<') {
        let mut depth = 0;
        let end = rest.char_indices().find_map(|(i, c)| {
            depth += match c {
                '<' => 1,
                '>' => -1,
                _ => 0,
            };
            (depth == 0).then_some(i + 1)
        })?;
        rest = &rest[end..];
    }
    let rest = rest.trim_start();
    let named = rest.rsplit_once(" for ").map_or(rest, |(_, t)| t);
    Some(ident(named)).filter(|t| !t.is_empty())
}

/// The public items of a module, as an entry names them: `name` for each `pub` function, type,
/// constant and trait at the top level, `Type::method` for each `pub fn` of an `impl` block of
/// `Type`, and `Enum::Variant` for each variant of a `pub enum`. The file's test module, which
/// comes last, is left out.
fn public_paths(source: &str) -> BTreeSet<String> {
    let body = source.split("#[cfg(test)]").next().unwrap_or(source);
    let mut paths = BTreeSet::new();
    let mut target: Option<String> = None;
    let kinds = [
        "const fn ",
        "fn ",
        "struct ",
        "enum ",
        "const ",
        "type ",
        "trait ",
    ];
    let mut variants: Option<String> = None;
    for line in body.lines() {
        if line.starts_with("impl") {
            target = impl_target(line);
        } else if line.starts_with('}') {
            (target, variants) = (None, None);
        } else if let Some(rest) = line.strip_prefix("pub ") {
            if let Some(name) = kinds.iter().find_map(|k| rest.strip_prefix(k)) {
                paths.insert(ident(name));
            }
            variants = rest.strip_prefix("enum ").map(ident);
        } else if let (Some(e), Some(rest)) = (&variants, line.strip_prefix("    ")) {
            if rest.starts_with(|c: char| c.is_ascii_uppercase()) {
                paths.insert(format!("{e}::{}", ident(rest)));
            }
        } else if let (Some(t), Some(rest)) = (&target, line.strip_prefix("    pub ")) {
            if let Some(name) = ["const fn ", "fn "]
                .iter()
                .find_map(|k| rest.strip_prefix(k))
            {
                paths.insert(format!("{t}::{}", ident(name)));
            }
        }
    }
    paths
}

#[test]
fn every_path_of_an_entry_is_a_public_item_of_its_module() {
    let mut resolved = 0;
    let mut unresolved = Vec::new();
    for c in CAPABILITIES {
        for path in c.entry {
            let (module, item) = path.split_once("::").expect("a path names its module");
            let file = root()
                .join("src")
                .join(c.stratum.name())
                .join(format!("{module}.rs"));
            if public_paths(&read(&file)).contains(item) {
                resolved += 1;
            } else {
                unresolved.push(format!("{}: {path}", c.code));
            }
        }
    }
    assert_eq!(
        unresolved,
        Vec::<String>::new(),
        "not a public item of its module"
    );
    assert!(resolved >= CAPABILITIES.len());
}
