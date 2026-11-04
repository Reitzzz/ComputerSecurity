# Willow 关键性能指标优化调研

日期：2026-11-04。生效条件：当前目标优先改善验证吞吐、客户端计算、在线及端到端延迟，而非只降低内存。本笔记据此调整上一轮的方向排序；[前一轮笔记](WILLOW_REPRODUCTION_RESEARCH_2026-11-04.md)保留环境、构建入口及安全限制证据。

## 1. 结论与推荐

**首选研究“共享生成器的批验证与失败回退”，第二选择是“公开挑战矩阵的分组查表加速”。** 前者直接针对服务端验证吞吐，后者可以同时减少客户端证明生成和验证端的确定性计算。两者分开测量，不在第一版同时叠加。

| 顺序 | 具体改动 | 主要指标 | 代价及限制 |
| --- | --- | --- | --- |
| 1 | 将多份证明的最终验证等式按公共生成器合并；固定批量、最大等待时间，失败后逐份验证 | 合法证明吞吐、P95 判定延迟、服务器总时间 | 成批等待、坏批回退、额外随机校验误差必须计入 |
| 2 | 将公开 128 位挑战掩码的逐位子集和改为 4/8 位分组查表 | `flatten_challenge_matrix` 耗时、证明生成/验证总耗时 | 建表成本及缓存占用；不保证函数级改善等于同倍端到端改善 |
| 辅助 | 公共验证生成器预计算、预生成独立的一次性证明材料 | 冷/热验证时间、数据就绪后的在线延迟 | 技术已存在；初始化、离线成本和复用条件不能隐藏 |

建议题目：**《Willow 安全聚合中面向低延迟的批量证明验证优化》**。

若希望改动更集中、避免引入新的随机批检查，可选：**《基于分组查表的 Willow 证明计算加速》**。这两个题目都比“新增并行”“降低内存”更直接对应关键性能指标，但是否有足够收益须由基线剖析决定。

## 2. 必须先分清论文与代码基线

论文正式版本发表于 CRYPTO 2025；ePrint 页面列出最新修订为 2025-07-09。本轮仍只能读取到封面标为 2024-06-11 的完整 PDF 索引，未获得并核对最新版全文，因此不引用某个旧表格数字作为当前实现的目标。[正式出版页][paper-published] · [ePrint 元数据][paper-page]

固定代码基线为 `google/secure-aggregation@fef1e99f91617268189c56c2373fc2968c2b4d44`。这份 2026 年源码的证明后端与原论文描述有重要差别：

| 对象 | 已核实事实 | 实验含义 |
| --- | --- | --- |
| 所读 Willow 原文 | 描述 Bulletproofs、对数长度证明，并明确讨论批量验证、线性约束和并行 | 这些思路本身不是新颖点；不能只摘录“future work”就认定当前代码未做 |
| 当前 `zk_linear_ip.rs` | 使用 `LinearInnerProductProof`，证明含长度为 `D` 的标量向量；单份验证末尾已经调用 `vartime_multiscalar_mul` | 可优化跨证明公共基的重复工作，不能声称“首次使用 MSM” |
| 当前序列化 | `a_` 中每个 Scalar 转为 32 字节，作为 repeated bytes 保存 | 通信测量必须以当前真实序列化结果为准 |

来源：[所读论文第 5.3、8 节][paper-pdf] · [线性证明实现][linear-ip] · [序列化][serialization] · [protobuf 定义][proto]

从当前维数定义可推导 `D = 3*(n+128)+32`；默认 AHE 环维数 `n=4096` 时，`D=12704`，仅 `a_` 的字节负载就是 `12704*32=406528` 字节，即 397 KiB，尚未包括其他向量、群元素和 protobuf 开销。**这是固定源码的静态长度推导，不是实测网络包大小，也不能与论文某个 KB 数字直接混比。**[证明实现][linear-ip] · [参数定义][parameters]

