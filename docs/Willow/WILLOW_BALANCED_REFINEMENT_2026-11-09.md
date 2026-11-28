# Willow 均衡分支的 CRT 与验证优化

2026-11-15 已完成当前格式化构建的性能补测、同轮原版对照及参数范围验证。当前汇报使用最终构建报告，下文保留 2026-11-09 的实测版本和分项实验。[最终构建报告](WILLOW_FINAL_RESULTS_2026-11-15.md)

本轮从 `codex/willow-balanced-baseline@6370203` 继续开发。在 UbuntuServer1 上，18 个场景、两版本各 6 次的交错实验全部完成。相对上一版 dense-wire，生成中位耗时下降 6.12%～25.75%，验证下降 3.01%～50.39%，完整聚合下降 4.93%～29.03%。每次执行精确接纳集合和逐系数明文和断言。通信字节数逐项持平。

峰值 RSS 中位数在 16 个场景下降，两个长输入场景分别增加 44 KiB 和 276 KiB。setup 和编解码存在局部上升，具体数值及补测在下文记录。

## 实现

CRT 导出先用既有 Montgomery 算法计算 `a_i * (Q/q_i)^(-1) mod q_i`，再乘以 `Q/q_i`。每个乘积小于 Q，累计时通过比较 `Q - term` 做条件减法，避免宽整数加法溢出。原实现每个系数执行的多次 uint256 除法被移除，系数直接写入输出缓冲。保留 NTT 转换、多模数和 128 位溢出错误行为。[实现](../../willow/shell_wrapper/shell_types.cc) · [差分与边界测试](../../willow/shell_wrapper/shell_types_test.cc)

生成证明时，r、e、v 的承诺使用一个 MSM，随机盲化项仍按原顺序抽取并求和，见证向量直接供后续线性证明使用。线性证明的随机掩码承诺和内积承诺合并为一次 MSM，省去中间点的压缩、解压和一次额外点乘。对规范标量中第 252 位为一的值，将负号移到生成元上，使短负见证使用短正标量。该变换满足 `aG = (-a)(-G)`。群元素和 transcript 输入保持代数等价。[RLWE 生成](../../willow/willow/crypto/zk_rlwe_relation.rs) · [承诺与线性证明](../../willow/willow/crypto/zk_linear_ip.rs)

批量验证先进行一次合并检查。失败且贡献数超过 16 时，随机抽查最多两个不同贡献，遇到无效贡献便逐份验证，并复用抽查结果。抽查通过时检查两个半批，一边有效就继续定位另一边，两边失败就逐份回退，16 份及以下直接逐份核验。全有效路径保持一次批验。每次合并检查独立生成非零全域标量权重，每条关系分别加权。64 份分块内最多五次合并检查，联合错误概率仍远小于 2^-128。

连续证明解码根据载荷长度一次预分配响应向量，减少增长分配。version=0 和 version=2 的读取规则、规范性检查由原有测试覆盖。C++ CRT 测试通过一个 testonly Rust 静态库补齐 CXX 运行时链接符号。[解码实现](../../willow/willow/crypto/linear_ip_serialization.rs) · [测试构建入口](../../willow/shell_wrapper/BUILD) · [设计记录](../decisions/implemented/architecture/2026-11-09-willow-crt-and-batch-isolation.md)

## 环境与比较范围

VM 为 `D:\DevTools\UbuntuServer1\UbuntuServer1.vmx`，构建盘为 `F:\WillowBuild\willow-build.vmdk`，来宾挂载点为 `/mnt/willow-build`。系统沿用 Ubuntu 24.04、2 vCPU、约 4 GiB RAM、Clang 18、Rust 1.86.0 与 Bazel 8.4.2。

对照版本的生产源码来自 `6370203`。两版本使用同一测量入口，新增 `--invalid-pattern` 支持前缀、后缀与分散位置。默认最大客户端数为 1000，输入上界为 10，batch size 等于实际客户端数。每轮翻转两个二进制的运行顺序，构建与测量顺序执行。

