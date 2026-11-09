# Computer Security 课程项目

已完成 Willow 原版复现、公开挑战矩阵优化及批量证明验证。13 个场景的 117 次交错测量中，生成、验证和完整聚合的中位耗时均下降，通信字节数持平，峰值 RSS 最大增加 1.12 MiB。实现、原始数据、安全范围及资源占用见[实验报告](docs/Willow/WILLOW_BALANCED_RESULTS_2026-11-09.md)。

紧凑证明与安全会话实现保存在备选分支，分支记录其生成开销与通信收益。[codex/willow-compact-alternative](https://github.com/Reitzzz/ComputerSecurity/tree/codex/willow-compact-alternative)

## 文档

| 目录 | 内容 |
| --- | --- |
| [docs/Willow](docs/Willow/) | [优化实验结果](docs/Willow/WILLOW_BALANCED_RESULTS_2026-11-09.md)、[关键性能指标优化调研](docs/Willow/WILLOW_KEY_METRICS_RESEARCH_2026-11-04.md)、[复现与优化方向调研](docs/Willow/WILLOW_REPRODUCTION_RESEARCH_2026-11-04.md) |
| [docs/other](docs/other/README.md) | 历史选题比较、详细调研、待核实线索、评议和时间线 |
| [docs/other/pptx](docs/other/pptx/) | 本地课程课件，不纳入 Git |

## Willow 源码

- 官方仓库：[google/secure-aggregation](https://github.com/google/secure-aggregation)，Apache-2.0。
- 源码已并入本仓库：[willow/](willow/README.md)，协议代码位于 `willow/willow/`，共享组件位于 `willow/shell_wrapper/` 等目录。
- 基线为上游 `fef1e99f91617268189c56c2373fc2968c2b4d44`（2026-11-04 浅克隆所得默认分支最新提交），与调研笔记的源码基线一致。
- 已移除上游 `.git`，不保留上游历史；复现与优化改动直接提交在本仓库。

源码 Git 对象包首次下载 295,627 字节，已检出到 `willow/`。构建依赖安装在 Ubuntu VM，构建盘位于 `F:\WillowBuild\willow-build.vmdk`，当前 VM 构建盘已用约 3.043 GiB。下载明细与 Rust 编译占用见[实验报告](docs/Willow/WILLOW_BALANCED_RESULTS_2026-11-09.md#下载与空间)。
