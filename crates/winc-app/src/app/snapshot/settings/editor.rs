//! 「编辑器」页设置的测试：行高、自动配对、连字与斜体注释开关。

use super::*;

/// 行高是字号的倍数：默认的 20/13 不在 0.1 倍的档位上，加一档移到 1.6，减一档回到 1.5 时没有
/// 浮点误差；行高随字号一同缩放。
#[test]
fn the_line_height_scales_with_the_font_size() {
    let dir = sample_folder("settings-editor-line-height");
    let mut app = app_with(&dir.join("short.rs"), false);
    assert_eq!(app.setting_value(Setting::EditorLineHeight).0, "1.54");

    app.settings_adjust(Setting::EditorLineHeight, true);
    assert_eq!(app.setting_value(Setting::EditorLineHeight).0, "1.6");
    // 12 × 1.6 = 19.2，取整到整像素。
    assert_eq!(app.fonts.line_height, 19.0);
    app.config.editor_size = Some(20.0);
    app.apply_font_sizes();
    assert_eq!(app.fonts.line_height, 32.0);

    app.settings_adjust(Setting::EditorLineHeight, false);
    assert_eq!(app.config.editor_line_height, Some(1.5));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn auto_pair_switches_apply_to_the_open_document_and_reset_independently() {
    use winc_config::AutoPair;
    use winc_editor::Command;

    let dir = sample_folder("settings-auto-pairs");
    let path = dir.join("pairs.md");
    std::fs::write(&path, "").unwrap();
    let mut app = app_with(&path, false);
    app.open_settings();
    app.settings_show_page(SettingsPage::Editor);

    for pair in AutoPair::ALL {
        let setting = Setting::AutoPair(pair);
        assert!(app.switch_on(setting));
        app.settings_toggle(setting);
        assert!(!app.switch_on(setting));
    }
    app.close_settings();
    let typed = "([{\"'`（";
    for c in typed.chars() {
        app.run(Command::Insert(c.to_string()));
    }
    let text = |app: &App| {
        app.editor
            .active()
            .unwrap()
            .text_range(0, usize::MAX)
            .unwrap()
    };
    assert_eq!(text(&app), typed);

    app.settings_reset(Setting::AutoPair(AutoPair::Brackets));
    app.run(Command::DocEnd { extend: false });
    app.run(Command::Insert("[".into()));
    assert_eq!(text(&app), format!("{typed}[]"));
    assert!(!app.switch_on(Setting::AutoPair(AutoPair::Quotes)));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 连字是编辑器页的开关，默认关闭；打开、关闭都写回配置。字体是否真的连写取决于字体，这里只核对
/// 开关本身。
#[test]
fn the_ligature_switch_writes_the_config() {
    let dir = sample_folder("settings-editor-ligatures");
    let mut app = app_with(&dir.join("short.rs"), false);
    assert_eq!(Setting::EditorLigatures.page(), SettingsPage::Editor);
    assert!(!app.switch_on(Setting::EditorLigatures));
    app.settings_toggle(Setting::EditorLigatures);
    assert_eq!(app.config.editor_font_ligatures, Some(true));
    app.settings_toggle(Setting::EditorLigatures);
    assert_eq!(app.config.editor_font_ligatures, Some(false));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_italic_comments_switch_writes_the_config() {
    let dir = sample_folder("settings-italic-comments");
    let mut app = app_with(&dir.join("short.rs"), false);
    assert_eq!(Setting::ItalicComments.page(), SettingsPage::Editor);
    assert!(app.switch_on(Setting::ItalicComments));
    app.settings_toggle(Setting::ItalicComments);
    assert_eq!(app.config.editor_italic_comments, Some(false));
    assert!(!app.italic_comments());
    app.settings_toggle(Setting::ItalicComments);
    assert_eq!(app.config.editor_italic_comments, Some(true));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 截图：「文本」一组中的「斜体注释」，以及注释在开关前后的样子。
#[test]
#[ignore = "截图，手动运行"]
fn shoot_italic_comments() {
    let dir = sample_folder("settings-italic-comments-shot");
    let path = dir.join("comments.rs");
    let code = "/// Returns the sum of two numbers.\n\
                fn add(a: u32, b: u32) -> u32 {\n    a + b // cannot overflow\n}\n";
    std::fs::write(&path, code).unwrap();
    let mut app = app_with(&path, false);
    shoot(&mut app, "italic-comments-on");
    app.settings_toggle(Setting::ItalicComments);
    shoot(&mut app, "italic-comments-off");
    app.open_settings();
    app.settings_show_page(SettingsPage::Editor);
    let layout = app.settings_layout();
    let row = layout.row(Setting::ItalicComments).unwrap().row;
    app.settings.scroll += (row.bottom() - layout.body.bottom() + 120.0).max(0.0);
    paint(&mut app);
    std::thread::sleep(std::time::Duration::from_millis(500));
    shoot(&mut app, "settings-italic-comments");
    let _ = std::fs::remove_dir_all(&dir);
}
