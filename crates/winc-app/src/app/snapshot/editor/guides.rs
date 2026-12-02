//! 括号对引导线的测试：竖线、横线、激活色、设置组合，以及折叠、换行和多光标。

use winc_config::BracketGuides;

use super::*;

/// 截图：三种括号的引导线，单行圆括号为激活态（深色和浅色各一张）。
#[test]
#[ignore]
fn shoot_three_bracket_kinds() {
    for (dark, theme) in [(false, "light"), (true, "dark")] {
        let dir = sample_folder(&format!("guides-three-kinds-shot-{theme}"));
        let path = dir.join("guides.rs");
        std::fs::write(
            &path,
            "fn main() {\n    let a = foo(1, 2);\n    let b = list[0];\n    let c = point { x: 1 };\n    multi(\n        1,\n    );\n    items[\n        0\n    ];\n    block {\n        x();\n    }\n}\n",
        )
        .unwrap();
        let mut app = app_with(&path, dark);
        app.config.bracket_pair_guides = Some(BracketGuides::All);
        app.config.bracket_pair_guides_horizontal = Some(BracketGuides::All);
        app.editor.active_mut().unwrap().selection = winc_core::Selection::point(30);
        shoot(&mut app, &format!("bracket-guides-three-kinds-{theme}"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
