# Willow 安全聚合实现与实验记录

本方案保留在 `codex/willow-compact-alternative`。2026-11-09 的验收要求明确为尽量全面优化或持平，投入成本指研发与验证努力。当前紧凑方案的生成耗时显著增加，作为通信优先场景的备选实现保存。后续主线从原版继续评估性能均衡的改进。

## 实现

源码基线为上游 `fef1e99f91617268189c56c2373fc2968c2b4d44`。本次实现覆盖单解密者会话、紧凑内积证明、随机加权批验证和失败隔离。原版源码导出包、构建日志和实验原始输出保存在独立构建盘。

### 安全会话

`SecureDecryptor` 生成每会话独立的主 AHE 密钥和辅助 AHE 密钥。Ed25519 签名的 setup 包含配置、参与门槛、验证者公钥、已登记客户端公钥及两个加密公钥。调用方提供预先信任的解密者公钥。会话摘要为签名 payload 的 SHA3-256，覆盖完整 setup 的精确字节。

`SecureClient` 为输入生成 256 位随机种子。SHAKE256 绑定会话摘要、向量 ID 和系数数量，展开掩码。掩码在 packed coefficient 层按实际明文模数 `2^log_t` 相加。辅助 AHE 加密种子的 32 个字节系数。客户端签名覆盖完整主贡献、辅助密文和 setup 摘要。

`SecureVerifier` 自己验证签名、密文维度、证明和 nonce，按登记身份去重。达到门槛后，它对客户端 ID、完整贡献摘要和准确的 ct1 聚合结果签名。格式错误及证明错误按贡献隔离。`SecureDecryptor` 核对签名、会话、门槛和密文维度后执行一次部分解密，同时释放该会话的辅助秘密密钥。相同授权重试返回缓存响应。其他授权被拒绝。

`SecureServer` 核对响应与授权摘要，按授权中的客户端 ID 和完整贡献摘要选择消息，复核实际 ct1 聚合结果，恢复主聚合密钥与每份掩码种子，随后在 unpack 前去除掩码。调用示例和攻击用例位于 `willow/willow/api/secure_session.rs` 的测试模块。

```mermaid
sequenceDiagram
    participant C as 已登记客户端
    participant V as 独立验证者
    participant D as 解密者
    participant S as 聚合服务器
    D->>C: 签名 setup
    D->>V: 签名 setup
    C->>S: 签名贡献与加密种子
    S->>V: 原始签名贡献
    V->>D: 达到门槛的聚合授权
    D->>S: 签名部分解密与辅助密钥
    S->>S: 核对授权并恢复聚合结果
```

### 证明与批验证

紧凑内积证明采用 Dalek `LinearProof` 的 GHL’21 附录 E.3 folding 方程。生成器补齐到二次幂，原始维数、公开向量、参数 seed 和承诺进入独立域的 transcript。秘密 witness 参与的多标量乘法使用 constant-time 接口。代码随附所参考实现的 MIT 许可证。

wire 版本 0 保留线性响应向量，版本 1 使用紧凑字段。解码拒绝未知版本、字段混用和非 canonical 紧凑标量。维数为 12704 时，紧凑内积证明自身为 992 字节。完整 RLWE 证明还包含范围证明响应和承诺。

批验证逐份执行 transcript、范围及结构检查，再合并最终群等式。每条等式获得独立的非零随机权重，均匀取自 `[1, 2^128]`，随机熵为 128 位。失败时二分，小于等于四条贡献的失败组逐份验证。每次重新批验重新采样权重。每次最多准备 64 条贡献的等式，控制额外内存。

验证结果通过字段私有的 `VerifiedContribution` 传入累计路径。密文加法成功后更新 nonce 区间及累计值。原生 `ServerAccumulator` 使用该路径，并保留每条累计失败的回滚语义。nonce 区间规则要求批内排序及相容的批间分区。

折叠后的最终校验采用以下群等式。`G*` 为折叠生成器，`b*` 为同权重折叠的公开向量，`z` 与 `z_blind` 为最后一轮响应，`x*` 为最后一轮挑战。

