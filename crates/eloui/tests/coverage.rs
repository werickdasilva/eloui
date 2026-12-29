//! Guards the per-component coverage checklist documented in
//! `CONTRIBUTING.md` and `ROADMAP.md`: accessibility role/state and AccessKit
//! tree assertions, harness interaction tests, runnable examples, README
//! entries and view tests.

use std::{fs, path::Path, path::PathBuf};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .expect("workspace root")
}

fn source_files(relative_dir: &str) -> Vec<PathBuf> {
    fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).expect("read source directory") {
            let path = entry.expect("directory entry").path();
            if path.is_dir() {
                collect(&path, files);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                files.push(path);
            }
        }
    }

    let mut files = Vec::new();
    collect(&workspace_root().join(relative_dir), &mut files);
    files.sort();
    files
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).expect("read source file")
}

/// Widget helper modules that do not define a standalone widget.
const WIDGET_INTERNAL_MODULES: &[&str] = &["mod", "focus_ring", "test_support"];
/// View helper modules that do not define a standalone themed view.
const VIEW_INTERNAL_MODULES: &[&str] = &["mod", "color"];
/// Views demonstrated inside other component examples instead of their own file.
const VIEW_COMPOSED_MODULES: &[&str] = &["icon", "text", "button_group"];
/// `Overlay` is driven through its owning widgets (Dialog, Popover, Toast,
/// Tooltip), whose harness tests exercise pointer and keyboard dismissal.
const DELEGATED_INTERACTION_MODULES: &[&str] = &["overlay"];

#[test]
fn every_widget_exposes_role_state_and_access_node_tests() {
    for path in source_files("crates/eloui_base/src/widgets") {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if WIDGET_INTERNAL_MODULES.contains(&stem) {
            continue;
        }
        let src = read(&path);
        for required in [
            "fn accessibility_role(",
            "fn accessibility(",
            "#[cfg(test)]",
            "access_node(",
        ] {
            assert!(
                src.contains(required),
                "{} must expose accessibility and assert on its AccessKit node (missing {required})",
                path.display()
            );
        }
    }
}

#[test]
fn interactive_widgets_have_harness_interaction_tests() {
    for path in source_files("crates/eloui_base/src/widgets") {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if WIDGET_INTERNAL_MODULES.contains(&stem) {
            continue;
        }
        let src = read(&path);
        if DELEGATED_INTERACTION_MODULES.contains(&stem) {
            continue;
        }
        let interactive = src.contains("fn on_pointer_event(")
            || src.contains("fn on_text_event(")
            || src.contains("fn on_access_event(");
        if !interactive {
            continue;
        }
        assert!(
            src.contains("TestHarness") || src.contains("test_support"),
            "{} must have harness interaction tests",
            path.display()
        );
        assert!(
            [
                "mouse_click_on(",
                "mouse_button_press(",
                "mouse_wheel(",
                "process_text_event(",
                "process_pointer_event(",
                "focus_on(",
            ]
            .iter()
            .any(|call| src.contains(call)),
            "{} must simulate pointer, keyboard or focus interaction in tests",
            path.display()
        );
    }
}

#[test]
fn every_view_module_has_tests() {
    for path in source_files("crates/eloui/src/view") {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if VIEW_INTERNAL_MODULES.contains(&stem) {
            continue;
        }
        assert!(
            read(&path).contains("#[cfg(test)]"),
            "{} must have view tests",
            path.display()
        );
    }
}

#[test]
fn every_public_view_builder_is_documented_in_readme() {
    let exports = read(&workspace_root().join("crates/eloui/src/view/mod.rs"));
    let readme = read(&workspace_root().join("README.md"));
    let mut builders = Vec::new();
    for group in exports.split("pub use ") {
        let Some(group) = group.split_once("::") else {
            continue;
        };
        let (names, _) = group.1.split_once(';').unwrap_or((group.1, ""));
        for item in names.trim_matches(|c| c == '{' || c == '}').split(',') {
            let name = item.trim();
            if name.starts_with(char::is_lowercase) {
                builders.push(name.to_owned());
            }
        }
    }
    assert!(
        builders.len() > 40,
        "expected the public view builders to be parsed"
    );
    for builder in builders {
        assert!(
            readme.contains(&format!("`{builder}`")),
            "README.md must document view builder `{builder}`"
        );
    }
}

#[test]
fn every_primary_view_has_a_runnable_example() {
    let examples_dir = workspace_root().join("crates/eloui/examples");
    for path in source_files("crates/eloui/src/view") {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if VIEW_INTERNAL_MODULES.contains(&stem) || VIEW_COMPOSED_MODULES.contains(&stem) {
            continue;
        }
        assert!(
            examples_dir.join(format!("{stem}.rs")).is_file(),
            "missing runnable example crates/eloui/examples/{stem}.rs"
        );
    }
    let toggle_example = read(&examples_dir.join("toggle_button.rs"));
    assert!(toggle_example.contains("button_group("));
    assert!(toggle_example.contains("toggle_button_group("));
}

#[test]
fn examples_are_wrapped_in_scroll_area() {
    for path in source_files("crates/eloui/examples") {
        assert!(
            read(&path).contains("scroll_area"),
            "{} must wrap its content in scroll_area so nothing is clipped",
            path.display()
        );
    }
}
