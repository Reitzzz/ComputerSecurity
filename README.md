# Computer Security 课程项目

已完成 Willow 原版基线复现、单解密者安全会话、紧凑证明、批验证与坏贡献隔离。90 次对照实验的原始数据、计算与通信权衡、安全范围及复现命令见[实现与实验记录](docs/Willow/WILLOW_IMPLEMENTATION_RESULTS_2026-11-09.md)。

## 文档

| 目录 | 内容 |
| --- | --- |
| [docs/Willow](docs/Willow/) | [实现与实验记录](docs/Willow/WILLOW_IMPLEMENTATION_RESULTS_2026-11-09.md)、[实验数据](docs/Willow/experiments/2026-11-09/)、[关键性能指标优化调研](docs/Willow/WILLOW_KEY_METRICS_RESEARCH_2026-11-04.md)、[复现与优化方向调研](docs/Willow/WILLOW_REPRODUCTION_RESEARCH_2026-11-04.md) |
| [docs/other](docs/other/README.md) | 历史选题比较、详细调研、待核实线索、评议和时间线 |
| [docs/other/pptx](docs/other/pptx/) | 本地课程课件，不纳入 Git |

## Willow 源码

- 官方仓库：[google/secure-aggregation](https://github.com/google/secure-aggregation)，Apache-2.0。
- 源码已并入本仓库：[willow/](willow/README.md)，协议代码位于 `willow/willow/`，共享组件位于 `willow/shell_wrapper/` 等目录。
- 基线为上游 `fef1e99f91617268189c56c2373fc2968c2b4d44`（2026-11-04 浅克隆所得默认分支最新提交），与调研笔记的源码基线一致。
- 已移除上游 `.git`，不保留上游历史；复现与优化改动直接提交在本仓库。

源码 Git 对象包为 295,627 字节（约 288.70 KiB），检出到 `willow/`。首次连接失败后重试成功。编译与测试使用 UbuntuServer1 的独立构建盘 `/mnt/willow-build`，虚拟磁盘位于 `F:\WillowBuild\willow-build.vmdk`。依赖下载及构建占用详见[资源记录](docs/Willow/WILLOW_IMPLEMENTATION_RESULTS_2026-11-09.md#下载与空间)。