```text
z G* + z b* F + z_blind F_blind
  - x* (C + Σ_j (x_j L_j + x_j^(-1) R_j)) - S = 0
```

将第 i 条等式残差记为 `E_i`，批验证检查 `Σ_i w_i E_i = 0`。对固定的非零残差，条件化其他权重后至多一个权重值使其抵消，因此单次随机组合误接纳概率至多为 `2^-128`。一条贡献包含多个关系证明时，每条等式仍独立取权重。该论证覆盖随机批验的额外误差，完整零知识与模拟可提取性论证另见安全范围。

### 正确性修复与构建

packing 位宽使用整数 `leading_zeros` 与 checked multiplication，覆盖 `2^22` 客户端、`2^32` 输入上界的 55 位边界。客户端 benchmark 要求生成调用成功。

原生 C++ 聚合测试在 gold 链接器上暴露出 CXX 桥接静态库次序问题。五个底层 bridge 使用 `linkstatic = False`，原生 C++ 可执行程序经 Bazel runfiles 加载对应共享库。Rust benchmark 的链接依赖为系统运行库。

## 实验口径

完整路径从参数与公钥创建开始，包含实际客户端贡献生成、protobuf 序列化与解析、验证、累计、部分解密和明文恢复。每次运行断言接纳集合与预期一致，并逐元素核对聚合结果。配置上限固定为 1000 个客户端，实际数量单独记录。客户端生成串行执行。

逐份验证与批验证均使用相同的数据结构和参数。线性格式及紧凑格式的消融共用当前安全加固后的实现。额外的原版实验在未经修改的原版密码与协议源码上运行相同的测量入口。原版算子 benchmark 另保留独立记录。

每种配置重复三次。无效贡献集中放在输入前部，携带另一 nonce 对应的证明。报告验证吞吐、完整耗时、各角色消息字节和进程峰值 RSS。`queue_p95_ms` 以全部贡献已就绪的时刻为起点，包含排在前面批次的验证等待和本批处理时间。网络传输与在线凑批等待未加入该离线实验。

角色通信字节来自实际 protobuf 序列化。`encoding_ms` 同时包含序列化、解析和角色消息大小统计。安全会话的签名 envelope 与辅助密文由安全会话测试另外覆盖。

## 复现入口

在 Ubuntu 24.04、Clang 18、Bazel 8.4.2 环境中，从 `willow/` 目录执行。构建使用 `-c opt`。

```bash
bazel test -c opt \
  //willow/api:secure_session_test \
  //willow/api:server_accumulator_test \
  //willow/crypto:zk_linear_innerproduct_test \
  //willow/crypto:linear_ip_serialization_test \
  //willow/crypto:zk_rlwe_relation_test \
  //willow/crypto:rlwe_relation_serialization_test \
  //willow/crypto:shell_parameters_generation_test \
  //willow/crypto:shell_vahe_test \
  //willow/crypto:shell_kahe_test \
  //willow/protocol:default_verifier_test \
  //willow/tests:e2e_shell

bazel build -c opt //willow/benches:run_shell_benchmark
python3 willow/benches/run_course_experiments.py \
  --binary bazel-bin/willow/benches/run_shell_benchmark \
  --proof-format compact --output compact.jsonl

bazel build -c opt --define=willow_proof=linear \
  //willow/benches:run_shell_benchmark
python3 willow/benches/run_course_experiments.py \
  --binary bazel-bin/willow/benches/run_shell_benchmark \
  --proof-format linear --output linear.jsonl
```

原版复现使用原版源码导出包，仅覆盖当前 `willow/benches` 测量入口，构建时加入 `--define=willow_baseline=upstream`，运行脚本时加入 `--individual-only`。该开关移除对新批验证方法的编译依赖。

本机实际命令另使用两项 startup 参数 `--output_user_root=/mnt/willow-build/bazel` 与 `--host_jvm_args=-Xmx1024m`，以及构建参数 `--jobs=2 --local_resources=memory=2048 --repository_cache=/mnt/willow-build/repository-cache --distdir=/mnt/willow-build/downloads`。CI 的 Bazel 矩阵为 7、8、9，本次实际运行版本为 8.4.2。

