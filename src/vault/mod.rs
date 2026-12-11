//! Vault：笔记根目录的抽象。分类是真实文件夹，笔记是 `.md` 文件。

pub mod notes;
pub mod tree;

use anyhow::{bail, Context, Result};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Vault {
    pub root: PathBuf,
}

impl Vault {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    #[allow(dead_code)] // 供 vault 重新选择对话框校验使用
    pub fn is_ready(&self) -> bool {
        !self.root.as_os_str().is_empty() && self.root.is_dir()
    }

    /// 将 `/` 归一化的相对路径拼到 vault 根下，拒绝绝对路径与 `..` 穿越。
    pub fn join_rel(&self, rel: &str) -> Result<PathBuf> {
        let normalized = rel.replace('\\', "/");
        let path = Path::new(&normalized);
        for component in path.components() {
            match component {
                Component::Normal(_) | Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    bail!("非法相对路径（禁止绝对路径或 .. 穿越）: {rel}");
                }
            }
        }
        Ok(self.root.join(path))
    }

    /// 将 vault 内的绝对路径转换为 `/` 归一化的相对路径。
    #[allow(dead_code)] // 供 M2 外部拖入文件与右键菜单使用
    pub fn to_rel(&self, absolute: &Path) -> Result<String> {
        let rel = absolute
            .strip_prefix(&self.root)
            .with_context(|| format!("路径不在 vault 内: {}", absolute.display()))?;
        Ok(rel.to_string_lossy().replace('\\', "/"))
    }
}

/// 拼接两段相对路径，统一用 `/` 分隔；空父路径表示 vault 根。
pub fn rel_join(parent: &str, child: &str) -> String {
    if parent.is_empty() {
        child.trim_start_matches('/').to_owned()
    } else {
        format!(
            "{}/{}",
            parent.trim_end_matches('/'),
            child.trim_start_matches('/')
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_rel_accepts_normal_paths() {
        let vault = Vault::new(PathBuf::from(r"C:\vault"));
        assert_eq!(
            vault.join_rel("学习/Rust/所有权.md").unwrap(),
            PathBuf::from(r"C:\vault\学习\Rust\所有权.md")
        );
        assert_eq!(vault.join_rel("").unwrap(), vault.root);
    }

    #[test]
    fn join_rel_rejects_traversal_and_absolute_paths() {
        let vault = Vault::new(PathBuf::from(r"C:\vault"));
        assert!(vault.join_rel("../secret.md").is_err());
        assert!(vault.join_rel("工作/../../secret.md").is_err());
        assert!(vault.join_rel(r"C:\Windows\win.ini").is_err());
        assert!(vault.join_rel("/etc/passwd").is_err());
    }

    #[test]
    fn roundtrip_rel_paths() {
        let vault = Vault::new(PathBuf::from(r"C:\vault"));
        let rel = "学习/Rust/所有权.md";
        let absolute = vault.join_rel(rel).unwrap();
        assert_eq!(vault.to_rel(&absolute).unwrap(), rel);
    }
}
