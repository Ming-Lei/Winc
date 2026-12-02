use std::time::Duration;

use super::*;
use crate::app::{StatusItem, animation::Clock, animation::SIDEBAR_ANIMATION};
use winc_pty::protocol::ToHelper;

#[test]
fn reopening_the_right_terminal_at_the_live_bottom_preserves_the_view() {
    reopen_terminal_panel(true, false);
}

fn reopen_terminal_panel(right: bool, scrolled: bool) {
    let dock = if right { "right" } else { "bottom" };
    let view = if scrolled { "history" } else { "live" };
    let dir = sample_folder(&format!("terminal-reopen-{dock}-{view}"));
    let mut app = blank_app(false);
    app.config.terminal_right = Some(right);
    let mut term = show_terminal(&mut app, "\x1b[?25l");
    let size = app.terminal_size();
    let id = app.terminal.tab().unwrap().id;
    let screen = |label: &str| {
        (0..size.rows)
            .map(|row| format!("\x1b[48;2;215;153;33m \x1b[0m{label} {row}"))
            .collect::<Vec<_>>()
            .join("\r\n")
    };
    let log = app.attach_recording_helper(&dir);
    let mut seen = 0;
    let mut credit = true;
    let mut deliver = |app: &mut App, term: &mut winc_pty::Terminal| {
        let messages = app.sent_to_helper(&log);
        for message in &messages[seen..] {
            match message {
                ToHelper::Credit { tab } if *tab == id => credit = true,
                ToHelper::Resize { tab, size } if *tab == id => term.resize(*size),
                ToHelper::History {
                    tab,
                    id: req,
                    start,
                    end,
                } if *tab == id => {
                    let (start, lines) = term.history(*start, *end);
                    app.terminal_message(FromHelper::History {
                        tab: id,
                        id: *req,
                        start,
                        lines,
                        more: false,
                    });
                }
                _ => {}
            }
        }
        seen = messages.len();
        if credit && let Some(frame) = term.take_frame() {
            credit = false;
            app.terminal_message(FromHelper::Frame { tab: id, frame });
            return true;
        }
        false
    };
    let step = |app: &mut App, millis| {
        let elapsed = Duration::from_millis(millis);
        app.terminal.frozen = Some(elapsed);
        if let Some(motion) = &mut app.terminal.primary.motion {
            motion.clock = Clock::stopped(SIDEBAR_ANIMATION, elapsed);
        }
        app.prepare_frame();
        let mut renderer = app.frame.renderer.take().unwrap();
        app.declare_base(&mut renderer);
        assert!(app.draw_scrolled(&mut renderer));
        app.frame.renderer = Some(renderer);
        app.after_terminal_frame();
    };
    let check = |app: &App, millis| {
        if app.layout.terminal.w <= 0.0 {
            return;
        }
        let view = app.terminal_view();
        let x = view.x + app.metrics.terminal_cell * 0.5;
        if x >= app.layout.window.right() {
            return;
        }
        let image = app.frame.renderer.as_ref().unwrap().snapshot().unwrap();
        let (_, origin) = app.terminal_origin();
        let stop = view.bottom().min(app.layout.status.y);
        let mut count = 0;
        for row in 0..size.rows + 2 {
            let y = origin + (f32::from(row) + 0.5) * app.fonts.terminal_line_height;
            if y < view.y || y >= stop {
                continue;
            }
            let (x, y) = ((x * SCALE) as usize, (y * SCALE) as usize);
            let pixel = image.pixels[y * image.width as usize + x] & 0x00ff_ffff;
            assert_eq!(
                pixel, 0x00d7_9921,
                "右侧停靠 {right}，翻阅历史 {scrolled}，{millis} ms，第 {row} 行"
            );
            count += 1;
        }
        if millis == 200 {
            assert!(
                count >= size.rows,
                "右侧停靠 {right}，{millis} ms，实际 {count} 行，视口 {view:?}，原点 {origin}"
            );
        }
    };
    let button = |app: &App| {
        let (pill, _) = *app
            .hits
            .status
            .iter()
            .find(|(_, item)| *item == StatusItem::Terminal)
            .unwrap();
        (pill.x + pill.w / 2.0, pill.y + pill.h / 2.0)
    };

    if scrolled {
        let history = format!("{}\r\n", screen("history"));
        term.feed(history.repeat(3).as_bytes());
    }
    term.feed(screen("old").as_bytes());
    assert!(deliver(&mut app, &mut term));
    let anchor = scrolled.then_some(u64::from(size.rows));
    if let Some(anchor) = anchor {
        let tab = app.terminal.tab_mut().unwrap();
        tab.scroll_to(anchor, 0);
        serve(&mut app, &term);
    }
    step(&mut app, 200);
    check(&app, 200);
    deliver(&mut app, &mut term);
    let at = button(&app);
    app.terminal.frozen = Some(Duration::ZERO);
    click(&mut app, at);
    assert!(!app.terminal.primary.open);
    for millis in [0, 40, 100, 200] {
        step(&mut app, millis);
        check(&app, millis);
        deliver(&mut app, &mut term);
    }
    assert_eq!(app.layout.terminal, Rect::default());
    term.feed(format!("\r\x1b[{}A\x1b[J{}", size.rows - 1, screen("new")).as_bytes());
    assert!(deliver(&mut app, &mut term));
    term.feed(format!("\r\x1b[{}A\x1b[J{}", size.rows - 1, screen("latest")).as_bytes());
    assert!(!deliver(&mut app, &mut term));

    let at = button(&app);
    app.terminal.frozen = Some(Duration::ZERO);
    click(&mut app, at);
    assert!(app.terminal.primary.open);
    assert_eq!(app.layout.terminal, Rect::default());
    let opening_rows = app.terminal.tab().unwrap().grid_rows();
    for millis in [0, 10, 40, 100, 160, 200] {
        step(&mut app, millis);
        check(&app, millis);
        assert_eq!(deliver(&mut app, &mut term), millis == 0);
        if let Some(anchor) = anchor {
            assert_eq!(app.terminal.tab().unwrap().top(), anchor);
        } else {
            assert_eq!(app.terminal.tab().unwrap().scroll_position().0, 0.0);
        }
    }
    assert_eq!(opening_rows, usize::from(size.rows));
    assert!(
        app.terminal
            .tab()
            .unwrap()
            .rows
            .iter()
            .all(|line| line.trimmed().starts_with(" latest"))
    );
    assert!(
        !app.sent_to_helper(&log)
            .iter()
            .any(|message| matches!(message, ToHelper::Resize { .. } | ToHelper::Spawn { .. }))
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
