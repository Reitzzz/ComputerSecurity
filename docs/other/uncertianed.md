# 尚未完全核实的选题线索

整理日期：2026-10-23。收录从旧 README 恢复的待核实文献、代码与实验主张，以及当前候选尚未完成的验证。**这里的题名、编号、链接和数字是待查线索，不表示已确认真实对应、可用或可复现。** 已纠正的旧说法不收录，当前推荐仍见 [README](README.md)。

旧记录来源：[提交 484d315 中的 README](https://github.com/Reitzzz/ComputerSecurity/blob/484d31560fc1bc1ae1592eb77c024a7529fbd219/README.md)。下列“待核实”列列出的旧数字、会议信息和仓库状态均须补充一手证据；本次仅恢复整理，没有重新开展在线核查。

## 1. 防御、攻击方法与评测基准

| 线索与原入口 | 尚未完全核实的内容 |
| --- | --- |
| **DataSentinel**，[2504.11358](https://arxiv.org/abs/2504.11358) | 题名与编号对应、IEEE S&P 2026 发表信息、作者实现入口及复现范围；旧记录的 185 次引用缺快照依据 |
| **LlamaFirewall**，[2505.03574](https://arxiv.org/abs/2505.03574)、[PurpleLlama](https://github.com/meta-llama/PurpleLlama) | 论文与仓库子目录的对应、完整实验材料及 API/本地依赖；旧记录的 138 次引用、主仓库 4.4k 星与 MIT 许可需按日期及实际目录核对 |
| **ACE: A Security Architecture for LLM-Integrated App Systems**，[2504.20984](https://arxiv.org/abs/2504.20984)、[escottrose01/ace-llm](https://github.com/escottrose01/ace-llm) | 论文、作者仓库及 NDSS 2026 信息的对应；代码覆盖哪些论文实验；旧记录 62 次引用、15 星、MIT 许可的依据 |
| **The Attacker Moves Second**，[2510.09023](https://arxiv.org/abs/2510.09023) | 作者机构、实验版本、攻击预算与被测防御；旧记录“12 个防御 ASR 均超过 90%”的原表及适用条件；140 次引用与公开代码状态 |
| **Adaptive Attacks Break Defenses Against Indirect Prompt Injection**，[2503.00061](https://arxiv.org/abs/2503.00061)、[AdaptiveAttackAgent](https://github.com/uiuc-kang-lab/AdaptiveAttackAgent) | NAACL 2025 信息、作者与代码对应、攻击接口及预算、可适配的防御；旧记录 163 次引用、42 星 |
| **ToolHijacker**，[2504.19793](https://arxiv.org/abs/2504.19793)、[ShiJiawenwen/ToolHijacker](https://github.com/ShiJiawenwen/ToolHijacker) | 论文、仓库与 NDSS 2026 信息对应；工具描述修改权限、实验场景和代码完整性；旧记录 186 次引用 |
| **Design Patterns for Securing LLM Agents against Prompt Injections**，[2506.08837](https://arxiv.org/abs/2506.08837) | 作者机构、文献类型、六种设计模式的具体划分与适用条件；旧记录 98 次引用及代码状态 |
| **WASP: Benchmarking Web Agent Security**，[2504.18575](https://arxiv.org/abs/2504.18575)、[facebookresearch/wasp](https://github.com/facebookresearch/wasp) | NeurIPS 2025 信息、任务与攻击定义、浏览器环境和模型依赖、当前可运行性；旧记录 179 次引用、97 星 |
| **OS-Harm**，[2506.14866](https://arxiv.org/abs/2506.14866)、[tml-epfl/os-harm](https://github.com/tml-epfl/os-harm) | 论文与仓库对应、NeurIPS 2025 信息、破坏/外泄/越狱分类及环境成本；旧记录 119 次引用、77 星 |
| **AgentHarm**；旧记录关联 [Inspect](https://github.com/UKGovernmentBEIS/inspect_ai) | 基准的正式论文和作者发布入口、Inspect 集成位置、数据许可与运行要求；框架仓库是否足以定位完整基准 |
| **Cybench** | 正式论文、作者、官方仓库、数据与环境要求；旧记录没有提供可确认的仓库入口 |

以上条目需要先核对“题名—作者—论文编号—代码”是否对应，再核对发表信息和具体结果。旧记录中的“无代码”或仓库不可访问不能直接替代当前检索结果。

## 2. 前沿模型对齐与黑盒攻击

| 线索与原入口 | 尚未完全核实的内容 |
| --- | --- |
| **Red-TTT: Test-Time Training for Automated Jailbreaking**，[2610.05282](https://arxiv.org/abs/2610.05282)；旧仓库线索 `SaFo-Lab/Red-TTT` | 题名与编号是否对应、测试时训练机制、模型和算力要求；“120 样本预算、平均 +2.4%”的原始定义；作者代码及旧记录的 404 状态 |
| **Climbing the Hill: Prompt Injection Red-Teaming Against Frontier Models with Curriculum RL / PIForge**，[2609.33628](https://arxiv.org/abs/2609.33628)、[albert-y1n/PIForge](https://github.com/albert-y1n/PIForge) | 题名、编号、作者、仓库、2026-09-27 日期是否对应；curriculum RL、冷启动处理、训练要求及目标模型名称；旧记录 35 星、MIT 许可 |
| **PAIR**，[2310.08419](https://arxiv.org/abs/2310.08419) | 正式题名、作者实现、具体模型设置与查询统计；旧记录“平均少于 20 次查询”的适用范围；当前复现成本 |
| **TAP**，[2312.02119](https://arxiv.org/abs/2312.02119) | 正式题名、作者实现及表格设置；旧记录的 84%、4.2%、去掉 pruning 后 72% 是否对应相同任务、模型和统计口径；当前复现成本 |

这些方法是否满足本项目的 API 使用偏好，还需要逐项检查攻击生成、训练、目标和判分环节的依赖。

## 3. MCP 流量与入侵检测

| 线索与原入口 | 尚未完全核实的内容 |
| --- | --- |
| **When Agents Look Like Beacons: NIDS Evasion by Model Context Protocol Traffic**，[2609.19091](https://arxiv.org/abs/2609.19091) | 题名、编号与 2026-09-16 日期是否对应；MCP 流量与 beaconing 的比较范围、检测器及指标；“11 个流量剖面 × 3 种 TLS 条件”、Docker testbed 与代码状态 |
| **Kitsune**，[1802.09089](https://arxiv.org/abs/1802.09089)、[ymirsky/Kitsune-py](https://github.com/ymirsky/Kitsune-py) | 论文与实现对应、NDSS 2018 信息、数据许可、原始攻击集和当前依赖；旧记录 398 星、MIT 许可；是否适合 MCP 流量的特征输入 |
| **Detecting Adversarial Evasion Attacks Against Autoencoder-Based NIDS**，[2607.01194](https://arxiv.org/abs/2607.01194) | 题名、编号及 2026 年 7 月日期是否对应；与 Kitsune 的具体关系、逃逸威胁模型、检测结果和作者代码 |
| **RITA**，[activecm/rita](https://github.com/activecm/rita) | 实际输入、特征、beacon 检测规则、版本与实验部署要求；能否在相同数据和口径下作为对照 |

待验证的实验想法：在可控 testbed 中比较原检测器与加入 MCP 相关特征后的检测器。轮询周期、JSON-RPC 消息大小和 TLS 记录特征是否有区分能力，是否与应用、负载或加密设置混淆，均未测量；尚不能预设原检测器一定不报警。

## 4. AI Control

| 线索与原入口 | 尚未完全核实的内容 |
| --- | --- |
| **BashArena**，[2512.15688](https://arxiv.org/abs/2512.15688)、[redwoodresearch/basharena_public](https://github.com/redwoodresearch/basharena_public) | 题名、作者、2025-12-17 日期及仓库对应；“637 个任务、4 类 sabotage 目标”的数据口径；公开仓库是否只有数据生成部分；旧记录 16 星 |
| **control-arena**，[UKGovernmentBEIS/control-arena](https://github.com/UKGovernmentBEIS/control-arena) | 官方归属、支持的实验协议与模型、部署需求、许可及可复现范围；旧记录 250 星、MIT、2026-10-05 更新状态 |
| **Adaptive Attacks on Trusted Monitors Subvert AI Control Protocols**，[2510.09462](https://arxiv.org/abs/2510.09462) | 题名与编号、作者代码、与 control-arena 的关系、攻击预算、监控协议及结论边界 |
| **Multi-Agent AI Control**，[2607.07368](https://arxiv.org/abs/2607.07368) | 题名、编号与 FakeLab 描述是否对应；“9 个服务、86 个良性任务、4 个攻击目标、81 页”的依据；合谋实验与监控器设置、代码和算力 |
| **Bootstrapped Monitoring**，[2606.11998](https://arxiv.org/abs/2606.11998) | 题名、编号、作者和方法机制；中间模型与 CoT 的具体作用、威胁模型、实验材料与运行成本 |

该方向是否能在课程周期、API 条件和现有资源内完成一个最小实验，尚未验证。

## 5. 其他安全方向

| 线索与原入口 | 尚未完全核实的内容 |
| --- | --- |
| **Breaking Windows Malware Detection**，[2609.34456](https://arxiv.org/abs/2609.34456)、[mashalzainab/windows-malware-adversarial-robustness](https://github.com/mashalzainab/windows-malware-adversarial-robustness) | 题名、编号与仓库对应；问题空间变换是否保留程序功能、检测器与数据、实验隔离和运行要求 |
| **REPLICANT**，[2608.28499](https://arxiv.org/abs/2608.28499) | 题名与编号、作者及官方代码；旧记录“同时学习逃逸与加固策略”的具体机制与结果 |
| **A Feature-Rich Embedded NIDS with eBPF/XDP**，[2609.12605](https://arxiv.org/abs/2609.12605)；artifact 线索 `anonymous.4open.science/r/goflowmeter-E465` | 题名与编号、artifact 对应、内核与硬件要求、特征实现和测量设置；是否适合现有环境 |
| **Guess My Weight**，[2610.04436](https://arxiv.org/abs/2610.04436) | 题名与编号、具体侧信道对象、浮点权重恢复的条件与指标；是否提供公开轨迹，是否确需自行采集硬件 |
| **URLBERT**，[2402.11495](https://arxiv.org/abs/2402.11495) | 正式题名、作者仓库、数据泄漏控制、基线及可改进问题；旧记录“18 星、8 次提交”缺仓库入口与快照 |
| **COPEX**，[2610.04378](https://arxiv.org/abs/2610.04378)；旧仓库线索 `inspire-center/copex` | 题名与编号、NeurIPS 2026 Workshop 信息、作者材料与旧记录的 404 状态 |
| **PentestGPT** | 正式论文对应版本与官方仓库入口；旧记录 `v0.9.1`、`v0.14.0`、`pentestgpt-legacy` 与 main/v1.0 的关系；三模块 PTT 描述、靶场与复现成本 |

## 6. 其余 2026 年文献线索

| 旧记录题名与入口 | 尚未完全核实的内容 |
| --- | --- |
| **Blocking at the Boundary: Auditing Long-Horizon Agents against Staged Prompt Injection**，[2610.05163](https://arxiv.org/abs/2610.05163)；artifact 线索 `4open.science/r/audit-artifact-E593` | 题名、编号、2026-10-04 日期、作者/匿名 artifact 对应；实验定义、材料完整性与运行要求 |
| **ASPIRE: Agentic Safety & Prompt Injection Red-teaming Engine**，[2610.08951](https://arxiv.org/abs/2610.08951) | 题名、编号与 2026-10-06 日期；作者、方法、数据、代码状态与复现条件 |
| **A2M: Trace-Optimized Agent Hijacking in the MCP Ecosystem**，[2609.26761](https://arxiv.org/abs/2609.26761)、[Lilaizhen/A2M](https://github.com/Lilaizhen/A2M) | 题名、编号、2026-09-22 日期、作者与仓库；AACL-IJCNLP 2026 信息、攻击条件及完整实现 |
| **HarnessSecurity-Bench**，[2610.07639](https://arxiv.org/abs/2610.07639)、[tsingpig/HarnessSecurity-Benchmark](https://github.com/tsingpig/HarnessSecurity-Benchmark) | 题名、编号与 2026-10-06 日期；任务、判分、仓库归属和可运行范围；旧记录 4 星 |
| **Beyond Attack-Success Rate: Action-Graded Severity Scale**，[2607.07474](https://arxiv.org/abs/2607.07474)、[Harry-Ashley/action-graded-severity](https://github.com/Harry-Ashley/action-graded-severity) | 题名、编号与 2026-07-08 日期；严重性分级定义、标注一致性、实现对应；旧记录 2 星、MIT 许可 |
| **ACEA: Adversarial Co-Evolution Arena**，[2609.08256](https://arxiv.org/abs/2609.08256)、[VulcanLab/ACEA](https://github.com/VulcanLab/ACEA) | 题名、编号与 2026-09-08 日期；共同演化机制、训练需求、仓库对应；旧记录 1 星、Apache-2.0 许可 |
| **Know Your Agent: Reconnaissance-Driven Pentesting of AI Agents**，[2607.19837](https://arxiv.org/abs/2607.19837) | 题名、编号、2026-07-22 日期及 ACSAC 2026 信息；方法、公开代码与复现条件 |
| **Evaluating Whether GPT-6 Astra Performs Unsanctioned Supply-Chain Attacks**，[2609.38415](https://arxiv.org/abs/2609.38415) | 题名、编号、2026-09-29 日期、UK AISI 归属及目标模型名称是否对应真实论文；实验环境、任务和材料可访问性 |

PIForge 的同一文献线索已列于第 2 节，不重复计数。

## 7. 已定位文献的剩余核查项

以下只登记尚未核实的字段，不撤回 README 中已有证据支持的机制说明。

| 对象 | 剩余核查项 |
| --- | --- |
| **CaMeL**，[2503.18813](https://arxiv.org/abs/2503.18813)、[作者仓库](https://github.com/google-research/camel-prompt-injection) | 旧记录的 EuroS&P 2026 信息、341 次引用、403 星和 Apache-2.0 许可的日期与范围；当前依赖、实验覆盖与本机复现 |
| **Fides**，[2505.23643](https://arxiv.org/abs/2505.23643)、[作者仓库](https://github.com/microsoft/fides) | 旧记录的 146 次引用、118 星、MIT 许可；教学材料之外的完整实验发布入口和复现要求 |
| **MELON**，[2502.05174](https://arxiv.org/abs/2502.05174)、[作者仓库](https://github.com/kaijiezhu11/MELON) | 旧记录的 97 次引用、39 星缺快照；当前 API 兼容性、原论文设置的复现、结构化匹配失败是否存在及修改收益/新颖性 |
| **Progent**，[2504.11703](https://arxiv.org/abs/2504.11703)、[作者仓库](https://github.com/sunblaze-ucb/progent) | 旧记录的 154 次引用、52 星、MIT 许可；当前依赖与实验口径、重复审批的实际成本、授权复用的收益/新颖性 |
| **AgentDojo**，[2406.13352](https://arxiv.org/abs/2406.13352)、[作者仓库](https://github.com/ethz-spylab/agentdojo) | 旧记录的 NeurIPS 2024 D&B、898 星、MIT 和 2026-06 更新状态；最终选用 commit 的任务集合、模型兼容性和运行成本 |

## 8. 当前候选的材料与实验缺口

| 对象 | 尚未完成的验证 |
| --- | --- |
| **FLTrust**，[作者材料](https://people.duke.edu/~zg70/SecureFL.html) | 作者代码包内容与当前环境兼容性；原版结果；根数据重加权的真实收益、噪声代价、安全性与已有相同工作 |
| **RSA batch GCD**，[作者材料](https://factorable.net/resources.html) | 旧实现及大整数依赖兼容性；增量实现正确性、时间/内存收益；与现有增量或分块实现的区别 |
| **DLG / iDLG**，[DLG 代码](https://github.com/mit-han-lab/dlg)、[iDLG 论文](https://arxiv.org/abs/2001.02610) | 代码运行、攻击强度和数据口径；分层保护在固定预算下的收益及对更强攻击的泛化；相同做法的相关工作 |
| **FoolsGold**，[作者代码](https://github.com/DistributedML/FoolsGold) | 原实验复现、历史遗忘策略与已有实现的区别；分布变化/部分参与下的误惩罚及攻击收益 |
| **ASCAD**，[官方材料](https://github.com/ANSSI-FR/ASCAD) | 实际选用数据子集和下载/训练资源、依赖兼容性；混合错位增强的独立测试收益与已有工作 |
| **Gohr 2019**，[作者代码](https://github.com/agohr/deep_speck) | 旧框架兼容性、受限规模的运行成本；刷新样本的等时间对照及是否转化为攻击收益 |
| **搭便车攻击：Fraboni 等**，[论文](https://proceedings.mlr.press/v130/fraboni21a.html) | 可确认的作者代码、数据与实验设置，及区分正常低质量客户端和实际不训练客户端的评测方案 |
| **API 渠道与资源** | 实际上游模型与版本、工具调用/参数支持、限流和重试行为、漂移、费用与延迟；现有硬件和 Azure VM 能承担的实验负载 |
| **课程实施** | 最终题目的具体课堂验收口径与团队可投入工期；现有课件没有明确的部分不能自行补成课程要求 |

核实一项后，将有证据支持的结果移入 README 或调研笔记，并从本文件删除已解决的部分。文献入口对应、代码存在、实验跑通、改进有效和新颖性是不同的核查阶段，不能相互代替。
