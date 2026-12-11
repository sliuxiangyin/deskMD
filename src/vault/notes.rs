//! 笔记文件的扫描、创建与读写。

use crate::vault::{rel_join, Vault};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteEntry {
    /// 相对 vault 的路径，`/` 归一化，含 `.md` 后缀。
    pub rel_path: String,
    /// 文件名去掉 `.md` 后缀。
    pub title: String,
}

/// 去掉不区分大小写的 `.md` 后缀得到标题。
pub fn note_title(file_name: &str) -> &str {
    let lowered = file_name.to_ascii_lowercase();
    if let Some(pos) = lowered.rfind(".md") {
        if pos + 3 == file_name.len() {
            return &file_name[..pos];
        }
    }
    file_name
}

fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
}

fn read_dir_notes(dir: &Path, dir_rel: &str) -> Result<Vec<NoteEntry>> {
    let mut notes = Vec::new();
    let entries =
        fs::read_dir(dir).with_context(|| format!("读取笔记目录失败: {}", dir.display()))?;
    for entry in entries {
        let entry = entry.with_context(|| format!("读取目录项失败: {}", dir.display()))?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if !is_markdown(Path::new(&name)) {
            continue;
        }
        notes.push(NoteEntry {
            rel_path: rel_join(dir_rel, &name),
            title: note_title(&name).to_owned(),
        });
    }
    notes.sort_by(|a, b| a.title.cmp(&b.title));
    Ok(notes)
}

/// 列出指定分类下当前的 `.md` 文件（非递归）。
#[allow(dead_code)] // 供 M2 分类级文件监听复用；v0.1 统一树直接用全库索引分组。
pub fn list_notes(vault: &Vault, dir_rel: &str) -> Result<Vec<NoteEntry>> {
    let dir = vault.join_rel(dir_rel)?;
    read_dir_notes(&dir, dir_rel)
}

/// 扫描整个 vault 的所有笔记，供标题索引使用。
pub fn scan_all_notes(vault: &Vault) -> Result<Vec<NoteEntry>> {
    fn walk(vault: &Vault, dir_rel: &str, out: &mut Vec<NoteEntry>) -> Result<()> {
        let dir = vault.join_rel(dir_rel)?;
        out.extend(read_dir_notes(&dir, dir_rel)?);
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            walk(vault, &rel_join(dir_rel, &name), out)?;
        }
        Ok(())
    }

    let mut all = Vec::new();
    walk(vault, "", &mut all)?;
    all.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    Ok(all)
}

pub fn read_note(vault: &Vault, rel: &str) -> Result<String> {
    let path = vault.join_rel(rel)?;
    fs::read_to_string(&path).with_context(|| format!("读取笔记失败: {}", path.display()))
}

pub fn write_note(vault: &Vault, rel: &str, content: &str) -> Result<()> {
    let path = vault.join_rel(rel)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("创建笔记父目录失败: {}", parent.display()))?;
    }
    fs::write(&path, content).with_context(|| format!("写入笔记失败: {}", path.display()))
}

pub fn note_exists(vault: &Vault, rel: &str) -> bool {
    vault.join_rel(rel).is_ok_and(|path| path.is_file())
}

/// 在指定分类下创建空笔记，重名时按 `新笔记 2.md`、`新笔记 3.md` 递增。
pub fn create_note(vault: &Vault, dir_rel: &str) -> Result<NoteEntry> {
    const BASE: &str = "新笔记";
    let mut file_name = format!("{BASE}.md");
    let mut index = 2;
    while note_exists(vault, &rel_join(dir_rel, &file_name)) {
        file_name = format!("{BASE} {index}.md");
        index += 1;
    }
    let rel = rel_join(dir_rel, &file_name);
    write_note(vault, &rel, "")?;
    Ok(NoteEntry {
        rel_path: rel,
        title: note_title(&file_name).to_owned(),
    })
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
    fn note_title_strips_extension_case_insensitively() {
        assert_eq!(note_title("所有权.md"), "所有权");
        assert_eq!(note_title("README.MD"), "README");
        assert_eq!(note_title("plain.txt"), "plain.txt");
        assert_eq!(note_title(".md"), "");
    }

    #[test]
    fn list_notes_is_non_recursive_and_filters_extensions() {
        let (_dir, vault) = make_vault();
        fs::create_dir(vault.root.join("子分类")).unwrap();
        fs::write(vault.root.join("乙.md"), "").unwrap();
        fs::write(vault.root.join("甲.md"), "").unwrap();
        fs::write(vault.root.join("notes.txt"), "").unwrap();
        fs::write(vault.root.join("子分类/深层.md"), "").unwrap();

        let notes = list_notes(&vault, "").unwrap();
        assert_eq!(notes.len(), 2);
        // 按标题 UTF-8 字节序稳定排序："乙"(U+4E59) 在 "甲"(U+7532) 之前。
        assert_eq!(notes[0].title, "乙");
        assert_eq!(notes[1].title, "甲");
        assert_eq!(
            list_notes(&vault, "子分类").unwrap()[0].rel_path,
            "子分类/深层.md"
        );
    }

    #[test]
    fn scan_all_notes_is_recursive() {
        let (_dir, vault) = make_vault();
        fs::create_dir_all(vault.root.join("学习/Rust")).unwrap();
        fs::write(vault.root.join("随手记.md"), "").unwrap();
        fs::write(vault.root.join("学习/Rust/所有权.md"), "").unwrap();
        fs::create_dir(vault.root.join(".git")).unwrap();
        fs::write(vault.root.join(".git/内部.md"), "").unwrap();

        let notes = scan_all_notes(&vault).unwrap();
        let paths: Vec<_> = notes.iter().map(|n| n.rel_path.as_str()).collect();
        assert_eq!(paths, ["学习/Rust/所有权.md", "随手记.md"]);
    }

    #[test]
    fn create_note_increments_unique_name() {
        let (_dir, vault) = make_vault();
        let first = create_note(&vault, "").unwrap();
        assert_eq!(first.rel_path, "新笔记.md");
        let second = create_note(&vault, "").unwrap();
        assert_eq!(second.rel_path, "新笔记 2.md");
        let third = create_note(&vault, "").unwrap();
        assert_eq!(third.rel_path, "新笔记 3.md");
    }

    #[test]
    fn write_then_read_roundtrip() {
        let (_dir, vault) = make_vault();
        fs::create_dir(vault.root.join("嵌套")).unwrap();
        write_note(&vault, "嵌套/测试.md", "# 标题\n正文").unwrap();
        assert_eq!(read_note(&vault, "嵌套/测试.md").unwrap(), "# 标题\n正文");
        assert!(note_exists(&vault, "嵌套/测试.md"));
        assert!(vault.join_rel("../../逃逸.md").is_err());
    }
}
