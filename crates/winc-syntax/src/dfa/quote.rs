//! 判断一个引号是否结束它所在的字符串：分析这一行时，在字符串结束的各处比对引号的位置。

use super::run;
use crate::LineState;

/// 判断行首状态为 `state` 的一行 `line` 中，字节偏移 `at` 处的引号是否结束它所在的字符串。
pub(crate) fn closes_quote(index: u8, line: &str, state: LineState, at: usize) -> bool {
    let mut quote = QuoteProbe { at, closes: false };
    run(index, line, state, None, Some(&mut quote));
    quote.closes
}

/// [`closes_quote`] 分析一行时要判断的引号。
///
/// 字符串有三种结束方式：动态定界符结束模式、规则弹出字符串模式、一条规则匹配整个字符串而不
/// 进入模式，分别由下面三个方法在结束处判断。
pub(super) struct QuoteProbe {
    /// 引号在行中的字节偏移。
    at: usize,
    /// 该引号是否结束了字符串。
    closes: bool,
}

impl QuoteProbe {
    /// 长 `len` 的动态定界符结束了字符串模式：定界符从引号处开始时，引号结束字符串。
    ///
    /// `(pos, limit, next)` 是这次查找的起点、终点和结束后的位置；`line` 为真时定界符独占一行，
    /// 前面可以有空白。
    pub(super) fn delimiter_ended(
        &mut self,
        bytes: &[u8],
        (pos, limit, next): (usize, usize, usize),
        len: usize,
        line: bool,
    ) {
        let end = if line {
            limit - bytes[pos..limit].trim_ascii_start().len() + len
        } else {
            next
        };
        self.closes |= self.at + len == end;
    }

    /// 字符串模式中从 `start` 到 `end` 的规则弹出了模式：规则从引号处开始时，引号结束字符串。
    pub(super) fn popped(&mut self, start: usize, end: usize) {
        self.closes |= start < end && start == self.at;
    }

    /// 一条规则匹配了从 `start` 到 `end` 的整个字符串：引号是最后一个字符，且字符串以同种引号
    /// 开头时，引号结束字符串。
    pub(super) fn whole_string(&mut self, bytes: &[u8], start: usize, end: usize) {
        if self.at + 1 == end && start < self.at {
            self.closes |= bytes[start..self.at].contains(&bytes[self.at]);
        }
    }
}