测量覆盖 DefaultClient、DefaultVerifier、DefaultCiphertextAccumulator 和 SingleDecryptor 的完整内存协议路径。计时包括 setup、串行生成、客户端消息编解码、验证器贡献编码、验证、聚合和解密。所有贡献在验证开始前已生成，`queue_p95_ms` 从该时刻计算。网络传输与在线凑批等待未测量，C++ 服务器 nonce 范围合并及状态恢复由集成测试覆盖。

## 主实验结果

变化率为候选中位数除以对照中位数减一。负值表示减少。表中前缀和后缀表示坏贡献集中在相应位置，分散表示按索引均匀分布。

| N | L | 无效数 | 位置 | 生成 | 编解码 | 验证 | 完整聚合 | 峰值 RSS |
| ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 2 | 1000 | 0 | 前缀 | −25.75% | +1.02% | −16.77% | −16.34% | −1.55% |
| 16 | 1000 | 0 | 前缀 | −19.95% | −5.39% | −28.95% | −20.39% | −3.72% |
| 16 | 1000 | 1 | 前缀 | −24.20% | −8.82% | −19.63% | −19.71% | −3.58% |
| 16 | 1000 | 4 | 前缀 | −18.03% | −6.55% | −12.07% | −16.15% | −3.86% |
| 16 | 1000 | 15 | 前缀 | −21.88% | −6.49% | −3.93% | −13.75% | −3.22% |
| 64 | 1000 | 0 | 前缀 | −22.92% | −7.16% | −30.03% | −24.01% | −0.57% |
| 64 | 1000 | 1 | 前缀 | −20.72% | −6.11% | −49.10% | −29.03% | −0.22% |
| 64 | 1000 | 32 | 前缀 | −18.13% | −21.83% | −25.26% | −17.43% | −0.52% |
| 64 | 1000 | 63 | 前缀 | −8.08% | −6.60% | −17.59% | −8.81% | −0.59% |
| 8 | 100000 | 0 | 前缀 | −14.96% | −5.04% | −9.38% | −11.19% | +0.11% |
| 2 | 1000 | 1 | 前缀 | −6.12% | −3.50% | −11.58% | −4.93% | −1.55% |
| 4 | 1000 | 3 | 前缀 | −17.90% | −7.88% | −12.23% | −13.13% | −1.66% |
| 8 | 1000 | 7 | 前缀 | −23.50% | −8.03% | −18.01% | −18.54% | −2.92% |
| 64 | 1000 | 1 | 后缀 | −19.05% | +14.88% | −50.39% | −26.88% | −0.41% |
| 64 | 1000 | 32 | 分散 | −20.07% | −0.60% | −3.68% | −16.22% | −0.16% |
| 64 | 1000 | 63 | 后缀 | −12.80% | −2.14% | −3.01% | −10.72% | −0.41% |
| 16 | 100000 | 1 | 分散 | −18.63% | +2.87% | −15.17% | −16.96% | +0.43% |
| 65 | 1000 | 1 | 后缀 | −15.45% | −1.95% | −31.18% | −17.91% | −0.47% |

N=64、L=1000、全有效时，生成从 6082.75 ms 降至 4688.29 ms，验证从 1165.79 ms 降至 815.70 ms，完整聚合从 7602.61 ms 降至 5776.98 ms。含一份前缀坏贡献时，验证从 3658.75 ms 降至 1862.40 ms，完整聚合从 10453.83 ms 降至 7419.58 ms。

通信逐条核对 setup、client、proof、verifier、request 和 response 六项。L=1000 的每份客户端消息为 546938 B，证明为 409644 B。L=100000 的每份客户端消息为 1401062 B，证明为 819288 B。

