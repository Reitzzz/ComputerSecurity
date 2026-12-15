# Willow 连续编码通信优化

## 保存点与实现

均衡优化已拆成六个原子提交并推送到 `codex/willow-balanced-baseline`，本轮比较使用的保存点为 `44a7b61a2a51b1d143745d937ccedbae603a7f29`。提交依次覆盖 CXX 链接、整数 packing、公开挑战矩阵、批量验证、序列化分配和可复现实验。

`codex/willow-balanced-baseline` 在该保存点上增加 version=2 的连续字节编码。仓库保留三个分支，`main` 保存原始基线，`codex/willow-balanced-baseline` 包含最新均衡优化，`codex/willow-compact-alternative` 保存紧凑证明备选实现。线性响应 `a` 使用连续的规范 32 B 标量，三个范围响应向量分别使用一个宽度字节和统一宽度的居中符号绝对值。默认加密参数下，三个宽度为 3、3、16 B。范围响应仍然各有 128 项，解码前先核对输入长度，限制短编码展开后的内存分配。

新读取端继续读取 version=0 的原版格式，并保留原版标量归约规则。version=2 要求规范标量，拒绝未知版本、新旧字段混用、内外层版本不一致、夹带 compact_proof、截断、负零、非居中绝对值和非最小宽度。整个 Scalar 域可表示，密钥生成、加密、部分解密共用这套编解码入口。旧读取端消费新消息需要升级。

数学证明、Fiat–Shamir transcript 和验证方程沿用均衡基线。原有单解密者配置及 witness 承诺的 variable-time 多标量乘法仍属于该实现的安全范围。[均衡基线报告](WILLOW_BALANCED_RESULTS_2026-11-09.md)

## 通信量

默认配置为最大 1000 个客户端、输入上界 10、输入长度 1000。表中是每份消息的 protobuf 序列化字节数。

| 对象 | 均衡基线 | 连续编码 | 减少 |
| --- | ---: | ---: | ---: |
| 证明 | 445272 B | 409644 B | 35628 B，8.00% |
| 客户端消息 | 582566 B | 546938 B | 35628 B，6.12% |
| 发往验证器的贡献 | 494458 B | 458830 B | 35628 B，7.21% |

`a` 有 12704 个标量，合并 tag 与长度后节省 25402 B。范围响应缩短后再节省 10226 B，两个数字均已计入版本字段和新的长度头。L=100000 时每个消息有两份关系证明，客户端消息从 1472318 B 降到 1401062 B，减少 4.84%。设置、部分解密请求及响应在所有实测场景中等长。

## 实验方法

复用 Ubuntu 24.04 VM 的 2 vCPU、约 4 GiB 内存、Clang 18、Rust 1.86.0 和 Bazel 8.4.2。候选与保存的均衡基线使用相同 batch size，每组为实际客户端数。13 个场景各交错运行两个版本 6 次，顺序在相邻重复中翻转，共 156 次。

覆盖 N=2/16/64、L=1000 的合法及不同比例无效贡献，N=8、L=100000，以及 N=2/4/8 的近全坏小批。完整场景表见下表。每次通过实际 DefaultClient、DefaultVerifier、DefaultAccumulator 和 SingleDecryptor 路径，执行精确接纳集合和逐系数聚合结果断言。无效贡献使用其他客户端的真实证明。编解码计时包含客户端消息写出、读回、拆分和验证器贡献写出。

所有消息在验证开始前已经生成。`queue_p95_ms` 从该时刻起计算。通信量统计为 protobuf payload，完整耗时为内存协议路径。服务器 nonce 范围合并和状态序列化由 C++ 测试覆盖。

## 耗时与内存

下表使用每组 6 次测量的中位数，变化率为候选中位数除以基线中位数再减一。负值表示下降。

