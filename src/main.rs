// Release 构建使用 Windows GUI 子系统，避免启动时附带命令行窗口；
// Debug 构建保留控制台，便于查看 tracing 日志输出。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod git;
mod platform;
mod search;
mod state;
mod ui;
mod vault;

use app::DeskMDApp;
use config::Config;
use git::GitOutcome;
use platform::hotkey::HotKeyGuard;
use platform::tray::TrayGuard;
use platform::PlatformEvent;
use search::TitleIndex;
use state::WindowEvent;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;
use tracing_subscriber::EnvFilter;
use vault::notes;
use vault::tree;
use vault::Vault;

fn main() -> eframe::Result<()> {
    init_tracing();

    let mut config = Config::load();
    let vault = ensure_vault(&mut config);
    let vault = Vault::new(vault);

    let tree = tree::scan_tree(&vault).unwrap_or_else(|error| {
        tracing::error!(%error, "首次扫描分类树失败");
        tree::CategoryNode {
            rel: String::new(),
            name: "vault".to_owned(),
            children: Vec::new(),
        }
    });
    let notes = notes::scan_all_notes(&vault).unwrap_or_else(|error| {
        tracing::error!(%error, "首次扫描标题索引失败");
        Vec::new()
    });
    let index = TitleIndex::new(notes);

    let (platform_tx, platform_rx): (Sender<PlatformEvent>, Receiver<PlatformEvent>) = channel();
    let (window_tx, window_rx): (Sender<WindowEvent>, Receiver<WindowEvent>) = channel();
    // Git 命令在后台线程执行，结果通过独立通道回主线程。
    let (git_tx, git_rx): (Sender<GitOutcome>, Receiver<GitOutcome>) = channel();
    let platform_tx_for_app = platform_tx.clone();

    // 托盘与热键守卫必须持有到进程结束，否则会被提前 Drop。
    let _tray = match TrayGuard::new(platform_tx) {
        Ok(tray) => Some(tray),
        Err(error) => {
            tracing::warn!(%error, "托盘初始化失败，程序继续运行");
            None
        }
    };
    let _hotkey = match HotKeyGuard::register_default() {
        Ok(guard) => Some(guard),
        Err(error) => {
            tracing::warn!(%error, "全局热键初始化失败，程序继续运行");
            None
        }
    };

    let viewport = ui::note_window::panel_viewport(&config);
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "DeskMD",
        options,
        Box::new(move |cc| {
            // 应用 Mac 风格浅色主题（强制 Light，不跟随系统深色）。
            ui::theme::apply(&cc.egui_ctx);

            // 后台以低频请求重绘，保证小面板隐藏时仍能泵入托盘/热键事件。
            let repaint_ctx = cc.egui_ctx.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_millis(200));
                repaint_ctx.request_repaint();
            });

            let app = DeskMDApp::new(app::AppInit {
                config,
                vault,
                tree,
                title_index: index,
                platform_rx,
                platform_tx: platform_tx_for_app,
                window_rx,
                window_tx,
                git_rx,
                git_tx,
            });
            Ok(Box::new(app) as Box<dyn eframe::App>)
        }),
    )
}

fn init_tracing() {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,deskmd=debug"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}

/// 确保有一个可用的 vault 目录；配置为空或路径失效时弹窗选择。
fn ensure_vault(config: &mut Config) -> std::path::PathBuf {
    if !config.vault_path.as_os_str().is_empty() && config.vault_path.is_dir() {
        return config.vault_path.clone();
    }

    let picked = rfd::FileDialog::new()
        .set_title("选择 DeskMD 笔记文件夹（vault）")
        .pick_folder();

    let path = match picked {
        Some(path) => path,
        None => {
            let fallback = default_vault_path();
            if let Err(error) = std::fs::create_dir_all(&fallback) {
                tracing::error!(%error, "创建默认 vault 失败");
            }
            fallback
        }
    };
    config.vault_path = path.clone();

    // 选中后立即落盘，避免下次启动重复弹窗。
    if let Err(error) = config.save() {
        tracing::warn!(%error, "保存 vault 路径失败");
    }
    path
}

fn default_vault_path() -> std::path::PathBuf {
    directories::BaseDirs::new()
        .map(|dirs| dirs.home_dir().join("DeskMD"))
        .unwrap_or_else(|| std::path::PathBuf::from("DeskMD"))
}
