//! 未打开目录时的侧栏搜索交互和截图。

use super::*;
use crate::keymap::Action;

fn center(rect: Rect) -> (f32, f32) {
    (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0)
}

#[test]
fn search_shortcuts_without_folder_keep_query_and_focus() {
    let dir = sample_folder("search-shortcut-no-folder");
    let mut app = blank_app(false);
    app.open_path(&dir.join("a.txt"));
    app.panels.global.query.set_text("previous query");

    for replace in [false, true] {
        app.set_sidebar(false);
        app.focus = Focus::Editor;
        assert!(app.files_search_seed().is_some());

        app.open_global_search(replace);

        assert!(app.sidebar_open());
        assert_eq!(app.panels.sidebar.view, SidebarView::Search);
        assert_eq!(app.focus, Focus::Editor);
        assert!(app.status.message.is_none());
        assert_eq!(app.panels.global.query.text(), "previous query");
        assert!(!app.panels.global.replace_open);
    }

    app.set_sidebar(false);
    app.run_action(Action::FocusSidebar);
    assert!(app.sidebar_open());
    assert_eq!(app.focus, Focus::Editor);
    app.toggle_sidebar();
    app.toggle_sidebar();
    assert_eq!(app.focus, Focus::Editor);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn search_panel_restores_inputs_on_pick_and_empty_state_on_close() {
    let dir = sample_folder("search-panel-folder-transition");
    let mut app = blank_app(false);
    app.open_global_search(false);
    paint(&mut app);
    assert!(app.hits.search_open_folder.is_some());

    app.on_picked(Pick::FolderOf(dir.clone()), Some(dir.clone()));
    paint(&mut app);
    assert_eq!(app.editor.root(), Some(dir.as_path()));
    assert_eq!(app.panels.sidebar.view, SidebarView::Search);
    assert!(app.hits.search_open_folder.is_none());
    app.focus = Focus::Editor;
    let query = app.panels.global.query.view.area;
    assert!(query.w > 0.0);
    click(&mut app, center(query));
    assert_eq!(app.focus, Focus::GlobalQuery);

    app.close_folder_now();
    app.toggle_sidebar();
    paint(&mut app);
    assert!(app.editor.workspace.is_none());
    assert_eq!(app.panels.sidebar.view, SidebarView::Search);
    assert!(app.hits.search_open_folder.is_some());
    let (x, y) = center(query);
    assert_eq!(app.field_at(x, y), None);
    click(&mut app, (x, y));
    assert_eq!(app.focus, Focus::Editor);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "手动生成截图"]
fn search_sidebar_no_folder_screenshots() {
    let dir = sample_folder("search-sidebar-no-folder-screenshots");
    for (dark, theme) in [(false, "light"), (true, "dark")] {
        let mut app = blank_app(dark);
        app.open_path(&dir.join("a.txt"));
        app.open_global_search(false);
        shoot(&mut app, &format!("search-sidebar-no-folder-{theme}"));
    }
    std::fs::remove_dir_all(dir).unwrap();
}
