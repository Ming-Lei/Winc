//! 分栏时表格与左侧文字的联动：同步滚动、光标与选中的单元格互相跟随、键盘在两侧之间交接。

use winc_editor::PreviewMode;

use super::*;

/// 打开分栏的 csv：表头之后每行一条记录，第 3 条的备注跨三行（引号内换行）。
fn split_csv(name: &str) -> (App, PathBuf) {
    let dir = search_folder(name);
    let path = dir.join("data.csv");
    let mut text = String::from("id,name,note\n");
    for i in 0..200 {
        let note = if i == 2 {
            "\"one\ntwo\nthree\"".to_owned()
        } else {
            format!("n{i}")
        };
        text.push_str(&format!("{i},name{i},{note}\n"));
    }
    std::fs::write(&path, text).unwrap();
    let mut app = app_with(&path, false);
    app.set_preview_mode(PreviewMode::Split);
    app.wait_for_tables();
    frame(&mut app);
    frame(&mut app);
    (app, dir)
}

/// 按窗口的一帧推进并绘制：先做每帧绘制前的准备（其中包括与左侧同步），再绘制。
fn frame(app: &mut App) {
    app.prepare_frame();
    paint(app);
}

/// 截图：分栏时左侧光标在第 4 行的备注上，表格选中对应的格；随后点击表格中的一格。
#[test]
#[ignore = "截图，手动运行"]
fn shoot_split_table_follows_the_caret() {
    let (mut app, dir) = split_csv("table-split-shot");
    let at = app.editor.active().unwrap().text().line_col_to_pos(4, 1);
    app.select(at, at);
    frame(&mut app);
    shoot(&mut app, "table-split-caret");
    let at = cell_center(&app, 6, 1);
    click(&mut app, at);
    frame(&mut app);
    shoot(&mut app, "table-split-picked");
    std::fs::remove_dir_all(&dir).unwrap();
}