因此，当前可推进的是“固定官方代码版本的复现与性能优化”。若报告需要复现 2025 论文的具体通信与时间表，还须定位与论文相符的代码 commit、证明后端和参数。把线性长度证明换回原文的紧凑证明属于还原或更换已知设计，不自动成为算法创新。

## 3. 首选：共享生成器的批验证

### 为什么该位置值得测

当前验证路径为协议 verifier 调用 `shell_vahe.rs` 的验证，再进入 RLWE 关系证明和线性内积证明。每份证明保留自己的 transcript、上下文、范围和点检查，最后执行一次群上的 MSM。[协议 verifier][verifier] · [VAHE 包装][vahe] · [RLWE 关系][rlwe] · [线性证明][linear-ip]

其最后等式可写成：

`C = sum(a'_j * G_j) + <a', b> * F + delta' * F' - x * R`

同一参数组的不同证明共享 `G_j`、`F`、`F'`。可以先完成各自的标量及 transcript 计算，再以独立随机权重合并公共基点的系数，只执行一个批量 MSM。按此末尾等式计数，共同基点部分不必在每份证明中重复展开；但逐份计算 `C`、解析、标量运算与上下文检查仍然存在。**减少群运算项数不是已测加速倍数。**

令 `D` 为上述向量维数、`B` 为关系证明数，原末尾 MSM 共处理约 `B*(D+3)` 个标量-点项；合并共享基后，一种直接写法处理 `D+2+2B` 项，包括各证明独立的 `R` 和 `C`。每份的 `C` 构造仍须在原位置完成以保持 transcript；`O(BD)` 的标量准备也没有消失。默认 `D=12704` 支持优先测量这里，但不能据项数比例推导实际速度。

这里的 `B` **不是默认等于客户端数**：`shell_vahe.rs` 对一份贡献可能生成多个关系证明，且按同一个客户端 transcript 顺序处理。组批只能跨完全相同的参数、生成器和证明类型；准备阶段须保持每份贡献的原 transcript 演进顺序。

批验证及固定生成器预计算本来就是 Bulletproofs 的已有技术。其原论文第 6.2 节也保留了与证明数、关系维数相关的标量成本，并未声称整个验证变成对数时间。[Bulletproofs 原论文][bulletproofs]

本课题的具体问题是：**在当前 Willow 后端中，合并多少份验证等式能够改善吞吐，同时控制成批等待和无效证明的回退成本？**

### 第一版保持简单

1. 按同一参数和证明类型组批，冻结本批输入；保持原有解析、transcript、范围、点与 nonce 检查，不把验证函数简单放进线程池当作批验证。
2. 使用固定最大批量 `B` 与最大等待时间 `W`；任一达到就处理，不要求客户端增加交互或一起在线。
3. 批检查成功后，按基线的贡献处理顺序执行 nonce 检查并更新聚合状态；一份贡献的全部关系证明必须通过后才能接纳。若实验采用预先排序的 nonce，基线也采用相同排序，不能仅给优化版重排。
4. 批检查失败时，用原有单份验证器逐份定位无效贡献，再以相同顺序接纳合法项，不永久丢弃整批。能复用的已准备公共计算可复用，不能因此跳过检查。

先比较固定策略。只有其吞吐与等待取舍清楚后，再研究依据公开队列状态和实测批处理成本选择 `B`；自适应策略不是首轮必需。二分定位也只作为后续对照：低无效率时可能有利，高无效率时会反复计算，不能预先宣布优于逐份回退。

Tari 的官方 Bulletproofs+ RFC 描述了“独立随机权重、公共生成器系数合并、批失败后逐份或二分定位”的相同方法家族。它可供实现思路参考，但不是可直接替换 Willow 证明系统的库或安全论证。[Tari RFC 的 Batch verification 节][tari]

### 随机批校验的安全核算

不能直接相加各证明等式，否则错误残差可能互相抵消。应在输入固定后，从可靠随机源独立采样每份证明的非零权重。

