//! 编辑区滚动与焦点的测试：跳转时的平滑滚动、查找把远处的匹配滚到正中、拖选停在编辑区外时的
//! 持续滚动，以及有无焦点时选区与当前行的绘制。

use super::*;
use crate::app::Clock;
use crate::app::animation::SCROLL_GLIDE;
use crate::app::scroll::ScrollGlide;

/// 打开一个 480 行的文件并绘制一帧，返回界面与目录。
///
/// 文件内容是同构的：60 个 8 行的小函数，第 `i` 个从第 `i * 8` 行开始，每行都短于一屏的宽度。
/// 期望的行号可由序号直接算出；480 行远超一屏高度，跳转需要滚过若干屏才能到达。
fn long_file(name: &str) -> (App, PathBuf) {
    let dir = search_folder(name);
    let mut src = String::new();
    for i in 0..60 {
        src.push_str(&format!(
            "fn item_{i}(config: &Config) -> usize {{\n    if config.enabled {{\n        config.value + {i}\n    }} else {{\n        0\n    }}\n}}\n\n"
        ));
    }
    std::fs::write(dir.join("src/long.rs"), src).unwrap();
    let mut app = app_with(&dir, false);
    app.open_path(&dir.join("src/long.rs"));
    paint(&mut app);
    (app, dir)
}

fn scroll(app: &App) -> f64 {
    app.editor.active().unwrap().scroll_line
}

/// 回归：从外部打开文件后窗口持有焦点，但最后收到的焦点事件是失去焦点，按键时不显示光标。
#[test]
fn input_to_an_unfocused_window_brings_back_the_caret() {
    let dir = sample_folder("focus-from-input");
    let path = dir.join("a.txt");
    std::fs::write(&path, "one\ntwo\n").unwrap();
    let mut app = app_with(&path, false);
    // 焦点在别处或窗口不在前台时，编辑区按无焦点绘制（选区变淡、当前行不高亮）。
    app.focus = Focus::Tree;
    app.window.focused = true;
    assert!(!app.editor_focused());
    app.focus = Focus::Editor;
    app.window.focused = false;
    assert!(!app.editor_focused());
    app.notice_focus_from_input();
    assert!(app.window.focused && app.editor_focused());
    let _ = std::fs::remove_dir_all(&dir);
}

/// 返回主修饰键：macOS 上为 `⌘`，其他系统上为 `Ctrl`。
fn command_key() -> winit::keyboard::ModifiersState {
    if cfg!(target_os = "macos") {
        winit::keyboard::ModifiersState::SUPER
    } else {
        winit::keyboard::ModifiersState::CONTROL
    }
}

#[test]
fn the_wheel_with_the_command_key_steps_the_font_size() {
    use winit::event::TouchPhase::{Moved, Started};
    use winit::keyboard::ModifiersState;

    let (mut app, dir) = long_file("wheel-font-size");
    let size = |app: &App| ViewFonts::of(&app.config).code;
    let notch =
        |app: &mut App, y: f32| app.on_wheel_event(MouseScrollDelta::LineDelta(0.0, y), Moved);
    let text = app.layout.text;
    app.pointer.mouse = (text.x + 40.0, text.y + 40.0);
    let start = size(&app);

    // 不按修饰键：滚动，字号不变。
    notch(&mut app, -1.0);
    assert!(app.editor.active().unwrap().scroll_line > 0.0);
    assert_eq!(size(&app), start);

    // 只按主修饰键：向上放大，向下缩小，不滚动。
    let top = app.editor.active().unwrap().scroll_line;
    app.pointer.modifiers = command_key();
    notch(&mut app, 1.0);
    assert_eq!(size(&app), start + 1.0);
    notch(&mut app, -1.0);
    assert_eq!(size(&app), start);
    assert_eq!(app.editor.active().unwrap().scroll_line, top);
    // 同时按着其他修饰键、鼠标不在编辑区或终端上时仍然滚动。
    app.pointer.modifiers = command_key() | ModifiersState::SHIFT;
    notch(&mut app, 1.0);
    app.pointer.modifiers = command_key();
    app.pointer.mouse = (app.layout.sidebar.x + 20.0, app.layout.sidebar.y + 80.0);
    notch(&mut app, 1.0);
    assert_eq!(size(&app), start);

    // 触控板：累计满一档才调整，每个事件至多一档。
    let pixels = |y: f32| MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, f64::from(y)));
    let step = crate::app::input::mouse::ZOOM_WHEEL_PIXELS * SCALE;
    app.pointer.mouse = (text.x + 40.0, text.y + 40.0);
    app.on_wheel_event(pixels(step / 2.0), Started);
    assert_eq!(size(&app), start);
    app.on_wheel_event(pixels(step * 5.0), Moved);
    assert_eq!(size(&app), start + 1.0);
    // 调整途中松开修饰键：余下的滚动量丢弃，既不调整也不滚动。
    let top = app.editor.active().unwrap().scroll_line;
    app.pointer.modifiers = ModifiersState::empty();
    app.on_wheel_event(pixels(-step * 5.0), Moved);
    assert_eq!(size(&app), start + 1.0);
    assert_eq!(app.editor.active().unwrap().scroll_line, top);
    // 滚动途中按下修饰键：仍是滚动。
    app.on_wheel_event(pixels(-step), Started);
    app.pointer.modifiers = command_key();
    app.on_wheel_event(pixels(-step * 5.0), Moved);
    assert_eq!(size(&app), start + 1.0);
    assert!(app.editor.active().unwrap().scroll_line > top);

    std::fs::remove_dir_all(&dir).unwrap();
}

