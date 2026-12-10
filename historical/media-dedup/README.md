# Media Dedup - Advanced Media Deduplication Tool
# Media Dedup - 高级媒体去重工具

[English](#english) | [简体中文](#简体中文)

---

## English

Modern image and video deduplication tool built on czkawka_core with cross-platform egui GUI.

### Features

**Similar Images Scanning**
- Multiple Hash Algorithms: Mean, Gradient, Blockhash, VertGradient, DoubleGradient
- Hash Size Adjustment: 8-4096 (supports up to 8062 in czkawka_core)
- Hamming Distance Control: Dynamic range 0-6400 based on hash size
- Size Ratio Filter: Filter images by size ratio

**Similar Videos Scanning**
- Video similarity detection powered by czkawka_core
- Multiple video format support

**Exact Duplicate Detection**
- Fast BLAKE3 hash-based duplicate detection

**File Protection**
- Protect important files from deletion/moving
- Persistent protection state

**Modern GUI**
- Real-time image/video preview
- Color-coded file list (protected/unprotected/selected)
- Responsive layout
- Cross-platform (Windows, macOS, Linux)
- i18n support (English/Chinese)

**Performance & Safety**
- Thread pool configuration (Auto/Manual)
- Intelligent memory management
- Path validation and system directory protection
- Comprehensive logging with emoji indicators
- Safe file operations with error handling

### Installation

```bash
cargo build --release
```

### Usage

```bash
cargo run --release
```

### Tech Stack

- **GUI**: egui/eframe - Modern immediate mode GUI
- **Core**: czkawka_core - Mature duplicate detection engine
- **Image Processing**: image crate
- **Serialization**: serde + serde_json

### License

MIT

---

## 简体中文

基于 czkawka_core 的现代化图片和视频去重工具，采用 egui 构建的跨平台 GUI。

### 功能特性

**相似图片扫描**
- 多种哈希算法：Mean、Gradient、Blockhash、VertGradient、DoubleGradient
- 哈希大小调整：8-4096（czkawka_core 支持最高 8062）
- 汉明距离控制：根据哈希大小动态调整范围 0-6400
- 文件大小比率：按大小比率过滤图片

**相似视频扫描**
- 基于 czkawka_core 的视频相似度检测
- 支持多种视频格式

**精确重复文件扫描**
- 使用 BLAKE3 哈希快速检测完全相同的文件

**文件保护**
- 保护重要文件不被删除或移动
- 持久化保护状态

**现代化 GUI**
- 实时图片/视频预览
- 颜色编码的文件列表（保护/未保护/选中）
- 响应式布局
- 跨平台支持（Windows、macOS、Linux）
- 国际化支持（英语/简体中文）

**性能与安全**
- 线程池配置（自动/手动）
- 智能内存管理
- 路径验证和系统目录保护
- 带 emoji 标识的完整日志系统
- 安全的文件操作和错误处理

### 安装

```bash
cargo build --release
```

### 使用

```bash
cargo run --release
```

### 技术栈

- **GUI**: egui/eframe - 现代化即时模式 GUI
- **核心**: czkawka_core - 成熟的重复文件检测引擎
- **图像处理**: image crate
- **序列化**: serde + serde_json

### 许可证

MIT
