//! 滚动条自动隐藏的测试：滚动与悬停时显示、切换文档后隐藏，以及 `Shift` 只影响滚轮的水平滚动。

use super::*;

/// 回归：自动换行时长行的每个显示行都绘制，后面不留空白。
#[test]
fn pressing_the_minimap_puts_the_slider_under_the_pointer_once() {
    let dir = sample_folder("minimap-press");
    let row = crate::theme::MINIMAP_ROW;
    let scroll = |app: &App| app.editor.active().unwrap().scroll_line;
    let center = |app: &App| {
        let (_, slider, _) = app.minimap_view();
        slider.y + slider.h / 2.0
    };
    // 远长于缩略图和短于缩略图的文档：滑块都位于指针下方。
    for (name, lines) in [("long.rs", 20_000), ("short.rs", 150)] {
        let text: String = (0..lines)
            .map(|i| format!("let row_{i} = {i};\n"))
            .collect();
        let file = dir.join(name);
        std::fs::write(&file, text).unwrap();
        let mut app = app_with(&file, true);
        app.settings_toggle(Setting::Minimap);
        paint(&mut app);
        let map = app.layout.minimap;
        let x = map.x + 8.0;

        let (_, slider, _) = app.minimap_view();
        let y = (slider.bottom() + 120.0)
            .min(map.y + map.h * 0.75)
            .max(slider.bottom() + 1.0);
        app.on_mouse_move(x, y);
        app.on_mouse_down(MouseButton::Left);
        let pressed = scroll(&app);
        assert!(pressed > 0.0, "{name}");
        assert!(
            (center(&app) - y).abs() <= row,
            "{name}: {} {y}",
            center(&app)
        );

        // 指针不动：继续移动事件和松开都不改变位置。
        app.on_mouse_move(x, y);
        assert_eq!(scroll(&app), pressed, "{name}");
        app.on_mouse_up(MouseButton::Left);
        assert_eq!(scroll(&app), pressed, "{name}");
        paint(&mut app);
        assert_eq!(scroll(&app), pressed, "{name}");
    }
}

#[test]
#[ignore = "截图，手动运行"]
fn shoot_minimap() {
    let mut app = app_with(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src/app.rs")
            .as_path(),
        false,
    );
    app.settings_toggle(Setting::Minimap);
    app.editor.active_mut().unwrap().scroll_line = 300.0;
    shoot(&mut app, "minimap");
    app.set_theme_choice(ThemeChoice::Dark);
    shoot(&mut app, "minimap-dark");
}

/// 测量跳转后第一帧的耗时，手动运行：
/// `cargo test --release -p winc-app measure_minimap_jump -- --ignored --nocapture`。
#[test]
#[ignore = "测量，手动运行"]
fn measure_minimap_jump() {
    let dir = sample_folder("minimap-jump");
    let line = |i: usize| {
        format!("    fn value_{i}(x: u32) -> String {{ format!(\"{{x}} and {i}\") }} // note\n")
    };
    for (name, count) in [("rope.rs", 200_000), ("large.rs", 1_000_000)] {
        let path = dir.join(name);
        std::fs::write(&path, (0..count).map(line).collect::<String>()).unwrap();
        for (on, sticky) in [(false, true), (true, true), (false, false)] {
            let mut app = app_with(&path, false);
            app.config.sticky_scroll = Some(sticky);
            if on {
                app.settings_toggle(Setting::Minimap);
            }
            paint(&mut app);
            for target in [0.9, 0.2, 0.6] {
                app.editor.active_mut().unwrap().scroll_line = app.max_scroll_line() * target;
                let mut frames = Vec::new();
                for _ in 0..12 {
                    let started = std::time::Instant::now();
                    paint(&mut app);
                    frames.push(started.elapsed().as_millis());
                }
                println!("{name} 缩略图{on} 粘滞{sticky} 跳到 {target}：{frames:?} ms");
            }
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// 测量缩略图的绘制耗时，手动运行：
/// `cargo test --release -p winc-app measure_minimap -- --ignored --nocapture`。
#[test]
#[ignore = "测量，手动运行"]
fn measure_minimap() {
    let dir = sample_folder("minimap-measure");
    let long: String = (0..100_000)
        .map(|i| {
            format!("    fn value_{i}(x: u32) -> String {{ format!(\"{{x}} and {i}\") }} // note\n")
        })
        .collect();
    let path = dir.join("long.rs");
    std::fs::write(&path, long).unwrap();
    let mut app = app_with(&path, false);
    let frames = 60;
    let run = |app: &mut App| {
        let started = std::time::Instant::now();
        for i in 0..frames {
            app.editor.active_mut().unwrap().scroll_line = (i * 500) as f64;
            paint(app);
        }
        started.elapsed() / frames
    };
    let off = run(&mut app);
    app.settings_toggle(Setting::Minimap);
    let on = run(&mut app);
    println!("每帧绘制：关闭 {off:?}，打开 {on:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn shift_turns_only_mouse_wheel_scrolling_sideways() {
    let dir = sample_folder("scrollbar-shift");
    // 每行宽 300 列，远超编辑区宽度，横向滚动有可滚动的范围。
    let long: String = (0..400)
        .map(|i| format!("    line {i} {}\n", "x".repeat(300)))
        .collect();
    let path = dir.join("long.txt");
    std::fs::write(&path, long).unwrap();

    let mut app = app_with(&path, false);
    let editor = app.layout.editor;
    app.on_mouse_move(editor.x + editor.w / 2.0, editor.y + editor.h / 2.0);
    app.pointer.modifiers = winit::keyboard::ModifiersState::SHIFT;

    // 触控板（含手指离开后的惯性滚动）：按住 `Shift` 仍然竖直滚动，不会横向移动。
    app.on_wheel(MouseScrollDelta::PixelDelta(PhysicalPosition::new(
        0.0, -200.0,
    )));
    let doc = app.editor.active().unwrap();
    assert!(doc.scroll_line > 0.0);
    assert_eq!(doc.scroll_x, 0.0);

    // 鼠标滚轮：按住 `Shift` 时横向滚动。
    app.on_wheel(MouseScrollDelta::LineDelta(0.0, -1.0));
    assert!(app.editor.active().unwrap().scroll_x > 0.0);

    std::fs::remove_dir_all(&dir).unwrap();
}
