# Media Dedup - 高级媒体去重工具

基于 czkawka_core 的现代化图片和视频去重工具，采用 egui 构建的跨平台 GUI。

## 功能特性

### 相似图片扫描
- **多种哈希算法**: Mean、Gradient、Blockhash、VertGradient、DoubleGradient
- **哈希大小调整**: 8-8062 可调
- **汉明距离控制**: 0-64 精确控制相似度阈值
- **文件大小比率**: 过滤不同尺寸的图片

### 相似视频扫描
- 基于 czkawka_core 的视频相似度检测
- 支持多种视频格式

### 精确重复文件扫描
- 使用 BLAKE3 哈希快速检测完全相同的文件

### 文件保护
- 保护重要文件不被删除或移动
- 持久化保护状态

### 现代化 GUI
- 实时预览选中的图片/视频
- 颜色编码的文件列表（保护/未保护/选中）
- 响应式布局
- 跨平台支持（Windows、macOS、Linux）

## 安装

```bash
cargo build --release
```

## 使用

```bash
cargo run --release
```

## 技术栈

- **GUI**: egui/eframe - 现代化即时模式 GUI
- **核心**: czkawka_core - 成熟的重复文件检测引擎
- **图像处理**: image crate
- **序列化**: serde + serde_json

## 许可证

MIT