/// 回归：跳转的平滑滚动进行中点击编辑区，光标落在屏幕上指针下的行，而不是滚动结束后在该处的行。
#[test]
fn a_click_during_a_glide_lands_on_the_line_under_the_pointer() {
    let (mut app, dir) = long_file("glide-click");
    let target = 300.0;
    app.set_active_scroll(target);
    let glide = ScrollGlide {
        doc: app.editor.active().unwrap().id,
        from: 0.0,
        clock: Clock::frozen(SCROLL_GLIDE / 2, SCROLL_GLIDE),
    };
    let shown = glide.shown(target);
    app.scroll.glide = Some(glide);

    // 点在文本区第 3 个显示行的中间。
    let text = app.layout.text;
    let lh = app.fonts.line_height;
    app.on_mouse_move(text.x + 40.0, text.y + 2.5 * lh);
    app.on_mouse_down(MouseButton::Left);
    app.on_mouse_up(MouseButton::Left);

    assert!(app.scroll.glide.is_none());
    assert_eq!(scroll(&app), shown);
    let doc = app.editor.active().unwrap();
    let (line, _) = doc.text().pos_to_line_col(doc.selection.head);
    assert_eq!(line, (shown + 2.5).floor() as usize);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 触控板的一次手势只沿开始时的主方向滚动：斜向滑动时竖直与横向不交替；下一次手势重新判断。
#[test]
fn a_trackpad_gesture_keeps_the_axis_it_started_with() {
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseScrollDelta::PixelDelta;
    use winit::event::TouchPhase::{Moved, Started};

    let dir = sample_folder("wheel-gesture-axis");
    let code = format!("let x = \"{}\";\n", "long ".repeat(400)).repeat(300);
    std::fs::write(dir.join("wide.rs"), code).unwrap();
    let mut app = app_with(&dir.join("wide.rs"), false);
    paint(&mut app);
    let text = app.layout.text;
    app.on_mouse_move(text.x + 100.0, text.y + 100.0);
    let at = |app: &App| {
        let doc = app.editor.active().unwrap();
        (doc.scroll_x, doc.scroll_line)
    };
    let pixels = |x: f64, y: f64| PixelDelta(PhysicalPosition::new(x, y));

    app.on_wheel_event(pixels(-9.0, -80.0), Started);
    let (x, line) = at(&app);
    assert!(x == 0.0 && line > 0.0, "{x} {line}");
    // 同一手势中横向位移变大：仍只竖直滚动。
    app.on_wheel_event(pixels(-80.0, -40.0), Moved);
    let (x, next) = at(&app);
    assert!(x == 0.0 && next > line, "{x} {next}");
    // 新的手势以横向为主：横向滚动，竖直位置不变。
    app.on_wheel_event(pixels(-80.0, -9.0), Started);
    assert!(at(&app).0 > 0.0);
    assert_eq!(at(&app).1, next);
    let _ = std::fs::remove_dir_all(&dir);
}