| 客户端 N | 长度 L | 无效数 | 生成 | 编解码 | 验证 | 完整聚合 | 峰值 RSS |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 1000 | 0 | +3.29% | −71.17% | −5.55% | +0.89% | +0.45% |
| 16 | 1000 | 0 | −3.72% | −62.19% | −1.97% | −4.71% | −2.83% |
| 16 | 1000 | 1 | +2.73% | −59.70% | +1.10% | −0.50% | −6.63% |
| 16 | 1000 | 4 | +4.00% | −63.71% | −0.11% | −0.03% | −2.79% |
| 16 | 1000 | 15 | +2.25% | −65.94% | +2.77% | −0.38% | −6.79% |
| 64 | 1000 | 0 | +1.37% | −60.66% | +3.32% | −1.01% | −3.50% |
| 64 | 1000 | 1 | +2.45% | −62.83% | −6.83% | −4.00% | −3.86% |
| 64 | 1000 | 32 | −0.09% | −60.94% | +1.62% | −1.93% | −3.68% |
| 64 | 1000 | 63 | −1.36% | −61.20% | −0.74% | −3.91% | −3.98% |
| 8 | 100000 | 0 | −4.45% | −54.50% | +4.00% | −4.02% | −4.05% |
| 2 | 1000 | 1 | −1.51% | −69.74% | −3.45% | −3.06% | +0.71% |
| 4 | 1000 | 3 | −1.60% | −63.33% | +2.24% | +0.66% | −0.60% |
| 8 | 1000 | 7 | +1.67% | −67.80% | −3.35% | −3.58% | +1.08% |

编解码中位耗时在全部场景下降 54.50%～71.17%。完整聚合在 11 个场景下降，其余两组分别从 485.51 ms 增到 489.81 ms、从 747.50 ms 增到 752.44 ms。生成变化为 −4.45%～+4.00%，验证为 −6.83%～+4.00%，setup 为 −3.90%～+5.08%。这些测量包含公开参数构造、随机证明生成和 VM 调度的运行变化，本轮没有做统计等效性检验。

峰值 RSS 中位数最大增加 266 KiB，最大减少 3546 KiB。CSV 保存每组所有指标的中位数、最小值与最大值，比较 JSON 额外保存按重复编号配对的完整耗时变化。源码改动集中于编解码，实际交付保留这些小幅上升记录。[完整统计](experiments/2026-11-09-dense-wire/summary.csv) · [逐场景比较](experiments/2026-11-09-dense-wire/comparisons.json) · [156 次原始输出](experiments/2026-11-09-dense-wire/dense-paired.jsonl)

## 运行验证

- 9 个关联 Bazel 测试目标通过，包含两个编解码目标、线性证明、RLWE 关系证明、packing、ShellVahe、DefaultVerifier、C++ ServerAccumulator 和 E2E。
- 新旧格式的真实证明均经 protobuf serialize/parse 和实际验证器验算。标量测试覆盖符号、2 的幂及相邻值、全部字节宽度和半模边界。
- C++ 入口验证六类损坏消息与有效邻居并存时的隔离行为。解码测试覆盖 1 MiB 的短宽度畸形输入，分配前拒绝不符 128 项的载荷。
- 符号恢复、固定响应数量、内外层版本一致性检查分别被故意破坏，三项 mutation 均触发测试失败，源文件随后恢复。双向混合版本使用其他字段有效的完整证明，独立覆盖对应拒绝条件。

混合版本测试补强后，两个编解码测试再次通过，测量二进制重新构建得到相同 SHA-256。工作区源码字节与实测版本一致。提交按仓库换行规则将 `willow/willow/api/server_accumulator_test.cc`、`willow/willow/benches/run_course_experiments.py` 和 `willow/willow/proto/zk/proofs.proto` 的 CRLF 规范为 LF，逐字节核对确认差异仅为换行，其余本次修改的源文件字节一致。原始证据按字节保留。[9 目标日志](experiments/2026-11-09-dense-wire/dense-final-tests.log) · [补强验证](experiments/2026-11-09-dense-wire/dense-refined-tests.log) · [符号及数量 mutation](experiments/2026-11-09-dense-wire/dense-mutation-checks.json) · [版本 mutation 与二进制一致性](experiments/2026-11-09-dense-wire/dense-test-refinement.json)

| 实测二进制 | SHA-256 |
| --- | --- |
| `balanced-final-experiment` | `bcb19d7b5211e67d1f1147662daab74aa3a714d83e6f810de317132253cffc76` |
| `dense-wire-experiment` | `f70c67e09a44ff7563c870178d964f8db96d426f1abb4127ced834683cbb7230` |

