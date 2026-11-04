# Computer Security 课程项目

当前研究 Willow 安全聚合协议的复现与关键性能指标优化，尚未运行基线实验。

## 文档

| 目录 | 内容 |
| --- | --- |
| [docs/Willow](docs/Willow/) | [关键性能指标优化调研](docs/Willow/WILLOW_KEY_METRICS_RESEARCH_2026-11-04.md)、[复现与优化方向调研](docs/Willow/WILLOW_REPRODUCTION_RESEARCH_2026-11-04.md) |
| [docs/other](docs/other/README.md) | 历史选题比较、详细调研、待核实线索、评议和时间线 |
| [docs/other/pptx](docs/other/pptx/) | 本地课程课件，不纳入 Git |

## Willow 源码

- 官方仓库：[google/secure-aggregation](https://github.com/google/secure-aggregation)。
- 本地仓库：[willow](willow/README.md)，协议代码位于 `willow/willow/`，共享组件位于 `willow/shell_wrapper/` 等目录。
- 2026-11-04 浅克隆，提交为 `fef1e99f91617268189c56c2373fc2968c2b4d44`，与调研笔记的源码基线一致；只包含默认分支最近一次提交，不含完整历史。
- `willow/` 保留独立 `.git`，由本仓库忽略，不是 Git submodule；源码改动在该目录内单独管理。

下载记录：源码 Git 对象包 295,627 字节（约 288.70 KiB），保存在 `willow/.git/objects/pack/`，源码检出到 `willow/`。首次连接失败未留下源码，获准联网重试后克隆成功；未下载或安装构建依赖。
