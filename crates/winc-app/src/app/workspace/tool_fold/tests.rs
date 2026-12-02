//! `tool_fold` 模块的测试：工具栏按钮收起与展开时逐帧推进的程度。

use super::*;

impl ToolFold {
    /// 停在给定的程度上、不再推进的状态，仅用于测试截图。
    pub fn frozen(tools: [f32; TOOLS], more: f32) -> ToolFold {
        let mut shown = [0.0; TOOLS + 1];
        shown[..TOOLS].copy_from_slice(&tools);
        shown[TOOLS] = more;
        ToolFold {
            shown,
            target: shown,
            at: None,
            placed: true,
            frozen: true,
        }
    }
}
