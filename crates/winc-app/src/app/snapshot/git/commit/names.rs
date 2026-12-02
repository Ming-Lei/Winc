//! 提交视图中文件行的测试：名称的省略、目录的显示和按钮的收起。

use super::*;

#[test]
#[ignore = "截图，手动运行"]
fn shoot_commit_overflow() {
    for dark in [false, true] {
        let name = if dark {
            "overflow-dark"
        } else {
            "overflow-light"
        };
        let Some((dir, long)) = long_name_repo(name) else {
            return;
        };
        let mut app = app_with(&dir, dark);
        app.settings_toggle(Setting::GitModule);
        app.run_action(Action::ShowCommit);
        paint(&mut app);
        let rows = app.commit_rows();
        let status = app.git.status.clone().unwrap();
        let i = rows
            .iter()
            .position(|r| {
                matches!(r, CommitRow::File { index, .. }
                    if status.entries[*index].path.ends_with(&long))
            })
            .unwrap();
        let list = app.commit_parts().list;
        // 滚到该行位于列表上部，悬停后截图。
        let scroll = (i as f32 - 3.0) * COMMIT_ROW;
        app.git.commit.scroll = scroll.clamp(0.0, app.commit_max_scroll());
        paint(&mut app);
        let y = list.y + i as f32 * COMMIT_ROW - app.git.commit.scroll + COMMIT_ROW / 2.0;
        app.on_mouse_move(list.x + 120.0, y);
        shoot(&mut app, name);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn long_commit_messages_scroll_with_the_wheel() {
    // 回归：提交信息超过最大行数时，滚轮无法滚动，每帧都回到光标所在的行。
    let Some((mut app, root)) = git_app("git-commit-message-scroll", false) else {
        return;
    };
    app.run_action(Action::ShowCommit);
    let text: Vec<String> = (1..=30).map(|i| format!("第 {i} 行")).collect();
    app.git.commit.message.set_text(&text.join("\n"));
    paint(&mut app);
    // 光标在末尾，框内露出的是最后几行。
    let bottom = app.git.commit.message.view.scroll;
    assert!(bottom > 0.0);

    let message = app.commit_parts().message;
    app.pointer.mouse = (message.x + 20.0, message.y + 20.0);
    app.on_wheel(MouseScrollDelta::LineDelta(0.0, 2.0));
    paint(&mut app);
    let up = app.git.commit.message.view.scroll;
    assert!(up < bottom);
    // 往上滚过头停在第一行，不出现负的滚动量。
    for _ in 0..20 {
        app.on_wheel(MouseScrollDelta::LineDelta(0.0, 5.0));
    }
    paint(&mut app);
    assert_eq!(app.git.commit.message.view.scroll, 0.0);
    // 往下滚过头停在最后一行。
    for _ in 0..20 {
        app.on_wheel(MouseScrollDelta::LineDelta(0.0, -5.0));
    }
    paint(&mut app);
    assert_eq!(app.git.commit.message.view.scroll, bottom);

    // 键入文字后回到光标所在的行。
    app.on_wheel(MouseScrollDelta::LineDelta(0.0, 5.0));
    paint(&mut app);
    app.focus = Focus::CommitMessage;
    let end = app.git.commit.message.text().len();
    app.edit_field(|f| {
        f.set_caret(end, false);
        f.insert("！")
    });
    paint(&mut app);
    assert_eq!(app.git.commit.message.view.scroll, bottom);
    let _ = std::fs::remove_dir_all(&root);
}

/// 在终端里只暂存了一部分的文件与其他文件的处理相同：勾选框为全选，提交的是工作区里的内容，
/// 与暂存区无关。
#[test]
fn files_staged_in_the_terminal_commit_what_is_in_the_working_tree() {
    let Some((mut app, root)) = git_app("git-commit-partly-staged", false) else {
        return;
    };
    let main = root.join("src/main.rs");
    std::fs::write(&main, "staged\n").unwrap();
    git_in(&root, &["add", "src/main.rs"]);
    std::fs::write(&main, "staged\nnot staged\n").unwrap();
    app.git_refresh();
    app.run_action(Action::ShowCommit);
    paint(&mut app);
    let status = app.git.status.clone().unwrap();
    let entry = status.entries.iter().find(|e| e.path == main).unwrap();
    assert!(entry.staged.is_some() && entry.unstaged.is_some());
    assert_eq!(app.git.commit.file_state(entry), Some(true));

    app.git.commit.message.set_text("提交工作区里的内容");
    app.git_commit();
    let head = Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["show", "HEAD:src/main.rs"])
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&head.stdout),
        "staged\nnot staged\n"
    );
    let status = app.git.status.clone().unwrap();
    assert!(status.entries.iter().all(|e| e.path != main));
    let _ = std::fs::remove_dir_all(&root);
}

/// 截图：侧栏较窄时按目录排列的改动列表（`commit-narrow-dirs`），检查并起来的目录名截短后
/// 仍以淡色分隔符显示。
#[test]
#[ignore = "截图，手动运行"]
fn shoot_commit_narrow_dirs() {
    let Some((mut app, root)) = git_app("git-commit-narrow", false) else {
        return;
    };
    let deep = root.join("crates/winc-app/src/app/snapshot/git");
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::write(deep.join("commit.rs"), "a\n").unwrap();
    let view = root.join("crates/winc-app/src/view/git");
    std::fs::create_dir_all(&view).unwrap();
    std::fs::write(view.join("commit.rs"), "b\n").unwrap();
    app.git_refresh();
    app.git.commit.set_flat(false);
    app.panels.sidebar.width = 200.0;
    app.relayout();
    app.run_action(Action::ShowCommit);
    shoot(&mut app, "commit-narrow-dirs");
    let _ = std::fs::remove_dir_all(&root);
}
