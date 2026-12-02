//! 一个文件的并排差异：两个版本之间，或某个版本与工作区之间；以及读取各版本文字的公共部分。
//!
//! 这些函数运行 `git` 或读取磁盘，都在后台线程调用。

use super::*;

/// 读取文件 `path` 在版本 `rev` 中的文字；该版本中没有这个文件时为 `None`。
///
/// 读取失败、超过 [`LARGE_FILE`] 或是二进制内容时返回说明原因的文字，`name` 为其中的文件名。
/// 运行 `git`，应在后台线程调用。
pub(in crate::app) fn revision_text(
    git: &Git,
    (root, rev, path): (&Path, &str, &Path),
    name: &str,
    cancel: &Cancel,
) -> Result<Option<String>, String> {
    let bytes = git
        .content_at(root, rev, path, cancel)
        .map_err(|e| t!("git-read-file-failed", name = name, error = e))?;
    bytes.map(|b| checked_text(&b, name)).transpose()
}

/// 读取工作区中的文件 `path` 的文字；限制同 [`revision_text`]。读取磁盘，应在后台线程调用。
pub(in crate::app) fn worktree_text(path: &Path, name: &str) -> Result<String, String> {
    let bytes = winc_backend::fs::read(path)
        .map_err(|e| t!("git-read-file-failed", name = name, error = e.to_string()))?;
    checked_text(&bytes, name)
}

/// 把文件内容 `bytes` 解码为文字；超过 [`LARGE_FILE`] 或是二进制内容时返回说明原因的文字。
fn checked_text(bytes: &[u8], name: &str) -> Result<String, String> {
    if bytes.len() as u64 > LARGE_FILE {
        return Err(t!("git-diff-too-large", name = name));
    }
    if looks_binary(bytes) {
        return Err(t!("git-diff-binary", name = name));
    }
    Ok(decode_unknown(bytes).0)
}

/// 在后台准备一个文件在两个版本之间的差异。
///
/// 左侧为 `old` 中的版本（重命名的文件取旧路径；`None` 表示根提交之前，内容为空），
/// 右侧为 `new` 中的版本。
pub(in crate::app) fn commit_diff(
    git: &Git,
    root: &Path,
    old_rev: Option<&str>,
    new_rev: &str,
    file: &CommitFile,
) -> Result<DiffView, String> {
    let name = winc_editor::display_name(&file.path).into_owned();
    let cancel = Cancel::default();
    let read = |rev: &str, path: &Path| revision_text(git, (root, rev, path), &name, &cancel);
    let old_path: PathBuf = file.from.clone().unwrap_or_else(|| file.path.clone());
    let old = match old_rev {
        Some(rev) => read(rev, &old_path)?,
        None => None,
    };
    let new = read(new_rev, &file.path)?;
    let language = winc_syntax::detect(&name);
    let side_title = |oid: Option<&str>, present: bool| match (oid, present) {
        (Some(oid), true) => short(oid).to_owned(),
        (Some(oid), false) => t!("git-diff-side-commit-missing", commit = short(oid)),
        (None, _) => t!("git-diff-side-before-root").to_owned(),
    };
    let blame = |rev: &str, path: &Path| BlameSource {
        root: root.to_path_buf(),
        path: path.to_path_buf(),
        rev: Some(rev.to_owned()),
    };
    let mut old_side = DiffSide::new(
        side_title(old_rev, old.is_some()),
        old.as_deref().unwrap_or(""),
        None,
        language,
    )
    .with_missing(old_rev.is_some() && old.is_none());
    if let Some(rev) = old_rev {
        old_side = old_side.with_blame(blame(rev, &old_path));
    }
    let mut view = DiffView::new(
        old_side,
        DiffSide::new(
            side_title(Some(new_rev), new.is_some()),
            new.as_deref().unwrap_or(""),
            None,
            language,
        )
        .with_missing(new.is_none())
        .with_blame(blame(new_rev, &file.path)),
    );
    view.snapshot_path = Some(file.path.clone());
    Ok(view)
}

/// 文件 `path` 在版本 `rev` 里与工作区里的并排差异：左边是该版本，右边是磁盘上的内容。
pub(super) fn local_diff(
    git: &Git,
    root: &Path,
    rev: &str,
    path: &Path,
) -> Result<DiffView, String> {
    let name = winc_editor::display_name(path).into_owned();
    let old = revision_text(git, (root, rev, path), &name, &Cancel::default())?;
    let new = worktree_text(path, &name)?;
    let language = winc_syntax::detect(&name);
    let old_title = match old {
        Some(_) => short(rev).to_owned(),
        None => t!("git-diff-side-commit-missing", commit = short(rev)),
    };
    let blame = |rev: Option<&str>| BlameSource {
        root: root.to_path_buf(),
        path: path.to_path_buf(),
        rev: rev.map(str::to_owned),
    };
    let mut view = DiffView::new(
        DiffSide::new(old_title, old.as_deref().unwrap_or(""), None, language)
            .with_missing(old.is_none())
            .with_blame(blame(Some(rev))),
        DiffSide::new(t!("git-diff-side-worktree"), &new, None, language).with_blame(blame(None)),
    );
    view.snapshot_path = Some(path.to_path_buf());
    Ok(view)
}
