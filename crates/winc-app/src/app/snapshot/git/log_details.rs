//! Git 日志详情的测试：选中提交与改动文件、键盘走动、文件菜单、选中复制与滚动。

use super::*;

#[test]
fn refreshing_the_log_keeps_the_selection_and_its_details() {
    use crate::app::git::log::LogTarget;

    let Some((mut app, root)) = history_app("git-log-refresh", 10, false) else {
        return;
    };
    show_all_log(&mut app);
    paint(&mut app);
    app.select_log_row(4);
    let view = |app: &App| -> (Option<usize>, Option<String>, usize) {
        let v = app.editor.active().unwrap().log.as_deref().unwrap();
        let message = v.details.as_ref().and_then(|d| d.message.clone());
        (v.selected, message, v.commits.len())
    };
    // 选着的提交上下两个已经预取进了缓存：键盘走过去不用等。
    {
        let v = app.editor.active().unwrap().log.as_deref().unwrap();
        assert!(v.cached(&v.commits[3].oid).is_some());
        assert!(v.cached(&v.commits[5].oid).is_some());
    }
    // 详情做个记号：刷新后记号还在，说明没有清空重取，详情一栏不会闪烁。
    if let Some(d) = app
        .editor
        .active_mut()
        .unwrap()
        .log
        .as_deref_mut()
        .unwrap()
        .details
        .as_mut()
    {
        d.message = Some("记号".into());
    }
    app.press_log(LogTarget::Refresh);
    paint(&mut app);
    assert_eq!(view(&app), (Some(4), Some("记号".into()), 9));
    // 折好的说明行被缓存：再画一帧直接复用，不重新折行。
    let wrapped = |app: &App| app.git.log.wrapped.borrow().clone().unwrap();
    let first = wrapped(&app);
    assert_eq!(first.key.0, "记号");
    paint(&mut app);
    assert!(std::rc::Rc::ptr_eq(&first, &wrapped(&app)));
    assert!(!app.editor.active().unwrap().log.as_deref().unwrap().stale);

    // 换选一个详情还没取回来的提交：短时间内详情一栏继续显示上一条详情（此时点击旧提交号不生效），
    // 取回来一次换掉；超过等待时长还没返回才换成新的提交、显示「正在读取」。
    let copy = |app: &App| app.hits.log.iter().any(|(_, t)| *t == LogTarget::CopyOid);
    {
        let v = app.editor.active_mut().unwrap().log.as_deref_mut().unwrap();
        v.previous = v.details.clone();
        let oid = v.commits[1].oid.clone();
        v.selected = Some(1);
        v.details = Some(winc_editor::git::log::Details {
            oid,
            ..Default::default()
        });
    }
    app.git.log.waiting = Some(std::time::Instant::now() + std::time::Duration::from_secs(5));
    paint(&mut app);
    assert!(!copy(&app));
    app.git.log.waiting = None;
    paint(&mut app);
    assert!(copy(&app));

    // 筛选时选中的提交还在结果里就继续选中该提交。
    let oid = |app: &App| {
        let v = app.editor.active().unwrap().log.as_deref().unwrap();
        v.selected_oid().map(str::to_owned)
    };
    app.select_log_row(0);
    let first = oid(&app);
    app.change_log_query(|q| q.text = "调试".into());
    assert_eq!(oid(&app), first);

    // 刚开始取详情时不写「正在读取」，超过等待时长还没返回才显示。
    app.git.log.waiting = Some(std::time::Instant::now() + std::time::Duration::from_secs(5));
    assert!(app.log_quiet());
    app.git.log.waiting = Some(std::time::Instant::now());
    assert!(!app.log_quiet());
    app.git.log.list_waiting = None;
    // 选中以后要查的所在分支也在这里到时：之后没有要等的。
    let later = std::time::Instant::now() + std::time::Duration::from_secs(1);
    assert_eq!(app.log_tick(later), None);
    assert_eq!(app.git.log.waiting, None);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_log_shows_who_wrote_each_commit_and_copies_its_hash() {
    let Some((mut app, root)) = history_app("git-log-avatar", 40, false) else {
        return;
    };
    app.run_action(Action::GitShowLog);
    paint(&mut app);
    use crate::app::git::log::LogTarget;
    // 每一行都有作者头像，悬停提示名字和邮箱。
    let (avatar, _) = *app
        .hits
        .log
        .iter()
        .find(|(_, t)| *t == LogTarget::Avatar(0))
        .expect("第一行的头像");
    app.on_mouse_move(avatar.x + 4.0, avatar.y + avatar.h / 2.0);
    assert_eq!(app.pointer.hover, Hover::Log(LogTarget::Avatar(0)));
    assert!(app.pointer.hover.has_tooltip());
    // 点头像和点这一行一样：选中该提交。
    click(&mut app, (avatar.x + 4.0, avatar.y + avatar.h / 2.0));
    let oid = {
        let view = app.editor.active().unwrap().log.as_deref().unwrap();
        assert_eq!(view.selected, Some(0));
        view.commits[0].oid.clone()
    };
    // ⌘C 复制选中提交的完整提交号。
    app.run_action(Action::Copy);
    assert_eq!(app.clipboard.copied.as_deref(), Some(oid.as_str()));
    let _ = std::fs::remove_dir_all(&root);
}

/// 截图：键盘进到详情的文件列表，选着第二个文件。
#[test]
#[ignore = "截图，手动运行"]
fn shoot_git_log_file_keys() {
    use crate::app::git::log::LogTarget;
    let Some((mut app, root)) = history_app("git-log-file-keys", 40, false) else {
        return;
    };
    app.run_action(Action::GitShowLog);
    paint(&mut app);
    let last = app
        .editor
        .active()
        .unwrap()
        .log
        .as_deref()
        .unwrap()
        .commits
        .len()
        - 1;
    app.press_log(LogTarget::Row(0));
    app.pointer.modifiers = command_modifiers();
    app.press_log(LogTarget::Row(last));
    app.pointer.modifiers = ModifiersState::empty();
    paint(&mut app);
    app.log_key(&Key::Named(NamedKey::Tab));
    app.log_key(&Key::Named(NamedKey::ArrowDown));
    shoot(&mut app, "log-file-keys");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_file_in_the_log_details_has_a_menu_and_a_full_path_tip() {
    use crate::app::git::log::LogTarget;
    use crate::app::input::context_menu::{MenuCommand, MenuTarget};

    let Some((mut app, root)) = history_app("git-log-file-menu", 10, false) else {
        return;
    };
    // 再提交一个藏在很深的目录里的文件：详情里目录写不下。
    let deep = "backend/internal/application/gateway/provider/quality_retry/selector";
    std::fs::create_dir_all(root.join(deep)).unwrap();
    std::fs::write(root.join(deep).join("retry.rs"), "fn retry() {}\n").unwrap();
    git_in(&root, &["add", "."]);
    git_in(
        &root,
        &[
            "-c",
            "user.name=张伟",
            "-c",
            "user.email=zhang@example.com",
            "commit",
            "-q",
            "-m",
            "重试",
        ],
    );
    app.git_refresh();
    app.run_action(Action::GitShowLog);
    paint(&mut app);
    let full = format!("{deep}/retry.rs");
    assert_eq!(app.log_file_tip(0).as_deref(), Some(full.as_str()));
    assert_eq!(app.git.log.long_files, [0]);
    assert!(Hover::Log(LogTarget::File(0)).has_tooltip());

    // 右键文件：菜单作用于该文件，键盘焦点也移到该文件。
    let (file, _) = *app
        .hits
        .log
        .iter()
        .find(|(_, t)| *t == LogTarget::File(0))
        .unwrap();
    right_click(&mut app, (file.x + 40.0, file.y + file.h / 2.0));
    assert!(matches!(
        app.overlays.context_menu.as_ref().map(|m| &m.target),
        Some(MenuTarget::LogFile(0, path)) if path.ends_with("retry.rs")
    ));
    assert_eq!(app.git.log.file, Some(0));
    let commands: Vec<MenuCommand> = menu_commands(&app).into_iter().map(|(c, _)| c).collect();
    assert_eq!(
        &commands[..4],
        [
            MenuCommand::GitShowDiff,
            MenuCommand::LogCompareWithLocal,
            MenuCommand::GitOpenFile,
            MenuCommand::FileHistory
        ]
    );
    assert_eq!(
        commands[commands.len() - 3..],
        [
            MenuCommand::CopyPath,
            MenuCommand::CopyRelativePath,
            MenuCommand::CopyFileName
        ]
    );
    app.run_menu_command(MenuCommand::CopyFileName);
    assert_eq!(app.clipboard.copied.as_deref(), Some("retry.rs"));

    // 显示文件历史：打开只显示该文件历史的日志标签。
    right_click(&mut app, (file.x + 40.0, file.y + file.h / 2.0));
    app.run_menu_command(MenuCommand::FileHistory);
    let title = app.editor.active().unwrap().title.clone().unwrap();
    assert!(title.starts_with("retry.rs"), "{title}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn text_in_the_log_details_can_be_selected_and_copied() {
    let Some((mut app, root)) = history_app("git-log-select", 10, false) else {
        return;
    };
    app.run_action(Action::GitShowLog);
    paint(&mut app);
    let row = {
        let v = app.editor.active().unwrap().log.as_deref().unwrap();
        v.commits
            .iter()
            .position(|c| c.subject == "登录：失败三次后锁定")
            .unwrap()
    };
    app.select_log_row(row);
    paint(&mut app);
    let runs = app.git.log.runs.clone();
    assert!(runs.len() >= 4, "说明、正文、作者、邮箱、时间都能选");
    assert_eq!(runs[0].text, "登录：失败三次后锁定");

    // 从说明的第一个字按下，拖到正文那一行的行尾：说明和正文之间换行。
    let (start, body) = (&runs[0], &runs[1]);
    let y0 = start.row.y + start.row.h / 2.0;
    app.on_mouse_move(start.x + 1.0, y0);
    assert_eq!(app.pointer.cursor_icon, CursorIcon::Text);
    app.on_mouse_down(MouseButton::Left);
    let end = *body.edges.last().unwrap();
    app.on_mouse_move(end + 30.0, body.row.y + body.row.h / 2.0);
    app.on_mouse_up(MouseButton::Left);
    let want = format!("{}\n{}", start.text, body.text);
    assert_eq!(app.log_selected_text().as_deref(), Some(want.as_str()));
    app.run_action(Action::Copy);
    assert_eq!(app.clipboard.copied.as_deref(), Some(want.as_str()));
    paint(&mut app);

    // 双击一行选中整行（邮箱）；点空白处清掉，⌘C 回到复制提交号。
    let email = app
        .git
        .log
        .runs
        .iter()
        .find(|r| r.text.contains('@'))
        .cloned()
        .unwrap();
    let at = (email.x + 2.0, email.row.y + email.row.h / 2.0);
    double_click(&mut app, at);
    assert_eq!(
        app.log_selected_text().as_deref(),
        Some(email.text.as_str())
    );
    let blank = app.log_parts().details;
    click(&mut app, (blank.right() - 4.0, blank.bottom() - 60.0));
    assert_eq!(app.log_selected_text(), None);
    app.run_action(Action::Copy);
    let oid = {
        let v = app.editor.active().unwrap().log.as_deref().unwrap();
        v.commits[row].oid.clone()
    };
    assert_eq!(app.clipboard.copied.as_deref(), Some(oid.as_str()));
    let _ = std::fs::remove_dir_all(&root);
}

/// 回归：日志的「刷新」要一并刷新未提交的更改和分支，并且每次都能看出点过了。
#[test]
fn refreshing_the_log_updates_the_repository_state_and_reports_it() {
    use crate::app::git::log::LogTarget;

    let Some((mut app, root)) = history_app("git-log-refresh-state", 3, false) else {
        return;
    };
    show_all_log(&mut app);
    paint(&mut app);
    let git = |args: &[&str]| {
        let run = Command::new("git").arg("-C").arg(&root).args(args).output();
        assert!(run.unwrap().status.success());
    };
    git(&["branch", "made-elsewhere"]);
    std::fs::write(root.join("made-elsewhere.txt"), "x").unwrap();
    let uncommitted = |app: &App| {
        let view = app.editor.active().unwrap().log.as_deref().unwrap();
        app.log_uncommitted(view)
    };
    let has_branch = |app: &App| (app.git.branches.iter()).any(|b| b.name == "made-elsewhere");
    assert_eq!(uncommitted(&app), 0);
    assert!(!has_branch(&app));

    app.status.message = None;
    app.press_log(LogTarget::Refresh);
    paint(&mut app);
    assert!(uncommitted(&app) > 0);
    assert!(has_branch(&app));
    assert_eq!(
        app.status.message.as_deref(),
        Some(winc_i18n::t!("git-log-refreshed"))
    );
    assert_eq!(app.git.log.refreshing, None);
}

/// 截图：从日志打开的差异，上方是提交说明条，左侧文件栏按目录分组（`history-diff`）。
#[test]
#[ignore = "截图，手动运行"]
fn shoot_history_diff() {
    let Some((mut app, root)) = history_app("git-history-diff-shot", 10, false) else {
        return;
    };
    std::fs::create_dir_all(root.join("src/auth")).unwrap();
    std::fs::create_dir_all(root.join("docs/guide")).unwrap();
    for (path, text) in [
        ("src/login.rs", "pub fn login() { check(); audit(); }\n"),
        ("src/auth/audit.rs", "pub fn audit() {}\n"),
        ("src/auth/token.rs", "pub fn token() {}\n"),
        (
            "src/auth/session_token_refresh_and_revocation.rs",
            "pub fn refresh() {}\n",
        ),
        ("docs/guide/login.md", "# 登录\n"),
        ("src/config.rs", "pub struct Config { audit: bool }\n"),
        ("README.md", "# demo\n\n登录会记录审计日志\n"),
    ] {
        std::fs::write(root.join(path), text).unwrap();
    }
    git_in(&root, &["add", "."]);
    let author = ["-c", "user.name=张伟", "-c", "user.email=zhang@example.com"];
    git_in(
        &root,
        &[&author[..], &["commit", "-q", "-m", "登录：记录审计日志"]].concat(),
    );
    git_in(&root, &["branch", "session-token-refresh-and-revocation"]);
    app.git_refresh();
    app.run_action(Action::GitShowLog);
    app.update_state(|state| {
        state.diff_files_tree = Some(true);
        state.log_files_tree = Some(true);
    });
    paint(&mut app);
    app.select_log_row(0);
    for _ in 0..10 {
        paint(&mut app);
        app.poll_log();
    }
    std::thread::sleep(std::time::Duration::from_millis(500));
    shoot(&mut app, "history-details");
    // 鼠标停在分支面板里放不下的名字上：写全名，伸到提交列表上面。
    let rows = app.log_branch_rows();
    let long = rows.iter().position(|r| {
        matches!(r, crate::app::git::log::BranchRow::Branch { label, .. }
            if label.starts_with("session"))
    });
    let target = crate::app::git::log::LogTarget::BranchRow(long.unwrap());
    let rect = app.hits.log.iter().find(|(_, t)| *t == target).unwrap().0;
    app.on_mouse_move(rect.x + 40.0, rect.y + rect.h / 2.0);
    paint(&mut app);
    shoot(&mut app, "history-branches-hover");
    app.on_mouse_move(rect.x + 40.0, rect.y + 300.0);
    paint(&mut app);
    app.press_log(crate::app::git::log::LogTarget::File(2));
    for _ in 0..10 {
        paint(&mut app);
        app.poll_log();
    }
    std::thread::sleep(std::time::Duration::from_millis(500));
    shoot(&mut app, "history-diff");
    // 鼠标停在放不下的名字上：写全名，伸到差异上面。
    let (files, _, _) = app.log_diff_tree_source().unwrap();
    let long = files
        .iter()
        .position(|f| f.path.ends_with("session_token_refresh_and_revocation.rs"));
    let target = crate::app::DiffTarget::File(long.unwrap());
    let rect = app.hits.diff.iter().find(|(_, t)| *t == target).unwrap().0;
    app.on_mouse_move(rect.x + 30.0, rect.y + rect.h / 2.0);
    paint(&mut app);
    shoot(&mut app, "history-diff-hover");
    // 鼠标停在文件栏的右边缘上：强调色的竖线。
    let edge = crate::app::DiffTarget::FilesEdge;
    let rect = app.hits.diff.iter().find(|(_, t)| *t == edge).unwrap().0;
    app.on_mouse_move(rect.x + rect.w / 2.0, rect.y + 400.0);
    paint(&mut app);
    assert_eq!(app.pointer.hover, crate::app::Hover::Diff(edge));
    shoot(&mut app, "history-diff-edge");
    let _ = std::fs::remove_dir_all(&root);
}

/// 点击尚未加载的父提交链接或提交图连线时，自动分批加载更多历史并跳转，超出限额时以既有提示放弃。
#[test]
fn unloaded_parent_and_graph_line_auto_load_history_with_bound() {
    use crate::app::git::log::LogTarget;
    use std::fmt::Write as _;
    use std::io::Write as _;
    use std::process::{Command, Stdio};
    use winc_editor::git::log::BATCH;

    let Some((mut app, root)) = git_app("git-log-auto-seek", false) else {
        return;
    };
    git_in(&root, &["add", "."]);
    git_in(&root, &["commit", "-q", "-m", "base"]);
    let head = Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    let base = std::str::from_utf8(&head.stdout).unwrap().trim().to_owned();

    // 在主干上写入超过两批的线性提交，并由最新提交合并自最早的基础提交。
    let extra = 2 * BATCH + 20;
    let mut stream = String::new();
    for i in 0..extra {
        let time = 1_800_000_000 + i;
        writeln!(
            stream,
            "commit refs/heads/main\nmark :{}\ncommitter Test <t@t> {time} +0000\ndata 5\nc{:04}",
            i + 1,
            i
        )
        .unwrap();
        if i == 0 {
            writeln!(stream, "from {base}").unwrap();
        }
        stream.push('\n');
    }
    let merge_time = 1_800_000_000 + extra + 1;
    writeln!(
        stream,
        "commit refs/heads/main\ncommitter Test <t@t> {merge_time} +0000\ndata 5\nmerge\nfrom :{extra}\nmerge {base}\n"
    )
    .unwrap();
    let mut import = Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["fast-import", "--quiet"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    import
        .stdin
        .take()
        .unwrap()
        .write_all(stream.as_bytes())
        .unwrap();
    assert!(import.wait().unwrap().success());

    app.git_refresh();
    show_all_log(&mut app);
    paint(&mut app);

    // 首批只有 BATCH 条，合并提交的第二个父提交（base）尚未加载。
    let view = app.log_view().unwrap();
    assert_eq!(view.commits.len(), BATCH);
    assert_eq!(view.commits[0].subject, "merge");
    assert_eq!(view.commits[0].parents[1], base);
    assert!(view.commits.iter().all(|c| c.oid != base));

    // 点击第二个父提交链接：自动加载下一批并跳转到 base。
    app.select_log_row(0);
    app.press_log(LogTarget::Parent(1));
    assert_eq!(app.log_view().unwrap().selected_oid(), Some(base.as_str()));
    assert!(app.log_view().unwrap().commits.len() > BATCH);

    // 重新打开后测试提交图连线自动加载：先定位到合并提交的另一条连线（第二父提交方向）。
    app.reload_log(app.log_doc().unwrap().id);
    paint(&mut app);
    let view = app.log_view().unwrap();
    assert_eq!(view.commits.len(), BATCH);
    let side_line = view.graph[0]
        .down
        .iter()
        .find(|s| s.line != view.graph[0].line)
        .expect("合并提交有指向第二父提交的连线")
        .line;
    assert_eq!(app.log_line_target(0, side_line), None);
    app.press_log(LogTarget::Line(0, side_line));
    assert_eq!(app.log_view().unwrap().selected_oid(), Some(base.as_str()));

    // 限额内未找到目标时放弃并给出既有的未加载提示。
    app.reload_log(app.log_doc().unwrap().id);
    paint(&mut app);
    assert_eq!(app.log_view().unwrap().commits.len(), BATCH);
    app.seek_log(crate::app::git::log::SeekGoal::Parent(base.clone()), BATCH);
    assert_ne!(app.log_view().unwrap().selected_oid(), Some(base.as_str()));
    assert_eq!(
        app.status.message.as_deref(),
        Some(winc_i18n::t!("git-log-parent-not-loaded"))
    );
    let _ = std::fs::remove_dir_all(&root);
}