对素数阶为 `r` 的群，若各输入残差已经固定且至少一个非零，独立均匀非零权重的随机线性组合偶然为零的概率至多为 `1/(r-1)`：固定其他权重后，至多一个权重能使该等式成立。执行 `Q` 次此类检查时，可用联合界记为不超过 `Q/(r-1)`。这是该批检查的代数误差核算，须与原证明的错误概率一起记录，**不是完整 Willow 安全证明，也不是严格逐比特等价的验证器**。

保持输入冻结、权重不可预知、合法群元素及全部原有验证条件，才适用该说明。实现的采样方法须满足该均匀非零假设，或另行计入采样偏差，不能仅凭随机函数名称套用精确概率界。不用固定小权重、不复用可预知权重、不凭批通过跳过范围验证；不以降低原安全参数换速度。

nonce 区间及“通过验证后才累计”的原有契约不变。无效贡献不能提前扩展 nonce 区间而影响后续合法项；坏批回退后的接纳集合和顺序应与原逐份验证一致，不能只比较最后一个总和。[现有 verifier 的状态更新][verifier]

## 4. 第二选择：公开挑战矩阵的分组查表

### 明确的算法对象

`zk_rlwe_relation.rs` 中 `flatten_challenge_matrix` 对公开二进制矩阵与公开挑战向量计算子集和；挑战使用 `u128` 并截去高 7 位。它在证明生成和验证路径都会运行，与含秘密 witness 的采样、拒绝重试代码不是同一个优化对象。[RLWE 关系实现][rlwe]

对 128 位掩码 `m`，目标计算为 `sum(psi[i] for each set bit i of m)`。把 128 个位置分成宽度为 `w` 的组，给每组计算全部 `2^w` 个子集和，再按该掩码的组值查表相加，得到完全相同的整数结果。

| 分组宽度 | 表项数量 | 以 u128 存表的有效负载 | 每个 128 位掩码查表次数 |
| --- | --- | --- | --- |
| 4 bit | `32*16` | 8 KiB | 32 |
| 8 bit | `16*256` | 64 KiB | 16 |

表可通过逐项增加一个元素递推生成；建表本身也消耗运算，必须计时。每项 `psi < 2^121`，完整子集和至多为 `128*(2^121-1) < 2^128`，所以在当前挑战域内可用 u128 精确求和，不需要改变模数或截断语义。这是由当前代码边界推导的正确性条件，不应外推到任意更大挑战值。

这属于 Four Russians / Mailman 一类有限字母表矩阵计算方法的定制应用。Liberty 与 Zucker 的原文讨论精确的有限字母表矩阵-向量乘法，也指出访存模式会影响实际收益。[作者原文][mailman] · [正式出版信息][mailman-published]

### 安全与性能边界

- 查表索引及表值只来自当前函数的公开挑战和公开矩阵；不将此方式直接搬到依赖秘密 witness 的 `try_matrices_and_compute_z` 等路径。
- 保持原矩阵、挑战生成、位序、transcript 和结果布局，不能为了提速改变随机分布。
- 比较原逐位算法、遍历置位算法、4 bit 表、8 bit 表；8 bit 查表较少但表更大，不预设一定更快。
- 保留函数级与完整证明/验证两级指标。若该函数原本仅占很小比例，不把局部加速写成协议主要提升。

测试应对实际原函数与优化函数做差分比较，覆盖零掩码、全一掩码、每个单独置位、交替位、随机矩阵及最大合法挑战；再验证实际生成的证明仍被原验证器接受、无效证明仍被拒绝。这一方案不引入随机批校验的新误接受事件，更适合范围集中的课程实现。

## 5. 客户端计算与通信还能怎么做

**证明预生成可以缩短数据就绪后的在线延迟，但不等于减少总计算。** 原论文已提出随机秘密对应证明可在数据产生前准备；使用独立一次性材料，并同时报告离线成本和材料消耗，不能重复使用秘密随机性或把预计算藏在计时之外。[所读 Willow 原文第 8.1 节][paper-pdf]