VM 构建目录沿用前轮源码，包含备选分支遗留的 `willow/api/secure_session.rs`、`willow/crypto/compact_ip.rs`、`willow/crypto/compact_ip_LICENSE.txt`、`willow/proto/willow/secure_session.proto`。Bazel 对上述 9 个测试和测量程序的依赖查询确认这些文件均未被引用，其哈希与均衡基线相同。当前仓库源码逐文件核对一致，运行时 `MODULE.bazel.lock` 对应前轮保存的压缩副本。Bazel 8 的运行时 lock 格式为 18，仓库保留上游格式 26。[源码核对及排除项](experiments/2026-11-09-dense-wire/source-check.json) · [构建源依赖查询](experiments/2026-11-09-dense-wire/dense-build-source-dependencies.json)

## 复现

在 VM 的 `/mnt/willow-build/baseline` 中运行关联验证。

```bash
CARGO_HOME=/mnt/willow-build/cargo RUSTUP_HOME=/mnt/willow-build/rustup \
/mnt/willow-build/bin/bazel --output_user_root=/mnt/willow-build/bazel \
  --host_jvm_args=-Xmx1024m test -c opt --jobs=2 --local_resources=memory=2048 \
  --repository_cache=/mnt/willow-build/repository-cache \
  --distdir=/mnt/willow-build/downloads --test_output=errors --nocache_test_results \
  //willow/api:server_accumulator_test \
  //willow/crypto:linear_ip_serialization_test \
  //willow/crypto:rlwe_relation_serialization_test \
  //willow/crypto:zk_linear_innerproduct_test \
  //willow/crypto:zk_rlwe_relation_test \
  //willow/crypto:shell_parameters_generation_test \
  //willow/crypto:shell_vahe_test \
  //willow/protocol:default_verifier_test \
  //willow/tests:e2e_shell //willow/benches:run_shell_benchmark
```

使用尚不存在的输出文件重新测量。

```bash
python3 -X utf8 /mnt/willow-build/baseline/willow/benches/run_course_experiments.py \
  --baseline /mnt/willow-build/bin/balanced-final-experiment \
  --candidate /mnt/willow-build/bin/dense-wire-experiment \
  --comparison wire --repetitions 6 \
  --output /mnt/willow-build/logs/dense-repeat.jsonl
```

## 审阅与证据范围

实现、测试、proto 源定义和实验脚本按完整内容审阅。生成的 protobuf 代码由 Bazel 从源定义重建。原始 JSONL、源码清单、CSV、JSON 和运行日志按解析、记录数量、断言、退出码和 SHA-256 核验，完整数据未逐行人工阅读。证据目录保存原始测量与摘要生成脚本。[实验目录](experiments/2026-11-09-dense-wire/)

原始测量、测试、源码和资源证据逐文件记录大小及 SHA-256。统计输出、源码核对和构建依赖的路径分别列在本文对应章节。[原始证据清单](experiments/2026-11-09-dense-wire/dense-evidence-sha256.json)

Bazel 原始日志的 `Computing main repo mapping` 与 `Loading` 行含尾空格，`git diff --check` 会报告这些行，按原始证据保留。源码、测试、文档和统计脚本的空白检查通过。

本轮实际运行上述关联测试与内存协议实验。跨机器网络部署及 Bazel 7/9 的全仓组合尚未执行。

## 下载与空间

本轮新增外部依赖下载为 0 B。构建及依赖查询后的 repository cache 文件哈希和载荷大小与均衡基线逐项一致，APT history 字节也相同。VM 文件回传约 0.45 MB，包含重复格式化回传，源码和辅助脚本上传约 0.48 MB，均为估算。原始证据保存在本报告对应实验目录，VM 副本保存在 `/mnt/willow-build/logs`，测量二进制保存在 `/mnt/willow-build/bin`。[资源核对](experiments/2026-11-09-dense-wire/dense-resource-inventory.json)

本轮完成快照中，VM 构建盘已用约 3.045 GiB，Bazel 缓存目录 2786836480 B，`bazel-out` 为 538619904 B，后者包含于前者。repository cache 的下载载荷仍为 287279162 B。Windows 的 `F:\WillowBuild\willow-build.vmdk` 文件大小约 3.783 GiB。前轮工具下载约 425.83 MB 的明细和保存位置继续见均衡报告。[历史下载明细](WILLOW_BALANCED_RESULTS_2026-11-09.md#下载与空间)

本轮临时文件清理被自动审批拒绝，工具仅返回 `blocked by policy`。Windows TEMP 与 VM `/mnt/willow-build` 下本轮 `willow-dense-*20261109*` 辅助脚本和传输包继续保留。
