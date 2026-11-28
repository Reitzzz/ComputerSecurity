# Computer Security 课程项目

已完成 Willow 原版复现、公开挑战矩阵优化、批量证明验证、连续字节编码及 CRT 与证明生成优化。2026-11-15 的 18 场景、324 次三版本交错测量中，当前构建相对同轮原版的完整聚合中位耗时下降 20.60%～50.37%，客户端消息减少 4.84%～6.12%，峰值 RSS 下降 1.78%～9.04%。当前源码通过 16 个相关测试目标，报告保留相对连续编码版的局部编解码与 RSS 上升。[最终构建报告](docs/Willow/WILLOW_FINAL_RESULTS_2026-11-15.md)

`codex/willow-balanced-baseline` 包含当前优化实现，连续编码前的实验保存点为 `44a7b61`，CRT 与证明生成优化前的保存点为 `6370203`。新读取端兼容原版格式，旧读取端消费 version=2 需要升级。前期分项结果与消融记录保存在各轮报告。[均衡优化](docs/Willow/WILLOW_BALANCED_RESULTS_2026-11-09.md) · [连续编码](docs/Willow/WILLOW_DENSE_WIRE_RESULTS_2026-11-09.md) · [CRT 与证明生成](docs/Willow/WILLOW_BALANCED_REFINEMENT_2026-11-09.md)

紧凑证明与安全会话实现保存在备选分支，分支记录其生成开销与通信收益。[codex/willow-compact-alternative](https://github.com/Reitzzz/ComputerSecurity/tree/codex/willow-compact-alternative)

## 文档

| 目录 | 内容 |
| --- | --- |
| [docs/Willow](docs/Willow/) | [最终构建结果](docs/Willow/WILLOW_FINAL_RESULTS_2026-11-15.md)、[CRT 与证明生成优化](docs/Willow/WILLOW_BALANCED_REFINEMENT_2026-11-09.md)、[连续编码结果](docs/Willow/WILLOW_DENSE_WIRE_RESULTS_2026-11-09.md)、[均衡优化结果](docs/Willow/WILLOW_BALANCED_RESULTS_2026-11-09.md)、[关键性能指标优化调研](docs/Willow/WILLOW_KEY_METRICS_RESEARCH_2026-11-04.md)、[复现与优化方向调研](docs/Willow/WILLOW_REPRODUCTION_RESEARCH_2026-11-04.md) |
| [docs/other](docs/other/README.md) | 历史选题比较、详细调研、待核实线索、评议和时间线 |
| [docs/other/pptx](docs/other/pptx/) | 本地课程课件，不纳入 Git |

## Willow 源码

- 官方仓库：[google/secure-aggregation](https://github.com/google/secure-aggregation)，Apache-2.0。
- 源码已并入本仓库：[willow/](willow/README.md)，协议代码位于 `willow/willow/`，共享组件位于 `willow/shell_wrapper/` 等目录。
- 基线为上游 `fef1e99f91617268189c56c2373fc2968c2b4d44`（2026-11-04 浅克隆所得默认分支最新提交），与调研笔记的源码基线一致。
- 已移除上游 `.git`，不保留上游历史；复现与优化改动直接提交在本仓库。

源码 Git 对象包首次下载 295,627 字节，已检出到 `willow/`。构建依赖安装在 Ubuntu VM，构建盘位于 `F:\WillowBuild\willow-build.vmdk`。最新资源快照、证据回传及历史下载入口见报告。[下载与空间](docs/Willow/WILLOW_FINAL_RESULTS_2026-11-15.md#下载与空间)