**MSM 预计算是配套工程优化，不是新算法。** 当前依赖锁定 `curve25519-dalek 4.1.3`，且单份验证已使用 variable-time MSM。该版本已有 `VartimeRistrettoPrecomputation`，通过 `VartimePrecomputedMultiscalarMul` 支持静态与动态基点混合计算，无须为此新增密码库。其内部采用预计算 Straus，不能假设在 `D=12704` 时一定优于现有直接 MSM 后端；须比较初始化、冷/热运行、摊销次数与内存。预计算仅针对公开验证输入，不据此扩展秘密证明路径中的 variable-time 操作。[依赖锁定][module] · [现有单份验证][linear-ip] · [4.1.3 类型实现][dalek-ristretto] · [4.1.3 trait 及公开输入约束][dalek-trait]

**通信量暂不作为最小改动主线。** 现有 KAHE 已有分块编码和参数选择；紧凑证明、不同 packing 或量化方案必须分别检查其与原论文已有设计、正确性范围及输入语义的关系。[KAHE 编码][kahe] · [参数生成][parameters-generation]

具体排除：

- 把当前线性长度证明改成对数长度后端：可能降低通信，但属于更换证明实现、恢复已知紧凑设计，需要重新核对安全兼容性，不是当前低风险算法改动。
- 减少噪声、降低模数或放松检查：不能作为性能优化。
- 梯度量化、稀疏化：可能改变精确求和与学习效果，需要新增效用实验，不满足只用任意整数向量即可完成当前验证的范围。
- 为压缩证明引入跨客户端交互：会改变 one-shot 客户端契约。

WillowFold 已通过不同证明技术研究轻量验证和存储；Lighthouse 进一步研究服务器与委员会的通信。这些是相关协议，不是给当前验证函数换几行就能获得的等价优化，也不能把其摘要倍数作为本课题收益。[WillowFold][willowfold] · [Lighthouse][lighthouse]

## 6. 最小实验：关键指标而不是单一微基准

**先剖析，后选一条主线。** 在受支持的单解密者配置下，记录证明生成、关系准备、最终 MSM、解密和序列化各阶段时间。原测试与 benchmark 的参数上限不等于真实客户端数，其输入库存与设置阶段的计时口径见前一轮笔记。

| 对照 | 必须控制 | 主要输出 |
| --- | --- | --- |
| 原逐份验证 vs 固定批+逐份回退 | 相同有效/无效证明、参数、线程数、输入到达序列 | 合法证明/秒、每份 CPU 时间、P50/P95 判定延迟、坏批定位成本 |
| 不同 `B`、`W` | 同一公开到达 trace，包含低负载、持续负载与突发 | 成批等待、排队时间、总时间、正常贡献保留集合 |
| 逐位 vs 置位遍历 vs 4/8 bit 查表 | 相同真实函数输入与挑战生成 | 建表+计算总时间、完整 prove/verify 时间、额外内存 |
| 原版 vs 单点改进版端到端 | 相同 actual clients、向量长度及成功标准 | 设置时间、在线时间、完整流程时间、通信字节数、正确性 |

指标定义固定如下：吞吐同时报“关系证明/秒”和“被接纳的合法贡献/秒”；P95 从贡献到达开始计至接纳或拒绝，包含排队和成批等待；另报固定客户端集合的聚合完成时间。跨线程方案须固定核心数并报告总 CPU 时间，不能把多用计算资源算作算法提速。批验证不降低客户端上传字节或证明生成时间；查表不改变消息大小，但可能改善证明生成和验证的共同计算阶段。

首轮只在一个可运行参数配置上比较 `B=1,4,16,64` 的全合法稳态吞吐，再依据实测处理时间设置两个等待上限，比较低负载与突发。查表则先独立比较原版、置位遍历、4 bit、8 bit，建表包含在时间内。只有改进在完整验证或证明时间上超出重复运行波动，才扩展客户端数、向量长度和异常比例；不同时铺开所有组合。若最终 MSM 占比低、或成批等待抵消吞吐收益，就转向第二选择，而不是继续堆叠调度策略。

