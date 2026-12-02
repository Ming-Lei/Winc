//! 编辑区窗格的测试：拆分、点击换前台、拖动分隔线、关掉窗格最后一个标签时合并，以及随现场保存
//! 和恢复。

use super::*;
use crate::app::workspace::panes::TabDrop;
use crate::keymap::Action;
use winc_editor::panes::{Axis, PaneId};

#[test]
fn panes_take_focus_on_click_resize_and_close_with_their_last_tab() {
    let dir = sample_folder("panes-split");
    let mut app = app_with(&dir.join("short.rs"), false);
    paint(&mut app);
    let whole = app.layout.editor;

    app.run_action(Action::SplitRight);
    paint(&mut app);
    let [left, right] = app.panes.rects[..] else {
        panic!("{:?}", app.panes.rects);
    };
    assert_eq!(app.editor.panes.focused, right.id);
    assert_eq!(app.layout.editor, right.editor);
    assert!(left.editor.right() < right.editor.x);
    assert_eq!(app.editor.tab_count(), 1);
    // 两个窗格的标签栏都在顶栏上，各占自己那一列。
    assert_eq!(left.tabs.y, right.tabs.y);
    assert!(left.tabs.right() <= right.tabs.x);

    // 点另一个窗格：它换到前台。
    click(&mut app, (left.editor.x + 120.0, left.editor.y + 60.0));
    assert_eq!(app.editor.panes.focused, left.id);
    assert_eq!(app.layout.editor, left.editor);

    // 拖动分隔线：左边变窄。
    let line = app.panes.dividers[0].line;
    let y = line.y + 80.0;
    app.on_mouse_move(line.x, y);
    app.on_mouse_down(MouseButton::Left);
    app.on_mouse_move(line.x - 120.0, y);
    app.on_mouse_up(MouseButton::Left);
    assert!(app.panes.rects[0].whole.w < whole.w / 2.0 - 100.0);

    // 关掉右边窗格唯一的标签：文件在左边还开着，不询问，右边的窗格合并掉。
    app.focus_pane(right.id);
    app.run_action(Action::CloseTab);
    assert!(!app.editor.panes.is_split());
    assert!(app.panes.rects.is_empty());
    assert_eq!(app.editor.tab_count(), 1);
    assert_eq!(app.layout.editor, whole);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn splits_are_saved_with_the_session_and_restored() {
    let dir = sample_folder("panes-session");
    let mut app = app_with(&dir.join("short.rs"), false);
    app.open_path(&dir.join("src/main.rs"));
    app.run_action(Action::SplitDown);
    app.save_session();
    let root = app.editor.root().unwrap().to_path_buf();
    let session = app.state.session_for(&root).cloned().unwrap();
    let panes = session.panes.clone().unwrap();
    assert_eq!(panes.panes.len(), 2);
    assert_eq!(panes.focused, 1);
    assert_eq!(panes.panes[1].tabs.len(), 1);

    let mut editor = winc_editor::Editor::default();
    editor.open_folder(&root).unwrap();
    crate::app::lifecycle::backup::restore_tabs(&mut editor, Some(&session), None);
    assert!(editor.panes.is_split());
    assert_eq!(editor.panes.focused, PaneId(1));
    assert_eq!(editor.tab_count(), 1);
    assert!(
        editor
            .active()
            .unwrap()
            .path
            .as_ref()
            .unwrap()
            .ends_with("src/main.rs")
    );
    editor.focus_pane(PaneId(0));
    assert_eq!(editor.tab_count(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 按住前台窗格的当前标签，拖到 `to` 松开；`alt` 为真时松开前按着 `⌥`。
fn drag_active_tab(app: &mut App, to: (f32, f32), alt: bool) -> Option<TabDrop> {
    paint(app);
    let index = app.editor.active.unwrap();
    let tab = app.hits.tabs.iter().find(|h| h.index == index).unwrap().tab;
    let (x, y) = (tab.x + tab.w / 2.0, tab.y + tab.h / 2.0);
    app.on_mouse_move(x, y);
    app.on_mouse_down(MouseButton::Left);
    app.on_mouse_move(x, y + 30.0);
    // 拖出了标签栏：标签回到原位，卡片跟着鼠标。
    assert!(app.dragged_tab().is_none());
    assert_eq!(app.tabs_dragged_out().len(), 1);
    if alt {
        app.pointer.modifiers = winit::keyboard::ModifiersState::ALT;
    }
    app.on_mouse_move(to.0, to.1);
    let drop = app.panes.drop.map(|(d, _)| d);
    app.on_mouse_up(MouseButton::Left);
    app.pointer.modifiers = winit::keyboard::ModifiersState::empty();
    drop
}

#[test]
fn dragging_a_tab_to_an_edge_splits_and_onto_another_pane_moves_it() {
    let dir = sample_folder("panes-drag");
    let mut app = app_with(&dir.join("short.rs"), false);
    app.open_path(&dir.join("src/main.rs"));
    let first = app.editor.panes.focused;
    let name = |app: &App| app.editor.active().unwrap().name().into_owned();

    // 拖到编辑区右边：拆出右边的窗格，标签从原窗格移过去。
    let editor = app.layout.editor;
    let to = (editor.right() - 20.0, editor.y + editor.h / 2.0);
    let drop = drag_active_tab(&mut app, to, false);
    let split = TabDrop::Split {
        pane: first,
        axis: Axis::Row,
        before: false,
    };
    assert_eq!(drop, Some(split));
    let right = app.editor.panes.focused;
    assert_ne!(right, first);
    assert_eq!(app.editor.panes.tree.panes(), [first, right]);
    assert_eq!(name(&app), "main.rs");
    assert_eq!(app.editor.tab_count(), 1);
    assert_eq!(app.editor.pane_tabs(first).0.len(), 1);

    // 只有这一个标签的窗格，拖到它自己的边上什么也不变。
    let rects = app.panes.rects[1];
    let to = (rects.editor.x + 10.0, rects.editor.y + rects.editor.h / 2.0);
    assert_eq!(drag_active_tab(&mut app, to, false), None);
    assert_eq!(app.editor.panes.tree.panes(), [first, right]);

    // 按着 ⌥ 拖到左边窗格的下半部：左边上下拆开，右边仍留着这个标签。
    let left = app.panes.rects[0];
    let to = (
        left.editor.x + left.editor.w / 2.0,
        left.editor.bottom() - 10.0,
    );
    let drop = drag_active_tab(&mut app, to, true);
    assert!(matches!(
        drop,
        Some(TabDrop::Split {
            axis: Axis::Column,
            before: false,
            ..
        })
    ));
    let below = app.editor.panes.focused;
    assert_eq!(app.editor.panes.tree.panes(), [first, below, right]);
    assert_eq!(app.editor.pane_tabs(right).0.len(), 1);

    // 拖到右边窗格的标签栏上：放进那个窗格，下面的窗格空了就合并掉。
    let tabs = app.panes.rects.iter().find(|r| r.id == right).unwrap().tabs;
    let drop = drag_active_tab(
        &mut app,
        (tabs.x + tabs.w / 2.0, tabs.y + tabs.h / 2.0),
        false,
    );
    assert!(matches!(drop, Some(TabDrop::Into { pane, at: Some(_) }) if pane == right));
    assert_eq!(app.editor.panes.focused, right);
    assert_eq!(app.editor.panes.tree.panes(), [first, right]);
    assert_eq!(app.editor.tab_count(), 1);
    assert_eq!(name(&app), "main.rs");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn each_pane_keeps_its_own_markdown_preview() {
    use winc_editor::PreviewMode;
    let dir = sample_folder("panes-preview");
    std::fs::write(dir.join("a.md"), "# Alpha\n").unwrap();
    std::fs::write(dir.join("b.md"), "# Beta\n").unwrap();
    let mut app = app_with(&dir.join("a.md"), false);
    app.editor
        .active_mut()
        .unwrap()
        .set_preview_mode(PreviewMode::Preview);
    let a = app.editor.active().unwrap().id;
    app.run_action(Action::SplitRight);
    app.open_path(&dir.join("b.md"));
    app.editor
        .active_mut()
        .unwrap()
        .set_preview_mode(PreviewMode::Preview);
    let b = app.editor.active().unwrap().id;
    let left = app.panes.rects[0].id;
    for _ in 0..2 {
        paint(&mut app);
        app.wait_for_markdown();
        app.with_pane(left, |app| app.wait_for_markdown());
    }
    paint(&mut app);
    // 左边画的是 a.md 的预览，右边（前台）是 b.md 的，各自解析好了。
    let shown = |app: &App| {
        let md = &app.preview.markdown;
        (md.doc, md.parsed.is_some(), md.area.w > 0.0)
    };
    assert_eq!(shown(&app), (Some(b), true, true));
    assert_eq!(app.with_pane(left, |app| shown(app)), (Some(a), true, true));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn closing_a_document_removes_it_from_every_pane() {
    let dir = sample_folder("panes-close");
    let mut app = app_with(&dir.join("short.rs"), false);
    app.open_path(&dir.join("src/main.rs"));
    let main = app.editor.active().unwrap().id;
    // 左边留着 short.rs 和 main.rs，右边只开 short.rs。
    app.editor.active = app.editor.index_of(app.editor.tabs()[0].id);
    app.run_action(Action::SplitRight);
    let right = app.editor.panes.focused;
    // 文件删掉了：只在左边开着的 main.rs 也关掉。
    app.close_documents(&[main]);
    assert!(app.editor.document(main).is_none());
    assert!(app.editor.panes.is_split());
    assert_eq!(app.editor.panes.focused, right);
    // 左边唯一剩下的 short.rs 也关掉：两边都去掉，只剩一个空的窗格。
    let short = app.editor.active().unwrap().id;
    app.close_documents(&[short]);
    assert!(app.editor.documents.is_empty());
    assert!(!app.editor.panes.is_split());
    let _ = std::fs::remove_dir_all(&dir);
}

/// 前台窗格中第 `index` 个标签的中点。
fn tab_point(app: &App, index: usize) -> (f32, f32) {
    let rect = app.hits.tabs.iter().find(|h| h.index == index).unwrap().tab;
    (rect.x + 20.0, rect.y + rect.h / 2.0)
}

#[test]
fn a_stale_selection_stays_within_its_pane() {
    let dir = sample_folder("panes-tab-selection");
    let mut app = app_with(&dir.join("short.rs"), false);
    app.open_path(&dir.join("src/main.rs"));
    let short = app.editor.tabs()[0].id;
    let main = app.editor.tabs()[1].id;
    // 右侧窗格同样打开 short.rs；在左侧窗格选中两个标签后，关闭其中的 short.rs。
    app.activate_tab(0);
    app.run_action(Action::SplitRight);
    paint(&mut app);
    let left = app.panes.rects[0];
    click(&mut app, (left.editor.x + 120.0, left.editor.y + 60.0));
    app.activate_tab(0);
    app.select_tab_range(1);
    app.close_tab(0);
    paint(&mut app);
    assert_eq!(app.tabs.marked, [short, main]);
    assert_eq!(app.tab_selection(), [main]);

    let at = tab_point(&app, 0);
    right_click(&mut app, at);
    assert!(menu_commands(&app).contains(&(MenuCommand::CloseRight, false)));
    app.run_menu_command(MenuCommand::CloseRight);
    assert_eq!(app.editor.tabs()[0].id, main);
    assert!(app.editor.document(short).is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn files_dropped_at_a_pane_edge_open_in_a_new_split() {
    let dir = sample_folder("panes-file-drop");
    let mut app = app_with(&dir.join("short.rs"), false);
    paint(&mut app);
    let first = app.editor.panes.focused;
    let editor = app.layout.editor;
    let at = (editor.x + editor.w / 2.0, editor.bottom() - 20.0);
    // 同一次拖进来两个文件，落在下边：下面拆出一个窗格，两个文件都开在里面。
    app.hover_file();
    app.drop_file_at(&dir.join("a.txt"), at.0, at.1);
    app.drop_file_at(&dir.join("Cargo.toml"), at.0, at.1);
    let below = app.editor.panes.focused;
    assert_eq!(app.editor.panes.tree.panes(), [first, below]);
    let names: Vec<String> = (app.editor.tabs().iter())
        .map(|d| d.name().into_owned())
        .collect();
    assert_eq!(names, ["a.txt", "Cargo.toml"]);
    assert_eq!(app.editor.pane_tabs(first).0.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 手动运行：截一张三个窗格（右边再上下拆）加上拆分过的终端的图。
#[cfg(unix)]
#[test]
#[ignore = "截图，手动运行"]
fn shoot_split_panes() {
    let dir = sample_folder("panes-shot");
    let mut app = app_with(&dir.join("short.rs"), false);
    app.open_path(&dir.join("src/main.rs"));
    app.run_action(Action::SplitRight);
    app.open_path(&dir.join("short.rs"));
    app.run_action(Action::SplitDown);
    let _term = super::super::terminal::show_terminal(&mut app, "$ cargo test\r\nok\r\n");
    let size = app.terminal_size();
    let (mut all, at) = app.terminal.take_group(0);
    all.push(crate::app::terminal::TermTab::new(99, size));
    app.terminal.put_group(0, all, at);
    app.focus = Focus::Editor;
    app.relayout();
    shoot(&mut app, "split-panes");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 回归：编辑区卡片的圆角按整张卡片修整。此前按前台窗格的编辑区计算，上下拆分、前台在上时
/// 圆角修在了两个窗格之间，卡片底部反而是直角；三栏合并时同样修在了操作栏上沿。
#[test]
fn the_editor_card_keeps_its_corners_when_split() {
    let dir = sample_folder("panes-corners");
    let mut app = app_with(&dir.join("short.rs"), false);
    app.panels.sidebar.visible = true;
    app.relayout();
    paint(&mut app);
    let card = app.editor_card();
    let bar = app.layout.top_bar;
    assert_eq!((card.x, card.right(), card.y), (bar.x, bar.right(), bar.y));

    app.run_action(Action::SplitDown);
    paint(&mut app);
    let top = app.panes.rects[0];
    app.focus_pane(top.id);
    paint(&mut app);
    assert_eq!(app.editor.panes.focused, top.id);
    let card = app.editor_card();
    let frame = app.palette.frame_bg;
    // 卡片底部的两个角在圆弧外侧露出窗口底色；上面窗格的底边在卡片中间，不修圆角。
    assert!(near(
        pixel(&app, (card.x + 0.5, card.bottom() - 0.5)),
        frame
    ));
    assert!(near(
        pixel(&app, (card.right() - 0.5, card.bottom() - 0.5)),
        frame
    ));
    let inner = top.editor;
    assert!(!near(
        pixel(&app, (inner.x + 0.5, inner.bottom() - 0.5)),
        frame
    ));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 贴近窗口圆角的卡片角与窗口圆角同心，不小于窗口圆角的一半；其余的角，以及窗口没有圆角时，
/// 半径为 `RADIUS_ISLAND`。
#[test]
fn island_corners_adapt_to_outer_window_corners() {
    let dir = sample_folder("island-adaptive-corners");
    let mut app = app_with(&dir.join("short.rs"), false);
    app.panels.sidebar.visible = true;
    app.config.status_bar = Some(true);
    app.relayout();
    paint(&mut app);

    let r = crate::theme::RADIUS_ISLAND;
    let frame = app.palette.frame_bg;

    // 窗口圆角为 20：只有贴近窗口顶角的侧栏左上角、编辑区右上角改为 20 - 6 = 14。
    app.window.corner_radii = [20.0; 4];
    assert_eq!(
        app.island_corners(app.layout.sidebar),
        [14.0, r, r, r],
        "状态栏打开时侧栏底部不贴窗底"
    );
    assert_eq!(
        app.island_corners(app.editor_card()),
        [r, 14.0, r, r],
        "侧栏打开时编辑区左上不贴窗左"
    );
    paint(&mut app);
    let sidebar = app.layout.sidebar;
    let card = app.editor_card();
    // 距角 (3, 3) 处：半径 14 的角露出窗口底色，半径 10 的角仍是卡片。
    assert!(near(pixel(&app, (sidebar.x + 3.0, sidebar.y + 3.0)), frame));
    assert!(!near(
        pixel(&app, (sidebar.right() - 3.0, sidebar.y + 3.0)),
        frame
    ));
    assert!(!near(pixel(&app, (card.x + 3.0, card.y + 3.0)), frame));
    assert!(near(pixel(&app, (card.right() - 3.0, card.y + 3.0)), frame));
    assert!(!near(
        pixel(&app, (sidebar.x + 3.0, sidebar.bottom() - 3.0)),
        frame
    ));

    // 隐藏状态栏后，侧栏左下角与编辑区右下角也贴近窗口的底角。
    app.config.status_bar = Some(false);
    app.relayout();
    assert_eq!(app.island_corners(app.layout.sidebar), [14.0, r, r, 14.0]);
    assert_eq!(app.island_corners(app.editor_card()), [r, 14.0, 14.0, r]);
    paint(&mut app);
    let sidebar = app.layout.sidebar;
    let card = app.editor_card();
    assert!(near(
        pixel(&app, (sidebar.x + 3.0, sidebar.bottom() - 3.0)),
        frame
    ));
    assert!(near(
        pixel(&app, (card.right() - 3.0, card.bottom() - 3.0)),
        frame
    ));

    // 收起侧栏后，编辑区的左上角贴近窗口的左上角。
    app.panels.sidebar.visible = false;
    app.relayout();
    assert_eq!(
        app.island_corners(app.editor_card()),
        [14.0, 14.0, 14.0, 14.0]
    );

    // 四角的半径各自生效：只有左上角为圆角时，只修整卡片的左上角。
    app.window.corner_radii = [20.0, 0.0, 0.0, 0.0];
    assert_eq!(app.island_corners(app.editor_card()), [14.0, r, r, r]);

    // 窗口圆角为 8（Windows 11）：同心半径 8 - 6 = 2 小于一半，取 4。
    app.window.corner_radii = [8.0; 4];
    assert_eq!(app.island_corners(app.editor_card()), [4.0; 4]);

    // 窗口圆角为 10：同心半径 10 - 6 = 4 小于一半，取 5。
    app.window.corner_radii = [10.0; 4];
    assert_eq!(app.island_corners(app.editor_card()), [5.0; 4]);

    // 界面缩放为 125% 时，窗口圆角先换算为界面的逻辑像素：20 / 1.25 - 6 = 10。
    app.window.corner_radii = [20.0; 4];
    app.config.ui_zoom = Some(125);
    assert_eq!(app.island_corners(app.editor_card()), [10.0; 4]);

    // 窗口没有圆角（最大化、全屏）。
    app.window.corner_radii = [0.0; 4];
    app.config.ui_zoom = None;
    assert_eq!(app.island_corners(app.editor_card()), [r; 4]);

    let _ = std::fs::remove_dir_all(&dir);
}