完整中位数、最小值、最大值和按重复编号配对的变化均保留，主表覆盖上述 18 个场景。[216 次原始记录](experiments/2026-11-09-balanced-refinement/balance2-final-paired.jsonl) · [完整统计](experiments/2026-11-09-balanced-refinement/summary.csv) · [逐场景比较](experiments/2026-11-09-balanced-refinement/comparisons.json) · [校验与汇总脚本](experiments/2026-11-09-balanced-refinement/summarize_results.py)

## 局部上升与消融

setup 中位数最大增加 8.24 ms，发生于 N=64、前缀坏贡献数 1。编解码上升的三组分别为 N=2 全有效的 0.037 ms、N=64 后缀坏贡献数 1 的 24.63 ms，以及 N=16 长输入分散坏贡献数 1 的 2.78 ms。峰值 RSS 最大增加 276 KiB，发生于最后这组长输入场景。主实验未进行统计等效性检验。

N=64、L=1000、后缀坏贡献数 1 的独立补测各执行六次。编解码中位数从 134.978 ms 增至 141.367 ms，增加 4.73%。验证从 3406.363 ms 降至 1734.924 ms，完整聚合从 9579.905 ms 降至 6752.875 ms，分别下降 49.07% 和 29.51%。该场景的编解码上升在补测中仍出现。[补测原始记录](experiments/2026-11-09-balanced-refinement/balance2-encoding-repeat-paired.jsonl) · [补测统计](experiments/2026-11-09-balanced-refinement/supplemental-summary.json)

仅切换解码预分配的同场景消融各执行四次。编解码中位数从 136.875 ms 增至 141.723 ms，增加 3.54%，完整聚合增加 3.31%。直接调用真实编解码入口的容量探测中，12704 个响应标量的 Vec 容量从 16384 降至 12704，分配字节数从 524288 B 降至 406528 B，每条解码关系节省 117760 B。本轮保留该实现的依据是已测得的容量节省，编解码耗时上升留待后续定位。[预分配消融](experiments/2026-11-09-balanced-refinement/balance2-codec-suffix-paired.jsonl) · [原容量](experiments/2026-11-09-balanced-refinement/balance2-capacity-previous.log) · [当前容量](experiments/2026-11-09-balanced-refinement/balance2-capacity-current.log) · [探测过程](experiments/2026-11-09-balanced-refinement/balance2-capacity-procedure.py)

CRT 单项探测覆盖六个场景，每组交错运行三次，完整聚合下降约 9%～14%。生成端合并 MSM 的四次探测在短输入与长输入上出现不同幅度变化，最终组合以上述完整实验为准。[CRT 探测](experiments/2026-11-09-balanced-refinement/balance2-crt-paired.jsonl) · [MSM 探测](experiments/2026-11-09-balanced-refinement/balance2-msm-paired.jsonl)

无抽查的有界二分在 N=64、无效数 1 时将验证从 3006.47 ms 降至 1660.47 ms，在无效数 63 时从 3057.29 ms 增至 3514.20 ms，因此最终增加随机抽查。随机抽查会改变坏批的执行路径，单次样本允许出现不同回退代价，接纳标准由完整方程检查决定。[二分探测](experiments/2026-11-09-balanced-refinement/balance2-isolation-paired.jsonl) · [抽查与短标量探测](experiments/2026-11-09-balanced-refinement/balance2-signed-sampling-paired.jsonl)

交换范围点积的内外循环在长输入探测中使完整耗时增加 5.44%，该改动撤回。连续解码预分配的单项短输入编解码下降 7.88%，长输入探测存在整段时序波动，最终保留其减少容量增长的实现并公开组合测量。[矩阵探测](experiments/2026-11-09-balanced-refinement/balance2-matrix-paired.jsonl) · [分配探测](experiments/2026-11-09-balanced-refinement/balance2-codec-paired.jsonl)

## 正确性与构建身份

实测版本完成 mutation 恢复后执行下列 11 个相关测试目标，所有目标通过。

