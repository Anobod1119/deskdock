use std::process::Command;

/// 一个钉在任务栏的应用
pub struct PinnedApp {
    pub icon:  String,
    pub label: String,
    /// 可执行文件路径或协议 URL（如 ms-settings:）
    exec:  String,
    /// 可选参数
    args:  Vec<String>,
}

impl PinnedApp {
    pub fn new(icon: &str, label: &str, exec: &str) -> Self {
        Self {
            icon:  icon.to_string(),
            label: label.to_string(),
            exec:  exec.to_string(),
            args:  vec![],
        }
    }

    pub fn with_args(mut self, args: &[&str]) -> Self {
        self.args = args.iter().map(|s| s.to_string()).collect();
        self
    }

    /// 启动程序
    pub fn launch(&self) {
        // ms-settings: / shell: 等协议用 start 命令打开
        if self.exec.contains(':') && !self.exec.starts_with('C') && !self.exec.starts_with('/') {
            let _ = Command::new("cmd")
                .args(["/C", "start", "", &self.exec])
                .spawn();
        } else {
            let _ = Command::new(&self.exec)
                .args(&self.args)
                .spawn();
        }
    }
}

/// 默认钉住的应用列表（根据系统实际路径）
pub fn default_pins() -> Vec<PinnedApp> {
    vec![
        PinnedApp::new("🗂", "文件管理器", "explorer.exe"),
        PinnedApp::new(
            "🌐", "Edge 浏览器",
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        ),
        PinnedApp::new(
            "🌍", "Chrome",
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        ),
        PinnedApp::new(
            "📝", "VS Code",
            r"C:\Users\Wiz_h\AppData\Local\Programs\Microsoft VS Code\Code.exe",
        ),
        PinnedApp::new(
            "🖥", "终端",
            r"C:\Users\Wiz_h\AppData\Local\Microsoft\WindowsApps\wt.exe",
        ),
        PinnedApp::new("⚙", "设置", "ms-settings:"),
        PinnedApp::new("📊", "任务管理器", "taskmgr.exe"),
        PinnedApp::new(
            "🎵", "网易云",
            find_netease().as_deref().unwrap_or("explorer.exe"),
        ),
    ]
    .into_iter()
    .filter(|p| app_exists(&p.exec))
    .collect()
}

fn app_exists(exec: &str) -> bool {
    if exec.contains(':') { return true; }                        // 协议链接
    if std::path::Path::new(exec).is_absolute() {
        return std::path::Path::new(exec).exists();               // 绝对路径
    }
    // 系统 PATH 里查找
    which(exec)
}

fn which(name: &str) -> bool {
    std::env::var("PATH").ok()
        .map(|p| p.split(';')
            .any(|dir| std::path::Path::new(dir).join(name).exists()))
        .unwrap_or(false)
}

fn find_netease() -> Option<String> {
    let candidates = [
        r"C:\Program Files\Netease\CloudMusic\cloudmusic.exe",
        r"C:\Program Files (x86)\Netease\CloudMusic\cloudmusic.exe",
    ];
    candidates.iter()
        .find(|p| std::path::Path::new(p).exists())
        .map(|s| s.to_string())
}
