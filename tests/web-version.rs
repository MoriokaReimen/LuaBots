//! Integration tests for `specs/web-version/requirement.md`: AC-1 and AC-10,
//! as checks of the text of `web/index.html` and of the workflow.
//!
//! The ACs marked "browser" (AC-2 to AC-8, AC-13 to AC-17, AC-20) are not run by
//! `cargo test`, which must pass without a WASI SDK and without a browser:
//! `web/test.mjs` checks them on the site that `web/build.sh` wrote. AC-9 is
//! a unit test in `src/main.rs`, AC-18 is unit tests in `src/editor.rs`,
//! AC-11 is the tests of the other features, and AC-12 and AC-19 are manual.

use std::fs;

/// The content of `path`, given relative to the repository root.
fn read(path: &str) -> String {
    let full = format!("{}/{path}", env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(&full).unwrap_or_else(|error| panic!("{full}: {error}"))
}

/// The files that the page `html` refers to: the value after each `src=`,
/// `href=`, `load(`, `fetch(`, `import(` and `url(`, without its quotes.
fn references(html: &str) -> Vec<&str> {
    let is_quote = |c: char| matches!(c, '"' | '\'' | '`');
    ["src=", "href=", "load(", "fetch(", "import(", "url("]
        .iter()
        .flat_map(|marker| html.split(marker).skip(1))
        .filter_map(|rest| {
            rest.trim_start_matches(|c: char| is_quote(c) || c.is_whitespace())
                .split(|c: char| is_quote(c) || c.is_whitespace() || matches!(c, ')' | '>'))
                .next()
        })
        .collect()
}

/// The workflow of FR-11 without its comments.
fn workflow() -> String {
    read(".github/workflows/pages.yml")
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .map(|line| format!("{line}\n"))
        .collect()
}

#[test]
fn ac_1_the_page_has_the_title_luabots() {
    assert!(read("web/index.html").contains("<title>LuaBots</title>"));
}

#[test]
fn ac_1_the_page_refers_to_its_files_with_relative_urls() {
    let html = read("web/index.html");
    let files = references(&html);
    assert!(!files.is_empty(), "the page refers to no file");
    for file in files {
        assert!(!file.starts_with('/') && !file.contains("://"), "{file}");
    }
}

#[test]
fn ac_10_the_workflow_runs_on_a_push_to_master_and_by_hand() {
    let text: String = workflow()
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '"' | '\''))
        .collect();
    assert!(
        text.contains("push:branches:[master]") || text.contains("push:branches:-master"),
        "no push to master: {text}"
    );
    assert!(text.contains("workflow_dispatch"), "not by hand: {text}");
}

#[test]
fn ac_10_the_workflow_builds_then_tests_then_uploads() {
    let text = workflow();
    let at = |part: &str| {
        text.find(part)
            .unwrap_or_else(|| panic!("no {part}:\n{text}"))
    };
    let (build, test) = (at("web/build.sh"), at("web/test.mjs"));
    let upload = at("actions/upload-pages-artifact");
    assert!(build < test && test < upload, "{build} {test} {upload}");
}

#[test]
fn fr_11_the_workflow_never_goes_on_after_a_failed_step() {
    let text = workflow();
    for part in ["continue-on-error", "always()", "failure()", "|| true"] {
        assert!(!text.contains(part), "{part}:\n{text}");
    }
}
