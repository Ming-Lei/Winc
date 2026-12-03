//! 把标签页移到新窗口：移过去的文档带着未保存的修改、撤销记录和光标。

use super::*;
use winc_editor::Document;

use crate::winc::{Handoff, Request};

/// 文档 `doc` 能否移到其他窗口：有路径的文件和未命名的文档。终端、差异、日志和不对应文件的
/// 只读标签由所在窗口管理，不能移。
pub(in crate::app) fn movable(doc: &Document) -> bool {
    doc.path.is_some() || (!doc.terminal && doc.title.is_none() && doc.edits_text())
}

impl App {
    /// 把 `ids` 中能移的文档（见 [`movable`]）移到新窗口：等它们在后台的保存完成后从本窗口的
    /// 各窗格去掉，连同未保存的修改、撤销记录和光标交给新窗口。不能移的留在本窗口。
    pub(in crate::app) fn move_tabs_to_new_window(&mut self, ids: &[DocumentId]) {
        let Some(key) = self.link.key else {
            return;
        };
        let ids: Vec<DocumentId> = (ids.iter().copied())
            .filter(|&id| self.editor.document(id).is_some_and(movable))
            .collect();
        if ids.is_empty() {
            return;
        }
        for &id in &ids {
            self.wait_for_save(id);
        }
        self.leave_other_panes(&ids);
        let documents = self.take_tabs(&ids, false);
        let handoff = Handoff::new(documents);
        self.link
            .shared
            .request(Request::MoveToNewWindow(key, handoff));
    }

    /// 接过其他窗口移来的文档 `documents`（见 [`App::move_tabs_to_new_window`]）：依次放在前台
    /// 窗格的最后，最后一个成为当前标签，焦点回到编辑区。
    pub(crate) fn adopt_documents(&mut self, documents: Vec<Document>) {
        if documents.is_empty() {
            return;
        }
        for document in documents {
            self.editor.adopt_document(document);
        }
        self.focus = Focus::Editor;
        self.lsp_documents_changed();
        self.relayout();
        self.ensure_caret_visible();
        self.request_redraw();
    }
}
