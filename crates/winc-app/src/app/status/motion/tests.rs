//! 状态栏截图所用的固定动画进度。

use super::*;

impl StatusMotion {
    /// 把进行中的过渡都停在开始后 `at` 处，使测试和截图的结果固定。
    pub(crate) fn freeze(&mut self, at: Duration) {
        let frozen = |_: Clock| Clock::frozen(at, STATUS_SLIDE);
        for row in &mut self.rows {
            row.width.clock = row.width.clock.map(frozen);
            if let Some(fading) = &mut row.previous {
                fading.clock = frozen(fading.clock);
            }
            row.presence = match row.presence {
                Presence::Shown => Presence::Shown,
                Presence::Entering(c) => Presence::Entering(frozen(c)),
                Presence::Leaving(c) => Presence::Leaving(frozen(c)),
            };
        }
    }
}
