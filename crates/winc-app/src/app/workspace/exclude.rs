//! 排除的条目（`files.exclude`）：按用户配置和各目录的项目配置（`.winc/config.json`）为打开的
//! 各个目录登记规则（见 [`set_exclude`]），规则变化后重新列出文件树、文件表和搜索结果。

use std::collections::HashMap;
use std::sync::mpsc;

use winc_config::project_config_path;
use winc_editor::{DEFAULT_EXCLUDE, rules_for, set_exclude};
use winc_i18n::t;

use super::*;

/// 远端目录项目配置中的一次读取结果：目录和其中的排除规则。
type Read = (PathBuf, Option<Vec<String>>);

/// 远端目录的项目配置中的排除规则，在后台经连接读取。
pub(crate) struct RemoteExclude {
    /// 各目录最近一次读到的规则。
    patterns: HashMap<PathBuf, Vec<String>>,
    /// 读取结果的通道：发送端交给工作线程，接收端由界面线程轮询。
    results: (mpsc::Sender<Read>, mpsc::Receiver<Read>),
}

impl Default for RemoteExclude {
    fn default() -> Self {
        Self {
            patterns: HashMap::new(),
            results: mpsc::channel(),
        }
    }
}

impl App {
    /// 为目录 `root` 登记规则：用户配置的规则（没有时为默认的名单），加上 `root` 的项目配置中的
    /// 规则。无法理解的写法在角落提示；返回规则是否与之前不同。
    ///
    /// 本机的目录就地读取项目配置。远端的目录在后台读取，先按上次读到的规则登记，读到不同的
    /// 内容时再次登记（见 [`Self::poll_remote_exclude`]）。
    pub(in crate::app) fn register_exclude(&mut self, root: &Path) -> bool {
        if winc_backend::is_remote(root) {
            let (sender, root) = (self.remote_exclude.results.0.clone(), root.to_path_buf());
            self.spawn_blocking_then(UserEvent::ProjectExcludeRead, move || {
                let patterns = project_exclude(&root);
                let _ = sender.send((root, patterns));
            });
        }
        self.apply_exclude(root)
    }

    /// 按已知的项目配置为 `root` 登记规则，返回规则是否与之前不同。
    fn apply_exclude(&mut self, root: &Path) -> bool {
        let project = if winc_backend::is_remote(root) {
            self.remote_exclude.patterns.get(root).cloned()
        } else {
            project_exclude(root)
        };
        let patterns = match (&self.config.files_exclude, project) {
            (None, None) => None,
            (user, project) => {
                let default = || DEFAULT_EXCLUDE.iter().map(|p| (*p).to_owned()).collect();
                let mut all: Vec<String> = user.clone().unwrap_or_else(default);
                all.extend(project.unwrap_or_default());
                Some(all)
            }
        };
        let (at, rules) = rules_for(root);
        let before = (at == root).then(|| rules.patterns()).flatten();
        let changed = before != patterns.as_deref();
        let invalid = set_exclude(root, patterns.as_deref());
        if !invalid.is_empty() {
            let patterns = invalid.join(", ");
            self.notify(
                NoticeKind::Warning,
                t!("workspace-exclude-invalid", patterns = patterns),
            );
        }
        changed
    }

    /// 为打开的各个目录重新登记规则；有变化时重新列出文件树、快速打开的文件表和搜索结果。
    pub(in crate::app) fn refresh_exclude(&mut self) {
        let Some(root) = self.editor.root().map(Path::to_path_buf) else {
            return;
        };
        let mut changed = self.register_exclude(&root);
        for folder in self.extra_folders() {
            changed |= self.register_exclude(&folder);
        }
        if changed {
            self.relist_excluded();
        }
    }

    /// 收取后台读到的远端项目配置，规则变化时重新登记并列出。
    pub(in crate::app) fn poll_remote_exclude(&mut self) {
        let mut changed = false;
        while let Ok((root, patterns)) = self.remote_exclude.results.1.try_recv() {
            let known = &mut self.remote_exclude.patterns;
            if known.get(&root) == patterns.as_ref() {
                continue;
            }
            match patterns {
                Some(patterns) => known.insert(root.clone(), patterns),
                None => known.remove(&root),
            };
            changed |= self.apply_exclude(&root);
        }
        if changed {
            self.relist_excluded();
        }
    }

    /// 排除规则变化后重新列出文件树、快速打开的文件表和搜索结果。
    fn relist_excluded(&mut self) {
        self.rescan_tree(|_| {});
        self.picker_invalidate();
        if !self.panels.global.query.text().is_empty() {
            self.global_changed(true);
        }
        if !self.search_dialog.query.text().is_empty() {
            self.search_dialog_changed(true);
        }
    }

    /// 保存了文档 `id` 之后：它是某个打开的目录的项目配置时重新登记规则。
    pub(in crate::app) fn exclude_file_saved(&mut self, id: DocumentId) {
        let Some(path) = self.editor.document(id).and_then(|doc| doc.path.clone()) else {
            return;
        };
        let roots = self.editor.root().map(Path::to_path_buf).into_iter();
        let mut roots = roots.chain(self.extra_folders());
        if roots.any(|root| project_config_path(&root) == path) {
            self.refresh_exclude();
        }
    }
}

/// 返回 `root` 的项目配置中的排除规则；`root` 在远端时须在后台线程调用。
fn project_exclude(root: &Path) -> Option<Vec<String>> {
    Config::load_project(root).and_then(|(config, _)| config.files_exclude)
}