- `//shell_wrapper:shell_types_test`
- `//willow/crypto:shell_ahe_test`
- `//willow/crypto:zk_linear_innerproduct_test`
- `//willow/crypto:zk_rlwe_relation_test`
- `//willow/crypto:linear_ip_serialization_test`
- `//willow/crypto:rlwe_relation_serialization_test`
- `//willow/crypto:shell_parameters_generation_test`
- `//willow/crypto:shell_vahe_test`
- `//willow/protocol:default_verifier_test`
- `//willow/api:server_accumulator_test`
- `//willow/tests:e2e_shell`

CRT 测试对照原库插值结果，覆盖单模数、双模数、模数顺序、三个小模数、超 128 位复合模数、零、小正值、Q−1 和 NTT 输入。部分承诺对照原始 MSM，覆盖零、正负短值、全域值及算法规模边界。失败批次测试覆盖 16、17、32、64 份，包含全有效、首尾失败、集中失败、分散失败、全无效和同组正负残差抵消。分治函数另作定向核验。

四项 mutation 分别移除 CRT 归约、点符号翻转、随机权重和坏半批验证，均被对应测试捕获。恢复源码后重跑上述全部目标，二进制哈希与测量版本相同。四份实际测试日志以 gzip 保存，解压后的 SHA-256 与 Mutation 索引逐项匹配。[恢复后测试](experiments/2026-11-09-balanced-refinement/balance2-verified-tests.log) · [Mutation 索引](experiments/2026-11-09-balanced-refinement/balance2-mutation-checks.json)

性能测量结束后，关联测试得到补充，并对四个 Rust 文件执行既有 rustfmt，实际格式差异位于 `zk_linear_ip.rs` 和 `linear_ip_serialization.rs`。格式化后重建，并再次通过上述列表中除 `shell_ahe_test` 外的 10 个测试目标。构建的哈希发生变化，上述性能数据对应 `balance2-final-experiment`。`balance2-postfmt-experiment` 的性能补测于 2026-11-15 完成，重建后的 SHA-256 与该保存点一致。[格式化后构建及测试](experiments/2026-11-09-balanced-refinement/balance2-postfmt-build.log) · [源码与二进制身份](experiments/2026-11-09-balanced-refinement/balance2-postfmt-identity.json) · [最终构建补测](WILLOW_FINAL_RESULTS_2026-11-15.md)

| 二进制 | SHA-256 |
| --- | --- |
| `balance2-dense-harness2-experiment` | `0521f1c9894d447f192ee3c58d45084fe7fbde0fe163c8374e9afed2ef995f4e` |
| `balance2-final-experiment` | `01be1fccadbcf515f17c5c26ed6941ce94dd9de14fc89c82ed4f8fafb6fad5cd` |
| `balance2-verified-experiment` | `01be1fccadbcf515f17c5c26ed6941ce94dd9de14fc89c82ed4f8fafb6fad5cd` |
| `balance2-postfmt-experiment` | `0cf0b31d87faa3ba697354bb5117b458aec0ae884b60deac935c313119d4feaa` |

二进制均在 `/mnt/willow-build/bin/`。原始 `dense-wire-experiment` 也在该目录，最终比较为它的生产源码配合更新后的同一测量入口。本机 `git ls-files -- willow` 中的 133 个跟踪文件与 VM 源码逐项核对一致，允许 CRLF/LF 差异。核对排除运行时 `MODULE.bazel.lock`，该文件使用既有 Bazel 8 格式 18，仓库版本为上游格式 26。VM 另有四个既有文件 `willow/api/secure_session.rs`、`willow/crypto/compact_ip.rs`、`willow/crypto/compact_ip_LICENSE.txt` 和 `willow/proto/willow/secure_session.proto`，由前轮依赖审计排除。[逐文件核对清单](experiments/2026-11-09-balanced-refinement/source-check.json)

验证使用 Bazel 8.4.2 相关目标。上游 CI 的 Bazel 7、9 与全仓 `//...` 组合未运行。秘密见证承诺使用 variable-time MSM，测量结论覆盖该实现。

## 复现

在 VM 的 `/mnt/willow-build/baseline` 中运行验证，测量时使用尚不存在的输出路径。

