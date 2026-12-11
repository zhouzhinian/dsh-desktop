# DeepSeek Harness Desktop for Linux (Rust + WebKitGTK)

把 **官方 DeepSeek Harness Web UI 原样** 运行在原生 Linux 桌面窗口里的客户端。

它不是用 GPUI 重画聊天界面，也不是 Electron：外壳是 Rust，内容是 WebKitGTK 加载的官方 DSH Web UI。因此官方侧栏、插件市场、设置、终端、文件预览、上传/拖拽、输入法和主题都能直接使用。

## 架构

```text
┌───────────────────────────────┐
│ dsh-desktop (Rust)            │
│  ├─ 无边框 + 自动隐藏标题栏   │
│  └─ WebKitGTK 4.1 WebView     │
└──────────────┬────────────────┘
               │ 加载带 token 的 loopback URL
┌──────────────▼────────────────┐
│ dsh web (官方 Web 服务)       │
│  Agent / Tools / Session      │
│  Plugins / Terminal / UI      │
└───────────────────────────────┘
```

启动时 Rust 会：

1. 找到 `dsh`（PATH 或 npx 缓存，可用 `DSH_DESKTOP_DSH` 指定）
2. 启动 `dsh web --host 127.0.0.1 --port 3180 --no-open`
3. 从输出中解析带一次性 token 的 URL
4. 用 WebKit 加载官方 UI
5. 窗口关闭时结束 `dsh web` 子进程

固定 3180 端口是为了让官方 UI 的 localStorage（主题、设置、登录态）在多次启动间保持。端口被占用时会自动回退到随机端口；可用 `DSH_WEB_PORT` 指定。

## 功能

- **完整官方 Web UI**：不是复刻，是官方前端本体
- 插件市场 / 插件配置、自动化任务、设置、关于
- 会话、工具调用、审批、提问、终端、文件预览
- 官方主题（浅色/深色）和字体设置
- WebKit 原生输入法（fcitx5 / ibus）
- 文件上传、拖拽文件到页面
- 外部链接用系统浏览器打开
- Rust 侧只负责窗口、生命周期和本地服务启动

## 环境要求

运行时：

- Linux（Wayland 或 X11）
- `webkit2gtk4.1`、`gtk3`（Fedora 通常已安装）
- Node.js 20+ 和可用的 `dsh` CLI（npx 方式也可以）

构建时（Fedora）：

```bash
sudo dnf install webkit2gtk4.1-devel gtk3-devel pkgconf-pkg-config \
  gcc gcc-c++ clang cmake nodejs
```

Rust 使用 stable。

## Fedora 安装包

Release 页面提供 Fedora 45 的 RPM：

```bash
sudo dnf install ./dsh-desktop-0.1.2-1.fc45.x86_64.rpm
```

RPM 会安装 `/usr/bin/dsh-desktop`、桌面菜单项和图标；运行时仍需要本机已安装 `dsh`（npm/npx 方式）。

## 构建

```bash
cargo build --release
./install.sh
```

构建 RPM（需要 `rpm-build` 和 `patchelf`）：

```bash
sudo dnf install rpm-build patchelf
./packaging/build-rpm.sh
```

或者直接运行：

```bash
./target/release/dsh-desktop
```

## 配置

| 环境变量 | 默认值 | 说明 |
| --- | --- | --- |
| `DSH_DESKTOP_DSH` | 自动查找 | `dsh` 或 `@deepseek-ai/dsh/lib/bin.js` 路径 |
| `DSH_DESKTOP_NODE` | `node` | 运行 `.js` 入口时使用的 Node |
| `DSH_DESKTOP_CWD` | 当前目录 | 传给 dsh web 的工作目录 |
| `DSH_WEB_PORT` | `3180` | 本地 Web 服务端口 |
| `DSH_HOME` | `~/.dsh` | DSH profile、凭据、会话目录 |
| `DSH_WEBKIT_INSPECTOR` | 未设置 | 设置后开启 WebKit Inspector |

## 与官方 Electron Desktop 的差异

官方 Desktop 的 Electron preload 提供了一些原生桥接（自动更新、托盘、原生菜单、`__DSH_HOST_PATHS__` 路径能力等）。这个版本用 WebKit 运行同一套官方 Web UI，核心界面和功能完整，但没有 Electron 专属桥接，也不包含自动更新器。窗口默认无标题栏，官方 Web UI 直接铺满整个窗口；把鼠标移到窗口最顶部会滑出自动隐藏的标题栏（含最小化/最大化/关闭和拖动区域），移开即隐藏。

## 为什么不是 GPUI

GPUI 不能加载 HTML/React。要在 GPUI 里显示官方 Web UI，必须内嵌 Chromium/WebKit 做离屏渲染，代价和风险都远高于直接用 WebKitGTK。因此这个版本使用 WebKitGTK；之前手写的 GPUI 版本已删除。

## License

MIT。图标和官方 Web UI 的版权归 DeepSeek 所有；本项目不重新分发官方前端，只启动本机已安装的 DSH。
