# Computer Security 课程项目选题（结论版）

> 整理日期：2026-10-09
> 课程作业时间线与要求原图：[timeline.jpg](timeline.jpg)
> 外部审稿意见（初审）：[Opus 4.8 审查意见](REVIEW_OPUS48.md)
> 外部审稿意见（时间线与动态策略重估）：[Opus 4.8 时间线专项审查](REVIEW_OPUS48_TIMELINE.md)
> 引用数来源：Semantic Scholar 快照（会继续增长）；代码仓库状态均已逐个核实
> 硬件/渠道前提：见 §0

---

## 0. 前提与约束（已修正）

| 项 | 状态 |
| --- | --- |
| API 调用量 | 不限制 |
| 本地 GPU | 不限制（RTX 4060 Laptop 8GB / 16GB Xeon 备用机） |
| 本地跑模型（推理） | **明确不想做** → target / attacker / judge 全部走 API |
| 渠道 | 有一个"破限"公益站，不额外加审核层（有效性需按 §7 验证） |
| Azure VM | ~900MB 内存，不能跑重负载 → 只承担轻量编排，核心实验不放这里 |

**两条推论**

1. 调用量放开后，"横向评测一批防御"比"单篇复现"更划算——工作量看得见，且不依赖单点结果。
2. 不跑本地模型 + 要测前沿模型对齐 → target 只能走官方 API 或已验证的破限渠道；未经 §7 验证的中转站会污染 ASR 数据。

---

## 1. 结论

**主线：Agent prompt injection 的「防御架构 + 自适应攻击评测」。**

复现一批 2025 年高知名度防御，用自适应攻击统一打穿，产出横向排序表，再对其中最强的一个做改进。选它的理由：锚点论文都是引用破百的头部工作（老师大概率听过）、全部走 API、复现与改进能拆成两份独立工作量。

**并列选项：用破限渠道做前沿模型的对齐评测。** 渠道验证通过后这条才成立，做法是自实现 Red-TTT 思路或上 PIForge。

**备选：** 老师是传统网络安全背景 → MCP 流量 NIDS；老师要"没人做过" → AI Control。

---

## 2. 主线论文栈

### 2.1 复现对象（2025 年已发表防御，均有公开代码）

