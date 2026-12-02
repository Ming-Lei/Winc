//! 空白符的测试：各个选项在编辑区的绘制结果、设置菜单与切换命令。

use winc_config::RenderWhitespace;

use super::*;

/// 返回两帧中不同的像素数。
pub(in crate::app::snapshot) fn changed(a: &[u32], b: &[u32]) -> usize {
    a.iter().zip(b).filter(|(a, b)| a != b).count()
}

/// 截图：编辑区显示全部空白符和选区内的空白符，深浅两套配色。
#[test]
#[ignore]
fn shoot_render_whitespace() {
    for (dark, theme) in [(false, "light"), (true, "dark")] {
        let dir = search_folder(&format!("whitespace-shot-{theme}"));
        let path = dir.join("spaces.rs");
        let text = "fn main() {\n    let a = 1;  \n\tlet tabbed\t= 2;\n}\n";
        std::fs::write(&path, text).unwrap();
        let mut app = app_with(&path, dark);
        app.config.render_whitespace = Some(RenderWhitespace::All);
        shoot(&mut app, &format!("whitespace-all-{theme}"));
        app.config.render_whitespace = Some(RenderWhitespace::Selection);
        app.run(winc_editor::Command::SelectAll);
        shoot(&mut app, &format!("whitespace-selection-{theme}"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
