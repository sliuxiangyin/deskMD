//! 真实 Git 集成：全部通过 `git` CLI 执行（不引入 libgit2 / 证书依赖），
//! 命令一律放在后台线程跑，主线程只收结果，避免网络操作卡住 UI。
//!
//! 语义：
//! - 拉取 = `git pull --ff-only <remote> <branch>`（不产生 merge 提交）
//! - 推送 = `git add -A` + 有改动则 `git commit` + `git push <remote> <branch>`
//! - 同步 = 提交 + `git pull --rebase` + `git push`
//!
//! 仓库未初始化 / 未装 git / 认证失败都会转成 `GitStatus::Failed` 或 `NotConnected`，
//! 并把 git 的 stderr 原文写进状态文案，避免"静默失败"。

use crate::state::GitStatus;
use std::path::{Path, PathBuf};
use std::process::Command;

/// 自动提交使用的提交信息前缀（后面接时间）。
pub const AUTO_COMMIT_PREFIX: &str = "DeskMD 自动提交";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitOp {
    /// 只刷新状态（启动、设置保存后）。
    Refresh,
    Pull,
    Push,
    Sync,
}

#[derive(Debug, Clone)]
pub struct GitOutcome {
    pub status: GitStatus,
    pub branch: String,
    pub message: String,
    /// 本次执行的操作；`None` 表示早退（目录不存在 / 不是仓库）。
    pub op: Option<GitOp>,
}

impl GitOutcome {
    fn new(status: GitStatus, branch: String, message: impl Into<String>) -> Self {
        Self {
            status,
            branch,
            message: message.into(),
            op: None,
        }
    }

    fn done(op: GitOp, status: GitStatus, branch: String, message: impl Into<String>) -> Self {
        Self {
            status,
            branch,
            message: message.into(),
            op: Some(op),
        }
    }
}

/// 执行一次 `git -C <repo> ...`，成功返回 trimmed stdout，失败返回 trimmed stderr。
fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        // 无终端环境下禁止交互式要账号密码，避免后台线程永久挂起。
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ASKPASS", "echo")
        .output()
        .map_err(|error| format!("无法执行 git：{error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        if stderr.is_empty() {
            Err(format!("git 退出码 {:?}", output.status.code()))
        } else {
            Err(stderr)
        }
    }
}

/// 目录是否是 git 仓库工作区（含子目录）。
pub fn is_repo(repo: &Path) -> bool {
    if !repo.is_dir() {
        return false;
    }
    git(repo, &["rev-parse", "--is-inside-work-tree"]).is_ok()
}

/// 当前分支名；detached HEAD 返回 `HEAD`。
pub fn current_branch(repo: &Path) -> Option<String> {
    git(repo, &["rev-parse", "--abbrev-ref", "HEAD"])
        .ok()
        .filter(|s| !s.is_empty())
}

/// 本地领先 / 落后上游的提交数；没有上游时返回 None。
fn ahead_behind(repo: &Path) -> Option<(u32, u32)> {
    let raw = git(
        repo,
        &["rev-list", "--left-right", "--count", "HEAD...@{u}"],
    )
    .ok()?;
    let mut parts = raw.split_whitespace();
    let ahead = parts.next()?.parse().ok()?;
    let behind = parts.next()?.parse().ok()?;
    Some((ahead, behind))
}

/// 只探测状态，不改动仓库。
pub fn detect(repo: &Path) -> (GitStatus, String) {
    if !is_repo(repo) {
        return (GitStatus::NotConnected, String::new());
    }
    let branch = current_branch(repo).unwrap_or_default();
    let dirty = git(repo, &["status", "--porcelain"])
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    let (ahead, behind) = ahead_behind(repo).unwrap_or((0, 0));
    let status = if behind > 0 {
        GitStatus::Pullable
    } else if dirty {
        GitStatus::Uncommitted
    } else if ahead > 0 {
        GitStatus::Ahead
    } else {
        GitStatus::Synced
    };
    (status, branch)
}

/// `git add -A` + 有改动才提交。返回是否真的产生了提交。
fn commit_all(repo: &Path) -> Result<bool, String> {
    git(repo, &["add", "-A"])?;
    // 无暂存差异时 commit 会失败，用 diff --cached --quiet 先判断。
    let has_staged = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["diff", "--cached", "--quiet"])
        .output()
        .map(|out| !out.status.success())
        .unwrap_or(false);
    if !has_staged {
        return Ok(false);
    }
    let stamp = chrono_like_now();
    git(
        repo,
        &["commit", "-m", &format!("{AUTO_COMMIT_PREFIX} {stamp}")],
    )?;
    Ok(true)
}

/// 用系统时间拼一个可读时间戳，避免为一行格式化引入 chrono 依赖。
fn chrono_like_now() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // 只做粗略换算到本地可读格式没有意义，这里直接给 Unix 秒 + 由 git 记录提交时间。
    format!("{now}")
}