```bash
CARGO_HOME=/mnt/willow-build/cargo RUSTUP_HOME=/mnt/willow-build/rustup \
/mnt/willow-build/bin/bazel --output_user_root=/mnt/willow-build/bazel \
  --host_jvm_args=-Xmx1024m test -c opt --jobs=2 --local_resources=memory=2048 \
  --repository_cache=/mnt/willow-build/repository-cache \
  --distdir=/mnt/willow-build/downloads --test_output=errors --nocache_test_results \
  //shell_wrapper:shell_types_test //willow/crypto:shell_ahe_test \
  //willow/crypto:zk_linear_innerproduct_test //willow/crypto:zk_rlwe_relation_test \
  //willow/crypto:linear_ip_serialization_test //willow/crypto:rlwe_relation_serialization_test \
  //willow/crypto:shell_parameters_generation_test //willow/crypto:shell_vahe_test \
  //willow/protocol:default_verifier_test //willow/api:server_accumulator_test \
  //willow/tests:e2e_shell //willow/benches:run_shell_benchmark

python3 willow/benches/run_course_experiments.py \
  --baseline /mnt/willow-build/bin/balance2-dense-harness2-experiment \
  --candidate /mnt/willow-build/bin/balance2-verified-experiment \
  --comparison balanced --include-placement-cases --repetitions 6 \
  --output /mnt/willow-build/logs/balanced-refinement-repeat.jsonl
```

## 下载与文件

本轮新增外部依赖下载为 0 B，复用既有工具、编译依赖与 F 盘缓存。结束时仓库缓存的文件哈希、大小及 apt 历史与原清单一致。F 盘来宾文件系统使用约 3.42 GB，可用约 28.35 GB，包含此前构建产物。[资源清单](experiments/2026-11-09-balanced-refinement/balance2-resource-inventory.json)

VM 回传的证据归档为 515438 B，展开后 54 个文件共 987008 B，覆盖主实验、补测、mutation 实际失败日志、构建身份和 profiling 报告。归档保存于 `C:\Users\16088\AppData\Local\Temp\willow-balance2-evidence.tar.gz`，内容导入本报告对应的 `experiments/2026-11-09-balanced-refinement/`。加上先前单独回传的数据、日志及格式化源码归档，已核对的文件载荷合计约 1.03 MB，包含重复回传，SSH 文本输出未计入。用途为保存证据、核对源码和明日继续实验。VM 中的二进制和原始诊断资料保存在 `/mnt/willow-build/bin/` 与 `/mnt/willow-build/logs/`。[证据文件哈希](experiments/2026-11-09-balanced-refinement/balance2-evidence-sha256.json) · [归档与回传记录](experiments/2026-11-09-balanced-refinement/evidence-import.json)

## 2026-11-09 保存点

用户要求当天收尾，代码以未提交改动保存在 `codex/willow-balanced-baseline`，HEAD 为 `6370203`。Windows 工作区为 `C:\Users\16088\Desktop\Code\ComputerSecurity`，VM 源码为 `/mnt/willow-build/baseline`。收尾时已确认实验、构建与 mutation 任务全部结束，四个对照及候选二进制可用且哈希与上表一致。[停止状态](experiments/2026-11-09-balanced-refinement/balance2-stop-check.json)

该保存点记录的后续事项已于 2026-11-15 执行，包括格式化构建补测、N=64 后缀无效贡献的编解码复查，以及两个长输入场景的 RSS 复查。新报告包含局部上升、固定输入解码对照和实际参数范围。[补测与回归核查](WILLOW_FINAL_RESULTS_2026-11-15.md)

本报告的性能结论沿用上述场景、二进制和原始记录。VM 连接使用既有 Git SSH 和 `C:\Users\16088\.ssh\zcode_vm`，来宾为 `reitzzz@192.168.58.11`。VM `/mnt/willow-build/` 中保留操作脚本，实验入口与汇总脚本已保存在仓库中。
