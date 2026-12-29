//! Guards the crate boundaries documented in `CONTRIBUTING.md`:
//! widgets live in `eloui_base`, shared theme tokens in `eloui_theme`, and
//! themed views plus theme-to-widget integration in `eloui`.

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

fn lines(path: &Path) -> Vec<String> {
    read(path)
        .lines()
        .map(str::trim)
        .map(str::to_owned)
        .collect()
}

fn is_widget_impl(line: &str) -> bool {
    line.starts_with("impl") && line.contains("Widget for")
}

fn dependency_lines(manifest: &Path) -> Vec<String> {
    let mut in_dependencies = false;
    let mut result = Vec::new();
    for line in lines(manifest) {
        if line.starts_with('[') {
            in_dependencies = line == "[dependencies]";
            continue;
        }
        if in_dependencies && line.contains('=') {
            result.push(line);
        }
    }
    result
}

#[test]
fn eloui_base_has_no_view_or_theme_dependencies() {
    let manifest = workspace_root().join("crates/eloui_base/Cargo.toml");
    let deps = dependency_lines(&manifest);
    for forbidden in ["eloui_theme", "xilem", "eloui_icon", "eloui_icons"] {
        assert!(
            !deps.iter().any(|line| line.starts_with(forbidden)),
            "eloui_base must not depend on {forbidden}: {deps:?}"
        );
    }
}

#[test]
fn eloui_base_sources_do_not_import_theme_or_xilem() {
    for path in source_files("crates/eloui_base/src") {
        for line in lines(&path) {
            if line.starts_with("use ") {
                assert!(
                    !line.contains("eloui_theme") && !line.contains("xilem"),
                    "{} must stay independent of eloui_theme and xilem: {line}",
                    path.display()
                );
            }
        }
    }
}

#[test]
fn eloui_theme_contains_no_widgets_or_views() {
    for path in source_files("crates/eloui_theme/src") {
        for line in lines(&path) {
            assert!(
                !is_widget_impl(&line)
                    && !line.contains("fn on_pointer_event(")
                    && !line.contains("fn on_text_event(")
                    && !line.contains("fn accessibility_role(")
                    && !line.contains("fn pre_paint("),
                "{} must contain theme tokens only: {line}",
                path.display()
            );
        }
    }
}

#[test]
fn eloui_views_contain_no_widget_implementations() {
    for path in source_files("crates/eloui/src/view") {
        for line in lines(&path) {
            assert!(
                !is_widget_impl(&line)
                    && !line.contains("fn on_pointer_event(")
                    && !line.contains("fn on_text_event(")
                    && !line.contains("fn accessibility_role(")
                    && !line.contains("fn pre_paint(")
                    && !line.contains("fn layout(&mut self, ctx: &mut LayoutCtx"),
                "{} must be a view, not a widget: {line}",
                path.display()
            );
        }
    }
}

#[test]
fn eloui_views_using_base_widgets_resolve_themes() {
    for path in source_files("crates/eloui/src/view") {
        let src = read(&path);
        if src.contains("eloui_base::widgets") {
            assert!(
                src.contains("eloui_theme"),
                "{} must resolve its theme through eloui_theme",
                path.display()
            );
        }
    }
}

#[test]
fn eloui_reexports_base_widgets_and_theme() {
    let lib = read(&workspace_root().join("crates/eloui/src/lib.rs"));
    assert!(lib.contains("pub use eloui_base::widgets;"));
    assert!(lib.contains("pub use eloui_theme as theme;"));
}
