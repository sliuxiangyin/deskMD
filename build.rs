//! 构建脚本：把 `assets/icon/deskmd.rc` 里的应用图标编进可执行文件资源段。
//! 没有这一步，exe 在资源管理器 / 任务栏里会是默认的空白图标。

fn main() {
    println!("cargo:rerun-if-changed=assets/icon/deskmd.rc");
    println!("cargo:rerun-if-changed=assets/icon/deskmd.ico");
    // 返回编译结果，失败会在 log 里体现；这里不中断构建。
    let _ = embed_resource::compile("assets/icon/deskmd.rc", embed_resource::NONE);
}