## 安全与使用范围

- 安全会话采用一个诚实解密者和一个独立可信验证者，参与门槛按不同已登记身份计数。使用安全会话对象即可走签名授权与辅助掩码路径，原有低层 API 继续提供原有协议功能。
- 每个会话对象私有持有主密钥和完成状态。进程重启建立新密钥及新 setup。持久化会话恢复和持久化存储的防回滚机制需要由部署层另行实现。
- 官方固定 AHE 参数声明至少 99.999% 客户端诚实、解密者全诚实。委员会与掉线恢复仍受原实现限制。
- 新证明的功能、兼容性和篡改拒绝有运行测试。完整协议的 simulation extractability 与模拟安全组合证明尚未完成。
- 当前验证者仍接收完整 ct1。完整 RLWE 范围响应继续占用通信，论文表格中小于 1.5 KB 的验证者通信指标需要密文承诺等额外协议机制。

## 实测结果

共保留 90 次完整聚合运行。紧凑与加固线性格式各覆盖 12 个场景、每场景 3 次，原版覆盖其中 6 个逐份场景、每场景 3 次。表格采用中位数，图中误差线为三次运行的最小值至最大值。全部运行核对接纳集合与逐元素求和。

### 消息大小

长度 1000、配置上限 1000 时，单客户端序列化大小如下。原版与加固线性格式的消息大小一致。

| 内容 | 线性格式 / B | 紧凑格式 / B | 减少 |
| --- | ---: | ---: | ---: |
| 完整关系证明 | 445,272 | 14,229 | 96.80% |
| 完整客户端消息 | 582,566 | 151,522 | 73.99% |
| 发送给验证者的贡献 | 494,458 | 63,414 | 87.18% |

长度 100000 时，一个客户端包含两份关系证明，紧凑证明合计 28,458 B。

### 64 客户端、长度 1000、全合法

“线性”使用当前加固实现生成旧格式证明。原版采用原源码加同一测量入口。批验大小为 64。吞吐按收到的贡献数除以验证阶段时间计算，包含验证状态累计。

| 版本 | 生成 / s | 验证 / ms | 贡献 / s | 完整耗时 / s | 峰值 RSS / MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| 原版逐份 | 7.209 | 3944.13 | 16.23 | 11.679 | 87.17 |
| 线性逐份 | 16.732 | 4219.09 | 15.17 | 21.467 | 87.42 |
| 线性批验 | 16.060 | 1803.51 | 35.49 | 18.388 | 111.29 |
| 紧凑逐份 | 49.903 | 5113.45 | 12.52 | 54.872 | 41.42 |
| 紧凑批验 | 50.905 | 2051.76 | 31.19 | 53.259 | 68.30 |

该场景紧凑批验相对紧凑逐份验证加速 2.49 倍，相对原版逐份验证加速 1.92 倍。紧凑证明生成耗时为原版的 7.06 倍，串行完整聚合耗时随之增加。客户端生成阶段同时包含 constant-time witness 加固和 folding，线性格式消融用于观察前者的部分成本。

### 无效贡献集中出现

| 客户端数 | 无效数 | 紧凑逐份 / ms | 紧凑整批 / ms | 验证加速 | 接纳数 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 0 | 1185.67 | 542.13 | 2.19× | 16 |
| 16 | 1 | 1244.70 | 953.65 | 1.31× | 15 |
| 16 | 4 | 1183.75 | 981.08 | 1.21× | 12 |
| 64 | 0 | 5113.45 | 2051.76 | 2.49× | 64 |
| 64 | 1 | 5393.81 | 2875.39 | 1.88× | 63 |

### 长向量

8 个客户端、长度 100000、全合法，批验大小为 8。

| 版本 | 验证 / ms | 完整耗时 / s | 峰值 RSS / MiB |
| --- | ---: | ---: | ---: |
| 原版逐份 | 938.93 | 3.257 | 41.63 |
| 线性逐份 | 1088.72 | 5.945 | 45.68 |
| 线性批验 | 492.39 | 5.254 | 54.19 |
| 紧凑逐份 | 1751.14 | 22.225 | 37.40 |
| 紧凑批验 | 572.67 | 18.723 | 38.80 |