先测全合法批，再测少量和集中无效证明，最后测高无效率；同时保留格式错误、范围失败和最终等式失败等不同错误类型，不能只用一种容易提前拒绝的坏输入代替验证压力。

批验证验收需包含：合法项无永久丢失；错误 nonce、错误上下文、无效点、篡改关系均被原检查处理；批失败时不污染聚合状态。查表验收需包含实际函数精确相等和完整证明验证。

实验中的超时、OOM、合法吞吐下降及没有提升的点都应记录。仅有“MSM 群项变少”或“逐位操作变少”不算性能优化完成；必须在至少一个目标工作负载上测到关键指标改善，并报告其成本。

实现后先运行对应改动附近的官方 Bazel 目标：`//willow/crypto:zk_linear_innerproduct_test`、`//willow/crypto:zk_rlwe_relation_test`，涉及 VAHE 批处理再增加 `//willow/crypto:shell_vahe_test` 与 `//willow/tests:e2e_shell`。通信测量涉及的序列化目标为 `//willow/crypto:linear_ip_serialization_test`、`//willow/crypto:rlwe_relation_serialization_test`。这些是已查明的后续验证入口，本轮没有运行。[官方测试目标][crypto-build]

## 7. 执行记录和结论边界

本轮继续在线读取官方源码、论文与算法作者材料；没有下载到本机、安装依赖、运行 Willow 基线或实现上述改动。没有新增本地论文/源码/数据文件；连接器服务侧传输量未提供。终端查询 GitHub 提交历史先遇到 DNS 失败，提权重试因工具审批解析错误未执行，没有取得或保存响应；因此未核实证明后端变更的时间与原因。

核查范围是固定 commit 中的证明与验证调用链、序列化、公开挑战计算，以及 Willow、Bulletproofs、WillowFold、Lighthouse、Tari RFC 和 Mailman 原始材料。不据此宣称全领域新颖性或完成安全审计。当前实现的单解密者参数限制、WillowFold 指出的原证明问题仍须保留在报告中；本次性能方向不声称修复它们。

未执行项：编译、单元测试、实际关键路径剖析、真实通信测量、任何速度或延迟收益验证；仍未取得并核对 2025-07-09 版 Willow 完整 PDF。当前推荐的是由源码定位支持的实验方案，不是已测结果。

[paper-published]: https://link.springer.com/chapter/10.1007/978-3-032-01913-4_9
[paper-page]: https://eprint.iacr.org/2024/936
[paper-pdf]: https://eprint.iacr.org/2024/936.pdf
[bulletproofs]: https://eprint.iacr.org/2017/1066.pdf
[tari]: https://rfc.tari.com/RFC-0181_BulletproofsPlus
[mailman]: https://cs.yale.edu/homes/el327/papers/mailmanAlgorithm.pdf
[mailman-published]: https://doi.org/10.1016/j.ipl.2008.09.028
[willowfold]: https://eprint.iacr.org/2026/264
[lighthouse]: https://www.usenix.org/conference/usenixsecurity26/presentation/garg-sanjam
[linear-ip]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/willow/crypto/zk_linear_ip.rs
[rlwe]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/willow/crypto/zk_rlwe_relation.rs
[vahe]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/willow/crypto/shell_vahe.rs
[verifier]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/willow/protocol/default_verifier.rs
[serialization]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/willow/crypto/linear_ip_serialization.rs
[proto]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/willow/proto/zk/proofs.proto
[parameters]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/willow/crypto/shell_parameters.rs
[parameters-generation]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/willow/crypto/shell_parameters_generation.rs
[kahe]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/shell_wrapper/kahe.cc
[module]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/MODULE.bazel
[crypto-build]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/willow/crypto/BUILD
[dalek-ristretto]: https://github.com/dalek-cryptography/curve25519-dalek/blob/curve25519-4.1.3/curve25519-dalek/src/ristretto.rs
[dalek-trait]: https://github.com/dalek-cryptography/curve25519-dalek/blob/curve25519-4.1.3/curve25519-dalek/src/traits.rs
