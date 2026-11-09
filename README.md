# Computer Security 课程项目

已完成 Willow 原版复现、公开挑战矩阵优化、批量证明验证及连续字节编码。最新 13 场景、156 次交错测量中，连续编码相对均衡基线减少客户端消息 4.84%～6.12%，编解码中位耗时下降 54.50%～71.17%，完整聚合变化为 −4.71%～+0.89%。新读取端兼容原版格式，旧读取端消费 version=2 需要升级。[连续编码报告](docs/Willow/WILLOW_DENSE_WIRE_RESULTS_2026-11-09.md)

`codex/willow-balanced-baseline` 包含均衡优化和连续编码，连续编码前的实验保存点为 `44a7b61`。相对原版的 117 次交错测量、实现与安全范围保存在基线报告。[均衡优化报告](docs/Willow/WILLOW_BALANCED_RESULTS_2026-11-09.md)

紧凑证明与安全会话实现保存在备选分支，分支记录其生成开销与通信收益。[codex/willow-compact-alternative](https://github.com/Reitzzz/ComputerSecurity/tree/codex/willow-compact-alternative)

## 文档

| 目录 | 内容 |
| --- | --- |
| [docs/Willow](docs/Willow/) | [连续编码结果](docs/Willow/WILLOW_DENSE_WIRE_RESULTS_2026-11-09.md)、[均衡优化结果](docs/Willow/WILLOW_BALANCED_RESULTS_2026-11-09.md)、[关键性能指标优化调研](docs/Willow/WILLOW_KEY_METRICS_RESEARCH_2026-11-04.md)、[复现与优化方向调研](docs/Willow/WILLOW_REPRODUCTION_RESEARCH_2026-11-04.md) |
| [docs/other](docs/other/README.md) | 历史选题比较、详细调研、待核实线索、评议和时间线 |
| [docs/other/pptx](docs/other/pptx/) | 本地课程课件，不纳入 Git |

## Willow 源码

- 官方仓库：[google/secure-aggregation](https://github.com/google/secure-aggregation)，Apache-2.0。
- 源码已并入本仓库：[willow/](willow/README.md)，协议代码位于 `willow/willow/`，共享组件位于 `willow/shell_wrapper/` 等目录。
- 基线为上游 `fef1e99f91617268189c56c2373fc2968c2b4d44`（2026-11-04 浅克隆所得默认分支最新提交），与调研笔记的源码基线一致。
- 已移除上游 `.git`，不保留上游历史；复现与优化改动直接提交在本仓库。

源码 Git 对象包首次下载 295,627 字节，已检出到 `willow/`。构建依赖安装在 Ubuntu VM，构建盘位于 `F:\WillowBuild\willow-build.vmdk`，当前 VM 构建盘已用约 3.045 GiB。最新资源快照及历史下载明细见报告。[下载与空间](docs/Willow/WILLOW_DENSE_WIRE_RESULTS_2026-11-09.md#下载与空间)