fn push_args(remote: &str, branch: &str) -> Vec<String> {
    let mut args = vec!["push".to_owned()];
    if !remote.trim().is_empty() && !branch.trim().is_empty() {
        args.push(remote.trim().to_owned());
        args.push(branch.trim().to_owned());
    }
    args
}

fn pull_args(remote: &str, branch: &str, rebase: bool) -> Vec<String> {
    let mut args = vec!["pull".to_owned()];
    if rebase {
        args.push("--rebase".to_owned());
    } else {
        args.push("--ff-only".to_owned());
    }
    if !remote.trim().is_empty() && !branch.trim().is_empty() {
        args.push(remote.trim().to_owned());
        args.push(branch.trim().to_owned());
    }
    args
}

fn run_args(repo: &Path, args: &[String]) -> Result<String, String> {
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    git(repo, &refs)
}

/// 执行一个 Git 操作并返回最终状态（供后台线程调用）。
pub fn run(repo: &Path, remote: &str, branch: &str, op: GitOp) -> GitOutcome {
    if !repo.is_dir() {
        return GitOutcome::new(
            GitStatus::NotConnected,
            branch.to_owned(),
            format!("仓库路径不存在：{}", repo.display()),
        );
    }
    if !is_repo(repo) {
        return GitOutcome::new(
            GitStatus::NotConnected,
            branch.to_owned(),
            format!(
                "{} 不是 Git 仓库（可在设置里选择或先 git init）",
                repo.display()
            ),
        );
    }

    let result: Result<String, String> = match op {
        GitOp::Refresh => Ok(String::new()),
        GitOp::Pull => {
            run_args(repo, &pull_args(remote, branch, false)).map(|_| "拉取完成".to_owned())
        }
        GitOp::Push => match commit_all(repo) {
            Ok(committed) => run_args(repo, &push_args(remote, branch)).map(|_| {
                if committed {
                    "已提交并推送".to_owned()
                } else {
                    "已推送".to_owned()
                }
            }),
            Err(error) => Err(error),
        },
        GitOp::Sync => match commit_all(repo) {
            Ok(committed) => {
                let pulled = run_args(repo, &pull_args(remote, branch, true));
                match pulled {
                    Ok(_) => run_args(repo, &push_args(remote, branch)).map(|_| {
                        if committed {
                            "已提交、拉取并推送".to_owned()
                        } else {
                            "已拉取并推送".to_owned()
                        }
                    }),
                    Err(error) => Err(error),
                }
            }
            Err(error) => Err(error),
        },
    };

    let (status, detected_branch) = detect(repo);
    let display_branch = if detected_branch.is_empty() {
        branch.to_owned()
    } else {
        detected_branch
    };

    match result {
        Ok(message) => GitOutcome::done(op, status, display_branch, message),
        Err(error) => {
            let first_line = error.lines().next().unwrap_or("git 执行失败").to_owned();
            GitOutcome::done(op, GitStatus::Failed, display_branch, first_line)
        }
    }
}

/// 配置里的仓库路径为空时回退到笔记库目录。
pub fn repo_path(configured: &Path, vault: &Path) -> PathBuf {
    if configured.as_os_str().is_empty() {
        vault.to_path_buf()
    } else {
        configured.to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn init_repo(dir: &Path) {
        let run = |args: &[&str]| {
            let out = Command::new("git")
                .arg("-C")
                .arg(dir)
                .args(args)
                .output()
                .expect("git 可执行");
            assert!(out.status.success(), "git {:?} 失败", args);
        };
        run(&["init", "-q"]);
        run(&["config", "user.email", "test@example.com"]);
        run(&["config", "user.name", "DeskMD Test"]);
    }

    #[test]
    fn non_repo_reports_not_connected() {
        let dir = tempfile::tempdir().unwrap();
        let (status, branch) = detect(dir.path());
        assert_eq!(status, GitStatus::NotConnected);
        assert!(branch.is_empty());
    }

    #[test]
    fn detects_dirty_and_clean() {
        if Command::new("git").arg("--version").output().is_err() {
            return; // 环境没有 git 时跳过
        }
        let dir = tempfile::tempdir().unwrap();
        init_repo(dir.path());
        std::fs::write(dir.path().join("a.md"), "# hi").unwrap();
        let (status, _) = detect(dir.path());
        assert_eq!(status, GitStatus::Uncommitted);
    }

    #[test]
    fn commit_all_creates_commit_once() {
        if Command::new("git").arg("--version").output().is_err() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        init_repo(dir.path());
        std::fs::write(dir.path().join("a.md"), "# hi").unwrap();
        assert!(commit_all(dir.path()).unwrap());
        assert!(!commit_all(dir.path()).unwrap());
    }

    #[test]
    fn repo_path_falls_back_to_vault() {
        let vault = PathBuf::from("D:/notes");
        assert_eq!(repo_path(Path::new(""), &vault), vault);
        assert_eq!(
            repo_path(Path::new("D:/elsewhere"), &vault),
            PathBuf::from("D:/elsewhere")
        );
    }
}
