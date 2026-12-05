<p align="center">
  <img src="src/assets/coolapk-logo-rounded.png" width="96" alt="酷安 Logo">
</p>

<h1 align="center">酷安 Windows 版</h1>

<p align="center">专为 Windows 打造的酷安第三方客户端，基于 Tauri 2、Vue 3 和 Rust。</p>

<p align="center">
  <a href="https://github.com/Nyamuchin/coolapk-forWin/actions/workflows/build.yml"><img src="https://github.com/Nyamuchin/coolapk-forWin/actions/workflows/build.yml/badge.svg" alt="构建状态"></a>
  <a href="https://github.com/Nyamuchin/coolapk-forWin/releases"><img src="https://img.shields.io/github/v/release/Nyamuchin/coolapk-forWin?color=41b883" alt="最新版本"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-green.svg" alt="MIT 许可证"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011-0078D4?logo=windows11" alt="Windows 10 / 11">
  <img src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri" alt="Tauri 2">
</p>

> [!IMPORTANT]
> 本项目是社区维护的非官方客户端，与酷安官方及深圳酷安网络科技有限公司无隶属、授权或合作关系。酷安名称、Logo 和相关商标归其权利人所有。

本项目基于 [coolapk-desktop](https://github.com/coolapk-desktop/coolapk-desktop)（MIT）的跨平台版本演进而来，只服务 Windows，并围绕 Windows 的系统能力重做了窗口外壳与集成层。

## 📥 下载与安装

安装包从 [👉 GitHub Releases](https://github.com/Nyamuchin/coolapk-forWin/releases) 获取。

| 文件 | 说明 |
| :--- | :--- |
| `酷安_x.y.z_x64-setup.exe` | NSIS 安装包，当前用户级安装，无需管理员权限 |

要求 Windows 10 19041 及以上（Windows 11 获得完整 Mica 材质与圆角）。系统需自带 Microsoft Edge WebView2 运行时（Windows 11 默认包含）。

## ✨ 相比上游的 Windows 化改造

### 窗口外壳

- **Mica 材质**：Windows 11 上用 `DwmSetWindowAttribute` 开启 Mica Alt 背景，WebView 底色置透明让材质透出，深色/浅色主题切换时重新施加。
- **48px 自定义标题栏**：对齐 Fluent 应用的标题栏高度，最小化/最大化/关闭按钮由前端自绘并与主题联动。
- **Snap Layouts**：无边框窗口没有系统按钮，通过 `WM_NCHITTEST` 子类化把自绘最大化按钮的区域改判为 `HTMAXBUTTON`，鼠标悬停即可弹出 Windows 11 的贴靠布局面板（含高 DPI 换算）。
- **窗口几何持久化**：记住大小、位置与最大化状态，最小尺寸 800×600。

### 任务栏与通知

- **未读角标**：用 GDI 现画「红色圆底 + 白色数字」图标，通过 `SetOverlayIcon` 挂到任务栏，超过 99 显示 `99+`。
- **任务栏进度条**：`ITaskbarList3::SetProgressValue`，下载等长任务可在任务栏图标下看到进度。
- **缩略图工具栏**：鼠标悬停任务栏图标时提供「刷新 / 搜索 / 发动态」三个按钮。
- **跳转列表（JumpList）**：右键任务栏图标可直接进入发动态、搜索、消息、收藏（需以 MSIX 打包运行，未打包时系统拒绝写入）。
- **原生通知**：走 `ToastNotificationManager`，带应用图标与 AUMID，点击可回到应用。

### 桌面交互

- **托盘菜单**：发动态、搜索、通知、私信、收藏、显示主窗口、退出；左键单击还原窗口。
- **单实例**：重复启动会把已有窗口拉到前台，不新开进程。
- **深链**：注册 `coolapk://` 与 `coolmarket://` 两个协议，外部链接可直接唤起并跳转到对应动态、话题或用户。
- **开机自启**：写入 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`，设置页可开关。

### 安全与数据

- **凭据加密**：账号 Cookie 用 Windows DPAPI（`CryptProtectData`）加密落盘，密钥由系统按当前用户托管，换用户或换机器即失效；旧版本的明文账户库在首次启动时自动原地升级为密文。
- **数据迁移**：应用标识从 `com.coolapk.desktop` 改为 `com.coolapk.windows` 后，首次启动自动从旧目录迁移登录态、设置、收藏索引与草稿，不覆盖已有文件。
- **无遥测**：不内置统计 SDK，不向第三方字体或图标 CDN 发请求。

### 界面

- **Fluent 设计令牌**：字体阶梯、圆角（4/8/9999）、阴影、强调色全部收敛到令牌，深色模式下颜色跟随主题而不是写死。
- **ShyHeader 收缩吸顶头**：个人主页、话题页、通知页的大标题随滚动淡出，栏目条吸顶并切换为玻璃底。
- **可读宽度上限**：动态流单列 1080px、详情分栏 1400px，2560 宽窗口下也不会出现超长行。
- **断点对齐 UWP**：导航 1008px 展开/折叠，详情双栏 804px（长文 876px），左栏 420/520px，可拖动分隔条。

## 📸 界面预览

![首页](docs/screenshots/首页.png)

## 🧱 功能

- **首页信息流**：推荐、热榜、快讯、酷图、二手、数码、评测等频道
- **动态浏览**：图文详情、评论楼中楼、热门爆评、点赞、收藏、转发
- **浏览历史**：时间轴轨迹，支持动态、用户、话题与应用分类筛选
- **关注与粉丝**：双列响应式布局，支持全量自动翻页
- **搜索直达**：应用、游戏、用户、话题与动态帖子
- **收藏管理**：云端收藏与收藏单合集
- **广场中心**：话题广场、评测区、应用中心与游戏中心
- **私信聊天**：文字与图片消息，多账号快速切换
- **账号能力**：官方授权登录或 Cookie 导入（见 [Cookie 指南](docs/cookie-guide.md)），多账户本地保存与切换

部分功能依赖酷安服务端接口，可能因官方调整、账号权限或风控策略临时失效。

## 🔐 隐私与网络访问

- 不内置个人 Cookie、账号 Token、统计 SDK 或遥测服务。
- 登录凭据由用户导入，用 DPAPI 加密后存于 `%APPDATA%\com.coolapk.windows`。
- 客户端标识在每次启动时临时生成，不使用开发者或用户的固定设备指纹。
- 应用直接访问 `api.coolapk.com`、酷安图片/静态资源域名；不向第三方字体或图标 CDN 发起请求。
- 游客首次使用时会向数盟 `auni.telecome.cn` 请求 DUID，仅发送合成设备标识，不发送酷安 Cookie 或真实硬件标识。
- 诊断日志默认保存在本机，可在「设置 → 诊断日志」检查后自行决定是否导出。**请勿在 Issue 或截图中提交真实 Cookie、私信和其他个人数据。**

详见 [SECURITY.md](SECURITY.md)。

### 动图或实况照片无法播放

如果帖子能正常打开但动图加载失败，请检查防火墙或安全软件是否拦截了 Microsoft Edge WebView2 运行时（`msedgewebview2.exe`）访问酷安媒体服务器的出站连接。参见[微软 WebView2 网络与安全说明](https://learn.microsoft.com/en-us/deployedge/webview2-security-tools)。

## 🛠 开发环境

- Node.js 22 或更高版本
- Rust stable（`x86_64-pc-windows-msvc`）
- Visual Studio Build Tools（MSVC 与 Windows SDK）

```powershell
git clone https://github.com/Nyamuchin/coolapk-forWin.git
cd coolapk-forWin
npm ci
npm run tauri dev
```

### 构建安装包

```powershell
npm run tauri build -- --bundles nsis
```

产物在 `src-tauri/target/release/bundle/nsis/`。首次构建需要下载 NSIS 工具链，若网络受限，先设置代理再执行：

```powershell
$env:HTTPS_PROXY = "http://127.0.0.1:7890"
$env:HTTP_PROXY  = "http://127.0.0.1:7890"
```

### 常用检查

```powershell
npm run typecheck
npm test
npm run build
cd src-tauri
cargo check
cargo test --lib
```

> Rust 测试需要设置 `$env:COOLAPK_RUST_TEST_MANIFEST = "1"`，否则测试程序会因缺少 Common Controls v6 清单而无法启动。

### 版本号

版本号由脚本统一同步，不要手工修改：

```powershell
npm run version:set -- 1.0.1
```

会同步 `package.json`、`package-lock.json`、`src/constants/version.ts`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock`，以及 `crates/coolapk-core` 的两个版本文件。

## 📁 项目结构

```text
crates/coolapk-core/         酷安接口层（零 Tauri 依赖，可被其他前端复用）
  src/client.rs              323 个 API 方法
  src/auth.rs                Token V3 兼容签名
  src/credential_store.rs    DPAPI 凭据加密
  src/shuzilm.rs             数盟 DUID 协议
src/                        Vue 3 / TypeScript 前端
  src/api/coolapk.ts         Tauri 命令调用封装
  src/styles/tokens.css      Fluent 设计令牌
  src/utils/layoutBreakpoints.ts  UWP 对齐的布局断点
src-tauri/                  Rust / Tauri 外壳
  src/windows_appearance.rs  Mica、标题栏主题、Snap Layouts 命中区
  src/windows_taskbar.rs     角标、进度条、缩略图工具栏、JumpList
  src/data_migration.rs      旧包名数据迁移
  src/windows_tile.rs        开始菜单动态磁贴
docs/                       接口与使用文档
```

## 🚀 自动发布

推送 `v*` 标签会触发 GitHub Actions 在 Windows 上构建 NSIS 安装包并创建 Release。

## 🤝 贡献

欢迎提交 Issue 和 Pull Request。提交前请运行 `npm run typecheck`、`npm test` 与 `cargo test --lib`，并确保测试数据不含真实账号、Cookie、设备标识或私信内容。

## 📄 许可证

代码采用 [MIT 许可证](LICENSE)。第三方品牌、Logo、表情及服务端内容不包含在 MIT 授权范围内，详见[第三方声明](NOTICE.md)。
