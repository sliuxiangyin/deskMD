//! 标题索引：只索引文件名，不读取正文，支持不区分大小写的子串匹配。

use crate::vault::notes::NoteEntry;

#[derive(Debug, Clone, Default)]
pub struct TitleIndex {
    entries: Vec<NoteEntry>,
}

// 增量维护接口供 M2 文件监听使用；v0.1 采用启动时与变更后全量刷新。
#[allow(dead_code)]
impl TitleIndex {
    pub fn new(entries: Vec<NoteEntry>) -> Self {
        Self { entries }
    }

    pub fn replace_all(&mut self, entries: Vec<NoteEntry>) {
        self.entries = entries;
    }

    pub fn add(&mut self, entry: NoteEntry) {
        if !self.entries.iter().any(|e| e.rel_path == entry.rel_path) {
            self.entries.push(entry);
        }
    }

    pub fn remove(&mut self, rel: &str) {
        self.entries.retain(|e| e.rel_path != rel);
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> &[NoteEntry] {
        &self.entries
    }

    /// 按匹配质量稳定排序：精确 > 前缀 > 子串；空查询返回全部。
    pub fn search(&self, query: &str) -> Vec<&NoteEntry> {
        let query = query.trim();
        if query.is_empty() {
            return self.entries.iter().collect();
        }
        let lowered = query.to_lowercase();
        let mut ranked: Vec<(u8, &NoteEntry)> = self
            .entries
            .iter()
            .filter_map(|entry| {
                let title = entry.title.to_lowercase();
                let rank = if title == lowered {
                    0
                } else if title.starts_with(&lowered) {
                    1
                } else if title.contains(&lowered) {
                    2
                } else {
                    return None;
                };
                Some((rank, entry))
            })
            .collect();
        ranked.sort_by_key(|(rank, _)| *rank);
        ranked.into_iter().map(|(_, entry)| entry).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str) -> NoteEntry {
        NoteEntry {
            rel_path: format!("{title}.md"),
            title: title.to_owned(),
        }
    }

    fn index() -> TitleIndex {
        TitleIndex::new(vec![
            entry("Rust 所有权"),
            entry("所有权笔记"),
            entry("rust 入门"),
            entry("周报"),
        ])
    }

    #[test]
    fn search_is_case_insensitive_substring() {
        let index = index();
        let titles: Vec<_> = index
            .search("RUST")
            .iter()
            .map(|e| e.title.as_str())
            .collect();
        // 两者均为前缀匹配（rank 1），稳定排序保持索引中的原始顺序。
        assert_eq!(titles, ["Rust 所有权", "rust 入门"]);
    }

    #[test]
    fn exact_and_prefix_rank_first() {
        let index = index();
        let titles: Vec<_> = index
            .search("所有权")
            .iter()
            .map(|e| e.title.as_str())
            .collect();
        assert_eq!(titles, ["所有权笔记", "Rust 所有权"]);
    }

    #[test]
    fn empty_query_returns_all() {
        assert_eq!(index().search("   ").len(), 4);
    }

    #[test]
    fn add_remove_and_replace() {
        let mut index = index();
        index.add(entry("新笔记"));
        assert_eq!(index.len(), 5);
        index.add(entry("新笔记"));
        assert_eq!(index.len(), 5);
        index.remove("新笔记.md");
        assert_eq!(index.len(), 4);
        index.replace_all(vec![entry("A")]);
        assert_eq!(index.search("").len(), 1);
        assert!(!index.is_empty());
    }
}
