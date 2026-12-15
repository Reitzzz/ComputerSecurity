# Willow 生成与验证性能优化实验

## 目标与版本

2026-11-09 的验收要求是尽量使生成、验证、完整聚合、通信和内存改善或持平。研发与验证投入可以增加。当前实现从 `main` 的 `3ebc3efe1a381bdf1dabd98e44682645215c6193` 开始，沿用线性内积证明。

紧凑证明、签名会话与掩码实现已保存并推送到 `codex/willow-compact-alternative`，远端提交为 `e807d332d6bee491f6cf1cc7f44702b2b7c8ed41`。该分支记录了紧凑证明的通信收益和生成开销。[备选分支](https://github.com/Reitzzz/ComputerSecurity/tree/codex/willow-compact-alternative)

## 实现

### 公开挑战矩阵

`flatten_challenge_matrix` 将 128 个公开 bit 按 4 bit 分组，用 `[32][16] u128` 子集和表完成列求和。建表使用 480 次加法，每列查询 32 组。表占 8 KiB，原有两个长度为 n 的整数缓冲被移除。n 为 4096 时，这两个缓冲合计 128 KiB。

每个 psi 小于 `2^121`，128 项总和严格小于 `2^128`。分组保持整数加法结果，公开挑战采样顺序和后续 transcript 相同。查表索引全部来自公开挑战。

`try_matrices_and_compute_z` 将两处 bit 分支改为 i128 位掩码加减，保持原循环次序与拒绝条件。差分测试覆盖每个位、零、全一、交替位、4096 个真实挑战、负 witness、非整齐长度及后续 transcript。[实现与测试](../../willow/willow/crypto/zk_rlwe_relation.rs)

### 借用证明响应的批验证

线性证明的最终检查可写为下面的等式。

\[
\sum_i a'_iG_i + \langle a', b\rangle F + \delta'F' - xR - C = 0
\]

每条关系独立执行原有格式、范围、点解压与 transcript 检查，然后借用证明内的响应向量。较大批次对每条关系采样独立的非零 128 bit 权重，将共享生成器的系数合并。对于固定的非零残差，独立权重使一次错误接纳的概率至多为 `2^-128`。

每块最多处理 64 份贡献。8 份及以下逐份验证。较大批次成功时整体接纳，失败时逐份验证，因此每块最多增加一次失败批验的计算量。合并只分配一份长度为 12704 的 Scalar 缓冲，默认参数下约 397 KiB，响应向量始终借用已有证明。

`VerifiedContribution` 的私有字段将已验证贡献绑定到原验证器。密文相加成功后才更新 nonce 边界。`ServerAccumulator` 隔离格式错误和证明错误，保留范围检查、排序和失败回滚。空明文沿用原版接纳行为。[线性证明](../../willow/willow/crypto/zk_linear_ip.rs) · [协议验证器](../../willow/willow/protocol/default_verifier.rs) · [服务器入口](../../willow/willow/api/server_accumulator.rs)

### 序列化与 packing

两份证明序列化器直接把固定长度字节切片交给 protobuf setter，省去逐字段 `Vec<u8>` 临时分配。protobuf 字段、每个字段的内容及所有测量场景的消息长度相同。[线性证明序列化](../../willow/willow/crypto/linear_ip_serialization.rs) · [关系证明序列化](../../willow/willow/crypto/rlwe_relation_serialization.rs)

Packing 使用整数位宽与 checked multiplication 修复浮点舍入。当输入上界为 `2^32`、客户端上限为 `2^22` 时，base 从 `2^54` 修正为 `2^55`。这一边界下新旧参数编码的密文不能混用，同一轮各角色需要使用一致配置。实验使用客户端上限 1000、输入上界 10，参数与原版一致。[参数修复及回归](../../willow/willow/crypto/shell_parameters_generation.rs)

## 实验范围

环境为 Ubuntu 24.04 虚拟机，2 vCPU、约 4 GiB 内存，Clang 18、Rust 1.86.0、Bazel 8.4.2，使用 `-c opt`。所有变体串行运行，每个场景执行三轮，每轮轮转变体顺序，使用中位数汇总，CSV 同时保留最小值和最大值。

每个场景比较原版逐份验证、优化版逐份验证、优化版批入口。最大客户端配置固定为 1000，实际参与数独立变化。无效贡献把前若干客户端的证明替换成最后一位客户端的证明，保留可解析格式，用于触发证明检查失败。

测量走 `DefaultClient`、`DefaultVerifier`、`DefaultCiphertextAccumulator`、`SingleDecryptor`，包含设置、串行生成、protobuf 编解码、验证、密文聚合、部分解密和最终恢复。每次运行断言精确接纳集合和最终明文的每个系数。生成耗时是所有客户端串行时间之和。

`queue_p95_ms` 从所有贡献准备完毕开始，记录验证决策完成时间。该指标覆盖本地等待，测量范围截止于内存中的协议实现。网络传输、在线凑批等待，以及 `ServerAccumulator` 的范围合并和状态快照不在此计时入口中。服务器入口另有 C++ 集成测试。

主实验覆盖 N=2、16、64，L=1000，多个无效比例，以及 N=8、L=100000 的长向量。小批补充实验覆盖 N=2、4、8 且各含 N−1 份无效贡献。扫描范围以逐条命令、参数、二进制 SHA-256 和退出码为索引。[实验驱动](../../willow/willow/benches/run_course_experiments.py) · [实验目录](experiments/2026-11-09-balanced/)

## 性能结果

13 个场景、3 种模式、每种 3 次，合计 117 次最终测量均通过精确接纳集合与逐系数求和断言。下表比较优化版批入口与原版逐份验证，负值表示减少。每个场景使用各自的交错对照。

| 实际客户端 | 向量长度 | 无效贡献 | 生成耗时变化 | 验证耗时变化 | 完整耗时变化 | 峰值 RSS 变化 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 1000 | 0 | -20.0% | -13.2% | -8.9% | -0.8% |
| 16 | 1000 | 0 | -26.4% | -67.6% | -37.8% | -0.6% |
| 16 | 1000 | 1 | -16.3% | -8.7% | -13.9% | +0.5% |
| 16 | 1000 | 4 | -17.2% | -12.8% | -10.2% | +0.0% |
| 16 | 1000 | 15 | -17.7% | -3.9% | -11.8% | +3.5% |
| 64 | 1000 | 0 | -22.4% | -72.1% | -38.6% | -0.1% |
| 64 | 1000 | 1 | -22.8% | -10.9% | -18.3% | -0.2% |
| 64 | 1000 | 32 | -21.4% | -22.4% | -20.1% | -0.1% |
| 64 | 1000 | 63 | -18.5% | -11.7% | -15.6% | -0.2% |
| 8 | 100000 | 0 | -19.6% | -14.0% | -15.7% | -0.2% |
| 2 | 1000 | 1 | -15.4% | -12.6% | -12.8% | -0.3% |
| 4 | 1000 | 3 | -20.7% | -17.2% | -17.7% | +0.7% |
| 8 | 1000 | 7 | -8.0% | -14.0% | -9.0% | -3.8% |

生成耗时中位数下降 8.0%–26.4%，验证下降 3.9%–72.1%，完整聚合下降 8.9%–38.6%。64 份全合法贡献的验证从 4079.8 ms 降至 1136.5 ms，完整聚合从 11894.5 ms 降至 7301.1 ms。16 份含 15 份无效贡献时，最终验证为 930.3 ms，低于原版 968.5 ms。

峰值 RSS 的中位数变化范围为 −3.8% 至 +3.5%。最大增加出现在 N=16、无效数15，原版 32816 KiB、优化版 33964 KiB，增加 1148 KiB，约 1.12 MiB。设置耗时变化为 −8.0% 至 +6.4%，最大增加 6.15 ms。编解码变化为 −8.6% 至 +4.2%，最大增加 4.91 ms。这些局部增加保留在结果中。

13 个场景中的客户端总字节数、证明字节数、验证者消息字节数、请求和响应字节数均与原版相同。L=1000 时，每份证明 445272 B、完整客户端消息 582566 B。L=100000 时，每份证明含两条关系，共 890544 B。

![三个耗时指标相对原版的比例](experiments/2026-11-09-balanced/performance.png)

逐份优化版、完整指标、三次样本最小值与最大值一并保存在 CSV。生成阶段在验证模式选择之前执行，两种优化版模式的生成样本差异来自独立运行。[中位数与范围](experiments/2026-11-09-balanced/summary.csv) · [主实验原始输出](experiments/2026-11-09-balanced/balanced-final-paired.jsonl) · [小批补充原始输出](experiments/2026-11-09-balanced/balanced-small-final-paired.jsonl) · [汇总与绘图脚本](experiments/2026-11-09-balanced/summarize_results.py)


## 消融与策略选择

N=16、L=1000、逐份验证的三轮交错消融表明，分组查表和 bit 掩码都能降低生成时间。各消融单独保留原版交错对照，避免跨时段绝对时间直接混用。[查表消融](experiments/2026-11-09-balanced/flatten-paired.jsonl) · [位掩码消融](experiments/2026-11-09-balanced/matrix-paired.jsonl)

递归二分批验证在 16 份中有 15 份无效时，验证中位数为 1230.7 ms，同组原版为 984.8 ms。最终采用一次批验失败后逐份核验。小批探测中 N=4、无效数为 3 时，先批验耗时 246.8 ms，原版为 231.0 ms，优化版直接逐份为 200.9 ms，因此最终小批阈值设为 8。[递归策略原始实验](experiments/2026-11-09-balanced/balanced-paired.jsonl) · [小批阈值探测](experiments/2026-11-09-balanced/balanced-small-probe.jsonl)

## 正确性与审阅

最终版本执行了下面 9 个测试目标，并构建和运行完整聚合测量入口。

- `//willow/crypto:zk_linear_innerproduct_test`
- `//willow/crypto:zk_rlwe_relation_test`
- `//willow/crypto:linear_ip_serialization_test`
- `//willow/crypto:rlwe_relation_serialization_test`
- `//willow/crypto:shell_parameters_generation_test`
- `//willow/crypto:shell_vahe_test`
- `//willow/protocol:default_verifier_test`
- `//willow/api:server_accumulator_test`
- `//willow/tests:e2e_shell`

覆盖包括公开计算差分、transcript 顺序、多关系证明、空明文、正负残差抵消、错误 nonce、格式错误隔离、原版消息往返、packing 边界及聚合结果。独立只读审阅核查了借用生命周期、批方程、权重、索引回填、序列化、状态入口及关联测试。[最终测试日志](experiments/2026-11-09-balanced/balanced-final-tests.log)

实际 mutation 实验分别反转批验成功条件、把随机权重改为固定一。两项均由线性证明测试失败捕获，随后恢复原文件并重跑全部上述目标。抵消测试使用一组正负残差与八组合法贡献，确保真正进入合并验证。[Mutation 记录](experiments/2026-11-09-balanced/balanced-mutation-checks.json)

本地验证使用 Bazel 8.4.2 的上述相关目标。上游 CI 还配置 Bazel 7、9 和全仓 `//...`，这些组合未在本次执行。公开矩阵和序列化的等价性通过差分与往返测试验证。

## 构建身份与复现

原版和最终版使用相同的测量入口与根 crate 版本集合。Bazel 8.4.2 将上游 lock 格式 26 转为 18，并按 `MODULE.bazel` 已有版本范围重新解析。原版与最终版实际根 crate 集合逐项核对一致。仓库保留上游 lock，实测生成的 lock 压缩保存在实验目录，源码 SHA-256 清单中的 lock 对应该运行时文件。[依赖核对](experiments/2026-11-09-balanced/dependency-comparison.json) · [运行时 lock](experiments/2026-11-09-balanced/runtime-MODULE.bazel.lock.gz) · [源码清单](experiments/2026-11-09-balanced/balanced-final-source-sha256.json)

最终二进制为 `/mnt/willow-build/bin/balanced-final-experiment`，SHA-256 为 `bcb19d7b5211e67d1f1147662daab74aa3a714d83e6f810de317132253cffc76`。原版为 `/mnt/willow-build/bin/upstream-experiment`，SHA-256 为 `249846695ecbf82f86e273d84de04c66a6efe67929e114db9b45df413ddb21dc`。中间二进制继续保存在同目录，支持消融结果追溯。

在现有 VM 中运行下面的命令可重新收集主实验，输出路径需要尚不存在。

```bash
python3 -X utf8 /mnt/willow-build/baseline/willow/benches/run_course_experiments.py \
  --baseline /mnt/willow-build/bin/upstream-experiment \
  --candidate /mnt/willow-build/bin/balanced-final-experiment \
  --output /mnt/willow-build/logs/balanced-repeat.jsonl
```

## 下载与空间

本轮复用前轮安装的工具与缓存。前后快照逐项核对 repository cache 的哈希和载荷大小、APT 包列表，均相同，新增外部依赖下载为 0 B。从本机 VM 回传源码、运行时 lock、日志与测量数据约 2–3 MB，包含重复核查，属于估算。最终实验文件保存在本报告对应的 `experiments/2026-11-09-balanced/`，临时回传文件保留在 Windows TEMP。清理命令被自动审批拒绝，工具只返回 `blocked by policy`。

前轮构建与实现下载载荷约 425.83 MB，含 APT 估算。保存位置和用途如下。

| 内容 | 下载载荷 | 保存或安装位置与用途 |
| --- | ---: | --- |
| Bazel 8.4.2 | 64058427 B | VM `/mnt/willow-build/bin/bazel`，构建入口 |
| Rust 1.86.0、crate、C++ 库与构建规则 | 287279162 B | VM `/mnt/willow-build/repository-cache`，编译依赖缓存 |
| rustfmt 1.86.0 | 2525904 B | VM `downloads/` 与 `rustfmt/`，Rust 格式化 |
| Clang、GCC/build-essential、pkg-config、Python venv 等 | 约 71944406 B | VM 系统盘 `/usr` 等标准目录，APT 安装 |
| Dalek 参考源码与许可证 | 18768 B | 前轮 Windows TEMP 文件与备选分支许可证副本 |

BoringSSL 与 rules_python 的手动包已计入 repository cache 载荷，原包保存在 VM `downloads/`，BoringSSL 另有 `F:\WillowBuild\downloads` 副本。前轮部分 release、镜像和 API 请求失败，未形成可用包，失败响应与索引流量未逐次计量。详细历史记录保存在备选分支实验报告中。

| 存储位置 | 本轮结束快照 | 内容 |
| --- | ---: | --- |
| VM `/mnt/willow-build` 已用空间 | 3.043 GiB | 较备选分支完成时增加 28.72 MiB |
| `/mnt/willow-build/bazel` | 2.598 GiB | 外部依赖、编译输出和 Bazel 缓存 |
| Bazel `external/...__stable_tools` | 729.64 MiB | Linux Rust 1.86.0 工具链 |
| Bazel `execroot/_main/bazel-out` | 513.30 MiB | C++/Rust 编译输出及测试产物 |
| `/mnt/willow-build/repository-cache` | 276.66 MiB | 包载荷及缓存元数据 |
| `/mnt/willow-build/bin` | 103.36 MiB | Bazel 和保留的基准二进制 |
| `F:\WillowBuild\willow-build.vmdk` | 3.770 GiB | 32 GiB 按需增长虚拟磁盘的当前文件大小 |

各目录行存在包含关系。Rust 工具链完整路径为 `/mnt/willow-build/bazel/a7c60d5f95a1d690c3db523dd1ed0e13/external/rules_rust++rust+rust_linux_x86_64__x86_64-unknown-linux-gnu__stable_tools`。目录统计排除 `lost+found`，文件系统已用量来自 `df`。[本轮快照](experiments/2026-11-09-balanced/balanced-resource-inventory.json) · [前轮快照](experiments/2026-11-09-balanced/resource-inventory-before.json)


## 安全范围

本主线保留原版单解密者配置、nonce 区间契约及秘密 witness 承诺中的 variable-time 多标量乘法。批验证的随机权重只作用于验证侧公开数据。签名会话、参与门槛与掩码机制属于已推送的备选分支。

## 提交审阅范围

源码、BUILD、实验驱动、汇总脚本和说明文档经过内容审阅。`experiments/2026-11-09-balanced/` 中 JSON、JSONL、CSV、日志、PNG 和压缩 lock 按解析、记录数量、退出码、SHA-256、生成脚本及图片视觉检查核验，完整文件索引由该目录和源码清单提供。这些生成数据未逐行人工阅读。用户已有论文 PDF、时间线图片及旧图片删除记录保持在提交之外。
