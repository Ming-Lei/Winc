//! 图片预览的缩放、滚动和拖动的测试。
//!
//! 操作方式与 PDF 预览相同：滚动平移，按住主修饰键滚动、捏合或 `⌘+`、`⌘−` 缩放。

use super::*;
use winit::event::TouchPhase;

mod copy;

/// 打开一张 8 × 8 的位图：按原大小显示，远小于预览区域。
fn small_image(name: &str) -> (App, PathBuf) {
    let dir = sample_folder(name);
    let path = dir.join("image.jpg");
    std::fs::write(
        &path,
        include_bytes!("../../../../winc-preview/testdata/red-8x8.jpg"),
    )
    .unwrap();
    let mut app = app_with(&path, false);
    app.wait_for_images();
    paint(&mut app);
    (app, dir)
}

/// 一张 1200 × 800 的 SVG 的源码：适应预览区域时已经缩小，放大后超出预览区域。
const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 800">
<rect width="1200" height="800" fill="#e8f0fc"/>
<rect x="40" y="40" width="500" height="320" fill="#367df2"/>
<circle cx="870" cy="390" r="220" fill="#ec704a"/>
<path d="M80 700L1120 100M80 100L1120 700" stroke="#19334d" stroke-width="12"/>
</svg>"##;

/// 以只看预览的方式打开 [`SVG`]。
fn large_image(name: &str) -> (App, PathBuf) {
    let dir = sample_folder(name);
    let path = dir.join("sample.svg");
    std::fs::write(&path, SVG).unwrap();
    let mut app = app_with(&path, false);
    app.set_preview_mode(winc_editor::PreviewMode::Preview);
    app.wait_for_images();
    paint(&mut app);
    (app, dir)
}

/// 返回图片当前的位置和预览区域。
fn placed(app: &App) -> (Rect, Rect) {
    let (picture, area) = app.shown_picture().expect("正在显示图片");
    (app.preview.picture_view.rect(picture, area).unwrap(), area)
}

/// 以一次新的触控板手势滚动 (`dx`, `dy`) 逻辑像素并重绘。
fn scroll(app: &mut App, dx: f32, dy: f32) {
    let delta = PhysicalPosition::new(f64::from(dx * SCALE), f64::from(dy * SCALE));
    app.on_wheel_event(MouseScrollDelta::PixelDelta(delta), TouchPhase::Started);
    paint(app);
}

/// 按住主修饰键把滚轮滚动一格：放大（`up`）或缩小一档，之后等待 SVG 按新的大小绘制完成。
fn zoom(app: &mut App, up: bool) {
    app.pointer.modifiers = command_modifiers();
    let y = if up { 1.0 } else { -1.0 };
    app.on_wheel_event(MouseScrollDelta::LineDelta(0.0, y), TouchPhase::Moved);
    app.pointer.modifiers = Default::default();
    app.wait_for_images();
    paint(app);
}

#[test]
fn the_view_resets_for_another_document_and_survives_a_reload() {
    let (mut app, dir) = large_image("picture-documents");
    let (fit, area) = placed(&app);
    let center = (area.x + area.w / 2.0, area.y + area.h / 2.0);
    app.on_mouse_move(center.0, center.1);
    for _ in 0..3 {
        zoom(&mut app, true);
    }
    scroll(&mut app, 0.0, -80.0);
    let (rect, _) = placed(&app);

    // 同一文档的图片重新加载：缩放与滚动位置保留。
    let reloaded = (app.editor.active().unwrap().picture().unwrap())
        .as_ref()
        .clone();
    app.editor.active_mut().unwrap().picture = Some(winc_editor::PictureState::Ready(
        std::sync::Arc::new(reloaded),
    ));
    app.wait_for_images();
    assert_eq!(placed(&app).0, rect);

    // 换到其他标签时结束拖动；回到图片时还原为适应预览区域。
    app.on_mouse_down(MouseButton::Left);
    assert!(matches!(app.pointer.drag, Drag::Picture { .. }));
    app.new_file();
    app.advance_images();
    assert_eq!(app.pointer.drag, Drag::None);
    assert!(app.shown_picture().is_none());
    // 没有显示图片时 `⌘+` 调整字号。
    assert!(!app.zoom_picture(Some(true), None));
    app.on_mouse_up(MouseButton::Left);
    app.activate_tab(0);
    app.wait_for_images();
    assert_eq!(placed(&app).0, fit);
    std::fs::remove_dir_all(dir).unwrap();
}