运行中的生成时间存在波动，完整范围保留在 `summary.csv`。场景按脚本顺序执行，随机性来自实际密钥和证明生成，资源为 2 vCPU、约 4 GiB RAM 的 VMware Ubuntu 虚拟机。

![Willow 实验对照](experiments/2026-11-09/comparison.png)

### 原版算子基线

独立原版 benchmark 在输入长度 1000、客户端上限 1000 下，每个算子执行 16 次并报告平均值。客户端生成为 158.914 ms，单份验证为 66.305 ms，密文累计为 25.786 μs，部分解密为 51.202 ms，恢复为 2.954 ms。该计时入口将 setup 与预生成贡献置于算子计时之外。

原始输出、每次运行命令、时间戳和 RSS 保存在本节对应的数据目录。紧凑实验使用较早的测量二进制，格式标签位于外层记录。随后构建的二进制直接报告实际证明格式，驱动核对标签。四个保留二进制的 SHA256 见 `benchmark-binaries.json`，原版文件核对范围见 `upstream-source-check.json`。

## 验证记录

- 原版基线的七个目标通过，覆盖内积、RLWE、序列化、参数生成、VAHE 和端到端测试。具体目标与运行输出保存在 `original-tests.log`。
- 最终以 `--nocache_test_results` 统一重跑复现命令列出的 11 个关联目标，全部通过。包含原生 C++ `ServerAccumulator`、安全会话、旧格式兼容、紧凑证明、混合格式批验、坏贡献隔离、掩码及最终求和。目标清单、实际耗时与输出见 `final-tests.log`。
- 线性格式构建的 RLWE、VAHE、安全会话和端到端四个目标通过。原版同一测量入口与端到端目标再次构建并通过。两次运行分别保存在 `linear-tests.log` 和 `upstream-experiment-build.log`。
- 将紧凑证明长度检查中的 `!=` 故意反转为 `==` 后，内积测试执行失败并返回 3。恢复原始字节后相同目标通过，随后进入统一测试。条件、恢复后的源码哈希及两次日志保存在 `mutation-check.json`、`mutation-rejected.log`、`mutation-restored.log`。
- 最终 benchmark 冒烟运行接纳两份贡献、核对明文结果并报告 `compact`。本机交付源码逐文件匹配 VM 最后测试的源码哈希。扫描范围为 `willow/` 中清单列出的普通文件，排除 Bazel 输出链接和仓库其余目录。索引见 `final-source-sha256.json` 与 `local-source-check.json`。

安全测试覆盖 setup 签名、客户端身份、会话摘要、参与门槛、重复身份、密文形状、无效证明后的正确重试、真实第二会话授权、解密授权签名、重复授权缓存响应、另一聚合授权拒绝和响应错配。56 位与 168 位掩码测试覆盖 padding、多向量、多 polynomial、序列化、错误上下文和缺失种子。

`MODULE.bazel.lock` 由 Bazel 8.4.2 根据 `MODULE.bazel` 重新生成，lock 格式从上游的 26 变为 18，依赖按已有版本范围重新解析。原版与加固版本实际运行时共同的根 crate 依赖版本一致，加固版本新增 Ed25519 及其依赖。版本索引见 `dependency-comparison.json`。本地验证环境为 Ubuntu 24.04 / Clang 18 / Rust 1.86.0 / Bazel 8.4.2，CI 配置另含 Bazel 7、9 与全仓目标。

## 下载与空间

下载统计按已保留载荷去重。BoringSSL 与 rules_python 的手动下载包已进入 Bazel repository cache，表中单列其内容，合计时各计一次。APT 下载量根据本次安装历史与对应版本包的 `Size` 字段估算。