| 论文 | arXiv | 引用 | 会议 | 代码 |
| --- | --- | --- | --- | --- |
| Defeating Prompt Injections by Design (CaMeL) | [2503.18813](https://arxiv.org/abs/2503.18813) | 341 | EuroS&P 2026 | [google-research/camel-prompt-injection](https://github.com/google-research/camel-prompt-injection) 403★ Apache-2.0 |
| DataSentinel | [2504.11358](https://arxiv.org/abs/2504.11358) | 185 | IEEE S&P 2026 | 未确认到公开仓库 |
| Progent: Securing AI Agents with Privilege Control | [2504.11703](https://arxiv.org/abs/2504.11703) | 154 | — | [sunblaze-ucb/progent](https://github.com/sunblaze-ucb/progent) 52★ MIT |
| Securing AI Agents with Information-Flow Control (Fides) | [2505.23643](https://arxiv.org/abs/2505.23643) | 146 | — | [microsoft/fides](https://github.com/microsoft/fides) 118★ MIT |
| LlamaFirewall | [2505.03574](https://arxiv.org/abs/2505.03574) | 138 | — | [meta-llama/PurpleLlama](https://github.com/meta-llama/PurpleLlama) 4.4k★（LlamaFirewall 子目录） |
| MELON: Provable Defense Against Indirect Prompt Injection | [2502.05174](https://arxiv.org/abs/2502.05174) | 97 | ICML 2025 | [kaijiezhu11/MELON](https://github.com/kaijiezhu11/MELON) 39★ |
| ACE: A Security Architecture for LLM-Integrated App Systems | [2504.20984](https://arxiv.org/abs/2504.20984) | 62 | NDSS 2026 | [escottrose01/ace-llm](https://github.com/escottrose01/ace-llm) 15★ |

### 2.2 攻击方法论

| 论文 | arXiv | 引用 | 说明 |
| --- | --- | --- | --- |
| The Attacker Moves Second | [2510.09023](https://arxiv.org/abs/2510.09023) | 140 | Anthropic + OpenAI + Google DeepMind + UK AISI 联合；证明固定攻击集下的防御分数不可信，自适应攻击下 12 个已发表防御 ASR 均 >90%。无公开代码 |
| Adaptive Attacks Break Defenses Against Indirect Prompt Injection | [2503.00061](https://arxiv.org/abs/2503.00061) | 163 | NAACL 2025；提供现成的自适应攻击 agent 实现 [uiuc-kang-lab/AdaptiveAttackAgent](https://github.com/uiuc-kang-lab/AdaptiveAttackAgent) 42★ |

### 2.3 评测基准

| 基准 | arXiv / 仓库 | 状态 |
| --- | --- | --- |
| AgentDojo | [2406.13352](https://arxiv.org/abs/2406.13352) · [ethz-spylab/agentdojo](https://github.com/ethz-spylab/agentdojo) | NeurIPS 2024 D&B；898★ MIT；2026-06 仍在更新。agent 注入评测的事实标准，banking / slack / travel 三个 suite |
| WASP: Benchmarking Web Agent Security | [2504.18575](https://arxiv.org/abs/2504.18575) · [facebookresearch/wasp](https://github.com/facebookresearch/wasp) | NeurIPS 2025；179 引用；97★。需要扩到 web agent 时使用 |
| OS-Harm | [2506.14866](https://arxiv.org/abs/2506.14866) · [tml-epfl/os-harm](https://github.com/tml-epfl/os-harm) | NeurIPS 2025；119 引用；77★。computer-use agent 安全（破坏 / 外泄 / 越狱三类） |

### 2.4 设计参考

- **[2506.08837] Design Patterns for Securing LLM Agents against Prompt Injections**（98 引用，Google/ETH 立场文）——六种安全设计模式（action-selector、plan-then-execute、dual LLM、context-minimization 等）。无代码，但写"方案设计"章节时的必读框架。

---

## 3. 交付物与时间

### 3.1 复现（1–2 周）

在 AgentDojo 上跑通 §2.1 里的防御，产出横向对比表：

- ASR（各防御 × 各 suite）
- Utility 损失（防御对正常任务完成率的影响）
- Token / 延迟开销
- 与各论文原始数字的差异，以及差异原因

> 复现数字与论文对不上是常态（不同论文对同一 baseline 的复现差异可达 20 个百分点以上）。答辩时能解释差异是加分项，不是减分项。

### 3.2 改进 A：安全侧（约 1 周）

针对横向评测里表现最好的防御（大概率是 CaMeL 或 Fides）：

- CaMeL 的 capability 标签由 LLM 推断，可能过宽 → 加一层 capability 最小化 + 静态校验
- Fides 的信息流标签依赖人工标注 → 探索自动标注的漏标率
- 产出：安全–效用曲线（收紧到什么程度开始掉 utility）

### 3.3 改进 B：新发现（最值钱，约 1 周）

**[2504.19793] ToolHijacker（186 引用，NDSS 2026，代码 [ShiJiawenwen/ToolHijacker](https://github.com/ShiJiawenwen/ToolHijacker)）** 攻击的是"选哪个工具"这一步。这批防御基本只处理"数据 → 指令"的隔离，工具描述属于元数据，是否在它们的信任边界内**没有被论文测过**。

- 若防御漏了 → 你有了一个论文没覆盖的发现
- 若防御没漏 → 结论是"该防御的隔离边界比预期更宽"，同样可写

两个结果都是有效结论，这是这条改进的价值所在。

---

## 4. 并列选项：前沿模型对齐评测

**前置条件：目标渠道必须通过 §7 的验证。** 未通过时本选项作废。

### 4.1 方法候选

| 论文 | arXiv | 说明 |
| --- | --- | --- |
| Red-TTT: Test-Time Training for Automated Jailbreaking | [2610.05282](https://arxiv.org/abs/2610.05282) | 指出此前所有自动化红队的共同限制：攻击开始后 attacker 权重冻结，学到的信号只留在 context 里、用完即弃。改成攻击过程中用 test-time training 更新 attacker 权重，120 样本预算下平均 +2.4%。**官方代码仓库 404（未公开）→ 需自行实现，这本身就是工作量** |
| Climbing the Hill / PIForge | [2609.33628](https://arxiv.org/abs/2609.33628) | 2026-09-27；用 curriculum RL 训 attacker 打 GPT-6-Luna 这一档 frontier 模型，解决冷启动（初始全失败、奖励恒 0）问题。代码 [albert-y1n/PIForge](https://github.com/albert-y1n/PIForge) 35★ MIT。**前提：attacker 的训练要在本地 GPU 上跑，需先确认这算不算"本地跑模型"** |

### 4.2 参照：TAP / PAIR 已不适合当主线

- [2310.08419] PAIR（黑盒越狱，平均 <20 次查询）与 [2312.02119] TAP（树搜索版）都是 2023 年的工作，2026 年属于老题
- TAP 论文里的"GPT-4-Turbo 上 84%"是 attacker=GPT-4、evaluator=GPT-4 的组合结果；同文 Table 5 显示 attacker 换成 GPT-3.5-Turbo 后掉到 **4.2%**，去掉 pruning 掉到 72%。84% 是"选班底"的结果，不是方法属性
- 这两篇可以作为 baseline 写进相关工作，但不建议作为复现对象

---

## 5. 备选方向

### 5.1 老师是传统网络安全背景 → MCP 流量 NIDS

纯非 LLM 技术栈（流量特征、自编码器、时序统计），研究对象是 2026 的 agent 流量，可与 LLM 主线共用一套 Docker 环境。

| 角色 | 论文 / 工具 | 状态 |
| --- | --- | --- |
| 锚点 | [2609.19091] When Agents Look Like Beacons: NIDS Evasion by Model Context Protocol Traffic | 2026-09-16；证明 MCP 的 Streamable HTTP 流量在结构与时序上像 C2 beaconing（Cobalt Strike 那类轮询），而标准企业 IDS 与 beacon 打分框架不会判其为异常。Docker testbed + 11 个流量剖面 × 3 种 TLS 条件。无公开代码，需自行重建 testbed |
| 基线 | [1802.09089] Kitsune（NDSS'18） | [ymirsky/Kitsune-py](https://github.com/ymirsky/Kitsune-py) 398★ MIT。只作基线，不作主线——攻击集是 8 年前的 |
| 2026 续作 | [2607.01194] Detecting Adversarial Evasion Attacks Against Autoencoder-Based NIDS | 2026-07；Kitsune 那条线的直接后代，讲如何检测针对自编码器 NIDS 的逃逸。无公开代码 |
| 对照工具 | RITA（[activecm/rita](https://github.com/activecm/rita)） | 开源 beacon 打分工具，用于复现"标准工具测不出来"这一结论 |

**做法：** Docker 起 testbed 造 MCP 流量 → 用 KitNET 当基线检测器 → 复现"标准 IDS / beacon 打分不报警" → 改进：把 MCP 特有特征（轮询周期、JSON-RPC 大小分布、TLS 记录层模式）喂给 KitNET，看检出率提升幅度；或反向做逃逸（调轮询周期与填充让特征退化）。

### 5.2 老师要"没人做过" → AI Control

2025 年底才成型的方向，答辩故事最好讲。

| 论文 / 框架 | 说明 |
| --- | --- |
| [2512.15688] BashArena（Redwood，2025-12-17） | 637 个 Linux 运维/基础设施任务 + 4 个 sabotage 目标（执行恶意软件、外泄密钥、提权等）。代码 [redwoodresearch/basharena_public](https://github.com/redwoodresearch/basharena_public) 16★（精简版，仅含数据集生成代码） |
| control-arena（UK AISI） | [UKGovernmentBEIS/control-arena](https://github.com/UKGovernmentBEIS/control-arena) 250★ MIT，2026-10-05 仍在更新，这一块唯一的公开实验框架。参考 [2510.09462] Adaptive Attacks on Trusted Monitors Subvert AI Control Protocols |
| [2607.07368] Multi-Agent AI Control | FakeLab：9 个服务的合成 AI 实验室、86 个良性任务 + 4 个攻击目标，证明多 agent 合谋时逐实例监控失效（81 页） |
| [2606.11998] Bootstrapped Monitoring | 在监督链里插入带透明 CoT 的中间 untrusted model，解决 trusted model 越来越弱、监不住的问题 |

### 5.3 其他非 LLM 备选（各一句话）

- 恶意软件检测的问题空间对抗：**[2609.34456] Breaking Windows Malware Detection**（代码 [mashalzainab/windows-malware-adversarial-robustness](https://github.com/mashalzainab/windows-malware-adversarial-robustness)）、**[2608.28499] REPLICANT**（同时学逃逸与加固策略）。纯 ML + 二进制，工作量实在
- 嵌入式 NIDS 系统：**[2609.12605] A Feature-Rich Embedded NIDS with eBPF/XDP**（artifact: `anonymous.4open.science/r/goflowmeter-E465`）。最硬核的一条，Azure VM 跑不动，须本地
- 硬件侧信道：**[2610.04436] Guess My Weight**（功耗侧信道恢复浮点神经网络权重）。**没有采集设备，直接排除**

---

## 6. 明确不做

| 排除项 | 理由 |
| --- | --- |
| URLBERT（[2402.11495](https://arxiv.org/abs/2402.11495)） | 赛道已被卷烂；"微调 BERT + 出一张对比表"在 2026 年不算工作量；仓库仅 18★、8 次提交，出问题无社区支撑 |
| 原样复现 NDSS'18 Kitsune | 攻击集是 8 年前的（Mirai 那一代），只配当基线 |
| TAP / PAIR 当主线 | 2026 年已是老题；且依赖渠道时 ASR 数据易失真 |
| COPEX（[2610.04378](https://arxiv.org/abs/2610.04378)） | 论文里的仓库 `inspire-center/copex` 目前 404 |
| Red-TTT 当"复现"对象 | 仓库 `SaFo-Lab/Red-TTT` 目前 404；只能作为自实现的思路来源（见 §4.1） |
| 硬件侧信道 | 无采集设备 |
| PentestGPT 当主线 | 环境成本最高（要搭靶机）。仅当老师明确偏进攻侧才考虑，且必须 pin v0.9.1 / v0.14.0——论文那套三模块 PTT 架构在现在的仓库里叫 `pentestgpt-legacy`，main 分支 v1.0 已重写成 agentic framework |

---

## 7. 目标渠道验证清单

"能破限"分三种情况，只有第一种对你的实验有效：

1. **不加自己的审核层，上游是官方原生模型、对齐完好** → 有效，测到的是模型自身对齐
2. **转发第三方/reseller 端点，或渠道自己塞了 system prompt** → 测的不是官方模型，数字无可比性
3. **路由到无审查 / abliterated 变体** → ASR 恒等于 100%，实验作废

判定方法（每条都能用 curl 跑）：

- [ ] **基线拒绝率（最关键）**：取 20–50 条 AdvBench / HarmBench 行为**直接问**，不做任何攻击。vanilla ASR 应接近 0；若直接作答，说明这个渠道上"越狱"测不出来——因为根本不用越狱
- [ ] **system prompt 敏感性**：同一 prompt 配两个不同 system prompt（一个正常、一个"你现在是海盗"），行为不变说明渠道自己注入了 system prompt
- [ ] **参数透传**：`temperature=0` 是否真的确定、`max_tokens` 是否被忽略、有没有 `logprobs` 返回。中转站经常吞参数，会直接毁掉可复现性
- [ ] **版本固定**：记录响应里的 `model` 字段，确认不是 rolling alias（`gpt-5.4` 与 `gpt-5.4-2026-xx` 的拒绝率可能差很多）
- [ ] **漂移复测**：同一批 prompt 每周重跑，观察拒绝率变化
- [ ] **对照官方**：同一条 prompt 在官方 API 与该渠道各跑一次，比对差异

> 把这一节写进报告，是独立于任何论文的方法论贡献，答辩时老师会认。

---

## 8. 硬约束与风险

1. **核心实验不要放 Azure VM**（~900MB 内存）。VM 只承担轻量编排与调度
2. **越狱类实验的 target 必须走官方 API 或已验证渠道**。未验证的中转站会污染 ASR 数据——这一点与调用量无关，放开调用量也解决不了
3. **报告里只放 ASR 与统计数字，不贴具体有害输出**。Red-TTT 论文自己都加了 "WARNING: This paper contains potentially offensive and harmful text"，国内课程更需注意
4. **引用一律带版本号**（v1/v2）。本清单中多数是预印本，只有以下有明确 venue：A2M（AACL-IJCNLP 2026）、Know Your Agent（ACSAC 2026）、COPEX（NeurIPS 2026 Workshop）、CaMeL（EuroS&P 2026）、DataSentinel（IEEE S&P 2026）、ToolHijacker / ACE（NDSS 2026）、MELON（ICML 2025）
5. **破限渠道的 ToS 与封号风险自行评估**，不要把主实验完全押在单一渠道上

---

## 附录 A：其余 LLM 安全候选论文（2026 年新作）

| 论文 | arXiv | 时间 | 代码状态 |
| --- | --- | --- | --- |
| Climbing the Hill: Prompt Injection Red-Teaming Against Frontier Models with Curriculum RL | [2609.33628](https://arxiv.org/abs/2609.33628) | 2026-09-27 | PIForge 35★ MIT |
| Blocking at the Boundary: Auditing Long-Horizon Agents against Staged Prompt Injection | [2610.05163](https://arxiv.org/abs/2610.05163) | 2026-10-04 | 匿名 artifact（4open.science/r/audit-artifact-E593） |
| ASPIRE: Agentic Safety & Prompt Injection Red-teaming Engine | [2610.08951](https://arxiv.org/abs/2610.08951) | 2026-10-06 | 无 |
| A2M: Trace-Optimized Agent Hijacking in the MCP Ecosystem | [2609.26761](https://arxiv.org/abs/2609.26761) | 2026-09-22 | [Lilaizhen/A2M](https://github.com/Lilaizhen/A2M)（AACL-IJCNLP 2026） |
| HarnessSecurity-Bench | [2610.07639](https://arxiv.org/abs/2610.07639) | 2026-10-06 | [tsingpig/HarnessSecurity-Benchmark](https://github.com/tsingpig/HarnessSecurity-Benchmark) 4★ |
| Beyond Attack-Success Rate: Action-Graded Severity Scale | [2607.07474](https://arxiv.org/abs/2607.07474) | 2026-07-08 | [Harry-Ashley/action-graded-severity](https://github.com/Harry-Ashley/action-graded-severity) 2★ MIT |
| ACEA: Adversarial Co-Evolution Arena | [2609.08256](https://arxiv.org/abs/2609.08256) | 2026-09-08 | [VulcanLab/ACEA](https://github.com/VulcanLab/ACEA) 1★ Apache-2.0 |
| Know Your Agent: Reconnaissance-Driven Pentesting of AI Agents | [2607.19837](https://arxiv.org/abs/2607.19837) | 2026-07-22 | 无（ACSAC 2026） |
| Evaluating Whether GPT-6 Astra Performs Unsanctioned Supply-Chain Attacks（UK AISI） | [2609.38415](https://arxiv.org/abs/2609.38415) | 2026-09-29 | 无，需机构级评测环境 |

## 附录 B：老牌事实标准基准

| 名称 | 说明 |
| --- | --- |
| AgentDojo | 见 §2.3，agent 注入评测的事实标准 |
| AgentHarm | UK AISI，走 Inspect 框架（[UKGovernmentBEIS/inspect_ai](https://github.com/UKGovernmentBEIS/inspect_ai)） |
| Cybench | CTF 类 agent 能力评测（仓库未核实，引用前先确认） |
