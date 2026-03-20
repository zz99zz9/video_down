# VideoDownloader - 音视频下载器

## 1. 项目概述

- **项目名称**: VideoDownloader
- **项目类型**: 桌面应用
- **核心功能**: 支持从YouTube、TikTok、微博、抖音等主流平台下载音视频
- **目标用户**: 需要下载网络音视频的用户

## 2. 技术栈

- **前端**: HTML + CSS + JavaScript (Vite)
- **后端**: Tauri + Rust
- **核心依赖**:
  - `yt-dlp` - 音视频下载引擎
  - `FFmpeg` - 音视频处理

## 3. 功能列表

### 3.1 核心功能
- [x] URL 输入与解析 - 支持粘贴视频链接并自动识别平台
- [x] 视频信息预览 - 显示标题、封面、时长、分辨率等
- [x] 格式选择 - 选择视频质量、音频格式
- [x] 下载管理 - 显示下载进度、速度、剩余时间
- [x] 下载历史 - 记录已下载的视频
- [x] 批量下载 - 支持添加多个任务

### 3.2 设置功能
- [x] 下载路径设置 - 自定义下载保存位置
- [x] 同时下载数 - 限制并发下载数量

## 4. UI/UX 设计方向

### 4.1 布局结构
- **单窗口模式** - 左侧下载队列，右侧视频预览/设置
- **顶部工具栏** - 输入URL、下载按钮、设置入口

### 4.2 视觉风格
- **深色主题** - 现代化暗色系设计
- **简洁风格** - 突出功能，减少装饰

### 4.3 配色方案
- 主色: `#6366f1` (Indigo)
- 背景: `#0f0f0f` (深灰黑)
- 卡片: `#1a1a1a` (暗灰)
- 文字: `#ffffff` / `#a1a1aa` (白/灰)
- 成功: `#22c55e`
- 错误: `#ef4444`

## 5. 数据结构

### 下载任务
```
DownloadTask {
  id: string,
  url: string,
  title: string,
  thumbnail: string,
  duration: number,
  status: "pending" | "downloading" | "completed" | "error",
  progress: number,
  speed: number,
  format: string,
  outputPath: string,
  error: string | null
}
```

### 应用设置
```
Settings {
  downloadPath: string,
  maxConcurrent: number
}
```

## 6. 平台支持

- Windows 10/11 (主要目标)
- 未来可扩展: macOS, Linux

## 7. 技术实现要点

1. **yt-dlp 集成**: 通过 Rust 子进程调用 yt-dlp，获取视频信息用 `--dump-json`
2. **进度获取**: yt-dlp 输出进度，通过 stdout 解析
3. **下载路径**: 使用 Tauri 的 `dialog` 和 `fs` API
4. **配置存储**: 使用 Tauri 的 `store` 插件保存设置