| 下载内容 | 大小 | 用途与保存位置 |
| --- | ---: | --- |
| Bazel 8.4.2 Linux | 64,058,427 B | 构建入口，`/mnt/willow-build/bin/bazel` |
| Rust 1.86.0、crate、C++ 与构建规则依赖缓存 | 287,279,162 B | 去重包载荷，`/mnt/willow-build/repository-cache` |
| BoringSSL 0.20251002.0 | 47,389,161 B，已计入上行 | `F:\WillowBuild\downloads` 与 VM `downloads/`，用于 C++ 加密依赖 |
| rules_python 1.9.0 | 1,061,163 B，已计入缓存 | VM `downloads/`，用于 Bazel Python 规则 |
| rustfmt 1.86.0 | 2,525,904 B | VM `downloads/`，解压到 `/mnt/willow-build/rustfmt` |
| Clang、GCC/build-essential、pkg-config、Python venv 等 APT 包 | 约 71,944,406 B | 安装到 VM 系统盘的 `/usr` 等标准路径 |
| Dalek 参考源码与 MIT 许可证 | 17,700 B 与 1,068 B | Windows TEMP 中的 `willow-dalek-linear-proof-20261109.rs` 与 `willow-dalek-LICENSE-20261109.txt`，许可证副本随源码保存 |

已知构建与实现下载载荷合计约 **425.83 MB / 406.10 MiB**，包含 APT 估算。若干 GitHub release、镜像与 API 请求返回 504、404 或 403，未形成可用下载包，失败响应和索引流量未单独计量。前序调研还在内存读取约 51.9 KB Dalek 文档，两次论文 PDF 获取返回 403。用户已有 PDF 位于 `docs/Willow/`。

以下为实验和最终验证完成后的空间快照。`bazel/` 包含表中的工具链与 `bazel-out` 子项，各行存在包含关系。

| 位置 | 实际占用 | 内容 |
| --- | ---: | --- |
| VM `/mnt/willow-build` 文件系统 | 3.015 GiB，较初始增加 3.013 GiB | 本任务构建盘已用空间 |
| `/mnt/willow-build/bazel` | 2.597 GiB | Bazel 缓存、外部依赖和输出 |
| Bazel `external/...__stable_tools` | 729.64 MiB | Linux Rust 1.86.0 工具链 |
| Bazel `execroot/_main/bazel-out` | 513.75 MiB | C++/Rust 编译输出和测试产物 |
| `/mnt/willow-build/repository-cache` | 276.66 MiB | 包载荷与缓存目录元数据 |
| `/mnt/willow-build/downloads` | 48.62 MiB | 手动下载包 |
| `/mnt/willow-build/bin` | 79.70 MiB | Bazel 和四个保留测量二进制 |
| `F:\WillowBuild\willow-build.vmdk` | 3.727 GiB 当前文件大小 | 动态上限 32 GiB 的虚拟磁盘 |
| VM 系统盘新增 APT 包 | 约 239.66 MiB | 按新安装包 `Installed-Size` 合计 |

Rust 工具链完整路径为 `/mnt/willow-build/bazel/a7c60d5f95a1d690c3db523dd1ed0e13/external/rules_rust++rust+rust_linux_x86_64__x86_64-unknown-linux-gnu__stable_tools`。原版源码、当前源码归档和复现脚本保存在 `/mnt/willow-build/`，运行日志位于其 `logs/`。原始实验数据和最终验证证据已取回本仓库 `docs/Willow/experiments/2026-11-09/`。

详细包版本、缓存载荷哈希、目录字节数和统计时间见 `resource-inventory.json`、`apt-history.log` 与 `download-accounting.json`。目录明细排除文件系统维护目录 `lost+found`，文件系统已用空间取自 `df`。两份安装空间日志的系统盘已用数仅相差 4,096 B，APT 安装占用采用包元数据统计。

## 发布审阅索引

源码、构建定义、脚本和文档通过内容审阅及对应运行验证。`willow/MODULE.bazel.lock` 按 Bazel 生成来源、JSON 结构、依赖差异和实际构建核对。`experiments/2026-11-09/` 中的 JSON/JSONL、CSV 与日志按解析、哈希、记录数量、退出码、断言和测试结果核对，PNG 经过视觉检查。这些生成文件采用上述核验方式，未逐行人工审阅全文。文件范围以该目录及 `final-source-sha256.json` 为索引。
