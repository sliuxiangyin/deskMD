//! 分类树：递归扫描 vault 下的文件夹，并负责新建分类的校验与创建。

use crate::vault::{rel_join, Vault};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryNode {
    /// 相对 vault 的路径，`/` 归一化；根节点为空字符串。
    pub rel: String,
    pub name: String,
    pub children: Vec<CategoryNode>,
}

/// 递归扫描 vault，仅收集文件夹节点；隐藏目录（如 `.git`）不作为分类展示。
pub fn scan_tree(vault: &Vault) -> Result<CategoryNode> {
    let name = vault
        .root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "vault".to_owned());
    let children = walk(&vault.root, "")?;
    Ok(CategoryNode {
        rel: String::new(),
        name,
        children,
    })
}

fn walk(dir: &Path, parent_rel: &str) -> Result<Vec<CategoryNode>> {
    let mut nodes = Vec::new();
    let entries = fs::read_dir(dir).with_context(|| format!("扫描目录失败: {}", dir.display()))?;
    for entry in entries {
        let entry = entry.with_context(|| format!("读取目录项失败: {}", dir.display()))?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let rel = rel_join(parent_rel, &name);
        let children = walk(&entry.path(), &rel)?;
        nodes.push(CategoryNode {
            rel,
            name,
            children,
        });
    }
    nodes.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(nodes)
}

/// 在树中查找相对路径对应的节点。
#[allow(dead_code)] // 供 M2 右键菜单与路径有效性校验使用
pub fn find_node<'a>(node: &'a CategoryNode, rel: &str) -> Option<&'a CategoryNode> {
    if node.rel == rel {
        return Some(node);
    }
    node.children.iter().find_map(|child| find_node(child, rel))
}

/// Windows 文件名合法性校验：非空、无非法字符、非保留设备名。
pub fn validate_category_name(name: &str) -> Result<()> {
    if name.trim().is_empty() {
        bail!("分类名不能为空");
    }
    if name != name.trim() {
        bail!("分类名不能以空格开头或结尾");
    }
    const FORBIDDEN: &[char] = &['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
    if name
        .chars()
        .any(|c| FORBIDDEN.contains(&c) || (c as u32) < 32)
    {
        bail!("分类名包含 Windows 非法字符（\\ / : * ? \" < > |）");
    }
    if name == "." || name == ".." {
        bail!("分类名不能为 . 或 ..");
    }
    const RESERVED: [&str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    if RESERVED.contains(&stem.as_str()) {
        bail!("分类名使用了 Windows 保留名称");
    }
    Ok(())
}

/// 在指定分类下新建子分类，返回新分类的相对路径。
pub fn create_category(vault: &Vault, parent_rel: &str, name: &str) -> Result<String> {
    validate_category_name(name)?;
    let parent = vault.join_rel(parent_rel)?;
    if !parent.is_dir() {
        bail!("父分类不存在: {parent_rel}");
    }
    let target = parent.join(name);
    if target.exists() {
        bail!("同级已存在同名分类: {name}");
    }
    fs::create_dir(&target).with_context(|| format!("创建分类失败: {}", target.display()))?;
    Ok(rel_join(parent_rel, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_vault() -> (tempfile::TempDir, Vault) {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::new(dir.path().to_path_buf());
        (dir, vault)
    }

    #[test]
    fn scan_tree_builds_nested_categories() {
        let (_dir, vault) = make_vault();
        fs::create_dir_all(vault.root.join("学习/Rust")).unwrap();
        fs::create_dir(vault.root.join("工作")).unwrap();
        fs::create_dir(vault.root.join(".git")).unwrap();

        let tree = scan_tree(&vault).unwrap();
        assert_eq!(tree.children.len(), 2);
        // 按名称 UTF-8 字节序："学习"(U+5B66) 在 "工作"(U+5DE5) 之前。
        assert_eq!(tree.children[0].rel, "学习");
        assert_eq!(tree.children[1].rel, "工作");
        assert_eq!(tree.children[0].children[0].rel, "学习/Rust");
        assert!(find_node(&tree, "学习/Rust").is_some());
        assert!(find_node(&tree, ".git").is_none());
    }

    #[test]
    fn validate_rejects_bad_names() {
        for name in [
            "", "  ", "a/b", r"a\b", "a:b", "a*b", "a?b", "a\"b", "a<b", "a>b", "a|b", "CON",
            "com1.txt", ".",
        ] {
            assert!(validate_category_name(name).is_err(), "应拒绝: {name}");
        }
        assert!(validate_category_name("学习笔记").is_ok());
        assert!(validate_category_name("Rust 学习").is_ok());
    }

    #[test]
    fn create_category_rejects_duplicates() {
        let (_dir, vault) = make_vault();
        assert_eq!(create_category(&vault, "", "工作").unwrap(), "工作");
        assert!(create_category(&vault, "", "工作").is_err());
        assert_eq!(
            create_category(&vault, "工作", "周报").unwrap(),
            "工作/周报"
        );
        assert!(vault.root.join("工作/周报").is_dir());
    }
}
