# OFFWORK 悬浮窗对比原型

本原型单独运行，不读取或覆盖日常版的设置，不启动托盘、提醒或自动启动服务。对比页需要 Windows x64 和 Microsoft Edge WebView2 Runtime。

双击 EXE，先看左侧现版与右侧原生效果。可以切换上班中、最后半小时、加班、休息日和深浅背景。时间为模拟值，每秒更新。左侧使用现有 Vue 组件，右侧显示原生 Direct2D 和 DirectWrite 生成的像素。两列使用同一组鸡哥图片。

点击底部「极简时钟」或「静态鸡哥」后，对比页会退出，新进程仅显示一个置顶的原生悬浮窗。按住左键拖动，鼠标移入后点右侧 × 退出试用，也可在窗口获得焦点时按 Esc。再次双击 EXE 可返回对比页。试用不会影响日常提醒，原型不提供动画、气泡、装扮、探头或小游戏。

## 构建与复测

从仓库根目录运行 `npm.cmd run build:native-preview`，产物为 `src-tauri/target/release/examples/native_preview.exe`。构建仅启用可选的 `native-preview` 功能，日常版无需启用。对比页构建后可运行 `cargo test --locked --manifest-path src-tauri/Cargo.toml --features native-preview --example native_preview`。

用同一个 EXE 分别启动以下模式，每次仅开一个窗口。对比页同时使用两种渲染方式，请勿用它代表单独渲染的内存。

| 模式 | WebView2 | Windows 原生 |
| --- | --- | --- |
| 极简时钟 | `--web-classic` | `--classic` |
| 静态鸡哥 | `--web-chick` | `--chick` |

两个 WebView2 参数仅用于基准测量，选中窗口后可用 Alt+F4 退出。仅比较独立渲染时，按进程树统计 EXE 和它启动的 WebView2 子进程。工作集和私有提交量应分开记录。
