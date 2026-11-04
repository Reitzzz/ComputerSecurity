# Willow 复现与优化方向调研

调研日期：2026-11-04。用途：计算机安全课程“算法复现与改进”选题。结论来自论文页面、可访问原文和固定版本官方源码；本轮没有安装依赖、编译或运行协议。下文“已核实”指材料及代码事实，“候选”指需要基线测量验证的优化。

**同日排序更新：** 用户明确优先优化关键性能指标后，本文的内存主线题目与优先级由 [关键性能指标调研](WILLOW_KEY_METRICS_RESEARCH_2026-11-04.md)取代，当前首选批验证吞吐，第二选择为公开挑战计算加速。本文保留初轮分析、复现入口及安全限制作为背景。

## 1. 选题结论

**Willow 可以继续作为课程基线，但建议定位为协议实现的时间与空间优化，不是设计新密码协议。** 无需训练模型：使用生成的整数向量即可测试聚合正确性、通信量、各角色耗时和内存。这样不覆盖联邦学习准确率、训练收敛或投毒防御。

建议暂定题目：**《Willow 安全聚合协议的复现与内存开销优化》**。

如果基线证实公共参数驻留是主要内存成本，再收敛为：**《面向内存预算的 Willow 公共参数缓存与重计算策略》**。算法内容应是明确的缓存和重计算决策及其实验，不是给已有分块循环换名字。

推荐顺序：

| 方向 | 定位 | 决策 |
| --- | --- | --- |
| 逐块编码、减少中间副本 | 最小实现优化，优先降低峰值内存和分配量 | 第一阶段验证，作为可交付保底 |
| 公开参数的预算缓存与重计算 | 时间与空间折中，算法性更清楚 | 主线候选，取决于公参内存画像 |
| 按 nonce 连续区间的有界并发 | 吞吐与内存预算调度 | 后备，线程安全和合并约束使范围更大 |

**不再推荐把“新增分块聚合”“新增流式聚合”本身作为贡献。** 当前实现已有分块和增量聚合，后续 WillowFold 也已经研究流式聚合与存储下降。证据见第 3、4 节。

## 2. 论文身份与版本边界

论文：James Bell-Clark、Adrià Gascón、Baiyu Li、Mariana Raykova、Phillipp Schoppmann，*Willow: Secure Aggregation with One-Shot Clients*。正式发表于 CRYPTO 2025，Part VIII，285–318 页，2025-08-17 首次在线发表；DOI 为 `10.1007/978-3-032-01913-4_9`。[正式出版页][paper-published]

ePrint 编号为 `2024/936`，2024-06-11 收稿，当前页面列出最新修订日期为 2025-07-09。其目标是客户端仅发送一次贡献，允许动态参与；服务器之外仍需要解密、验证角色，不能解释成“只信任一个服务器就能保证隐私”。[ePrint 页面][paper-page]

本次直接读取的 ePrint PDF 索引及镜像封面均标为 **2024-06-11**，不是已确认的 2025-07-09 最新全文。因此没有把旧版表格中的执行时间或云计算价格当作正式版本的复现目标。下一步做论文数值复现时，须取得并锁定同一个 PDF 版本、表号、参数和代码版本。[已读取原文入口][paper-pdf]

机制上，大向量使用 KAHE 加密，较短的密钥再由 AHE 处理；服务器聚合密文，辅助角色参与解密与合法性检查。旧版原文的实验部分已将证明生成和验证列为主要计算成本，也明确讨论并行验证、批量验证及线性约束优化。这意味着编码内存优化不能预先承诺同幅度的端到端加速。[原文第 4、8、9 节，所读版本为 2024-06-11][paper-pdf]

## 3. 后续工作与新颖性边界

### WillowFold 是必须纳入的直接后续

*WillowFold: Secure Aggregation with a Lightweight Committee*，ePrint `2026/264`，2026-02-15 首发，2026-05-20 修订，当前 ePrint 标为预印本。作者包括 Willow 原作者。该工作明确研究轻量验证、流式聚合和分布式服务器执行；摘要报告，在其比较设置中，每客户端保留信息从 Willow 的完整贡献约 1.5 KB 变为 4 字节 ID。**这不是本机测量，也不是当前 Google 仓库全部内存的公式。**[WillowFold 官方页面][willowfold]

更重要的是，WillowFold 指出 Willow 的证明需要 simulation-extractable 零知识证明才能排除相关密文攻击，并提供相应修补。报告必须记录这一安全证明问题；不能以“功能测试通过”代替安全证明，也不能未经核验宣称当前仓库已经实现该修补。[WillowFold 官方摘要][willowfold]

本课题与其区别只能是：在固定官方实现和消息格式下，研究具体的编码临时缓冲、公参驻留与执行预算，不声称重新提出流式聚合、递归折叠或更轻委员会。

### Lighthouse 不能直接用摘要数字比较

Lighthouse 已发表于 USENIX Security 2026，研究简短的服务器与委员会交互。其正文的常数级结论有适用范围：静态客户端池与动态扩展的成本不同；动态扩展中委员会成本还与新加入客户端数量、向量长度有关。正文也说明部分 Willow 执行时间来自不同硬件。[会议页][lighthouse-page] · [正文第 1.1 节及相关工作][lighthouse-pdf]

因此，不把“Lighthouse 快多少倍”当作本课题无需复现实验的结论；也不把其静态场景的 `O(1)` 宣称套到所有动态参与情形。它适合作为相关工作和协议代价边界，不是当前最小实验必须增加的第二套大型实现。

### OPA 的委员会契约不同

OPA 的当前可读扩展版是 arXiv `2410.22303v3`，2025-11-15，论文发表于 CRYPTO 2025。它讨论可随迭代变化的无状态委员会、一次通信及输入验证；这些条件与 Willow 的验证、解密及状态安排不相同。对照前必须统一角色、设置与攻击者能力，不能仅比较某个函数耗时。[OPA 原文第 2.1、8 节][opa]

本轮定向检索覆盖 Willow、WillowFold、Lighthouse、OPA，以及“流式、内存、并行、批量验证”相关一手材料；没有穷举所有安全聚合论文、专利及所有第三方实现，不给出“首次提出”的结论。

## 4. 官方源码审查结果

统一源码快照：`google/secure-aggregation`，commit **`fef1e99f91617268189c56c2373fc2968c2b4d44`**，提交日期 2026-10-22。以下链接均固定到该快照，不随 `main` 变化。

### 已经存在的功能

| 源码位置 | 已核实行为 | 对优化设计的影响 |
| --- | --- | --- |
| `willow/protocol/default_accumulator.rs` | 运行和、原地更新、`merge_states` | 不能把从“存所有客户端”改为求和说成原协议的新增优化 |
| `willow/protocol/default_verifier.rs` | 运行和与 `nonce_bounds`；新增 nonce 不能落入已有区间，合并区间不能重叠 | 并行分片要保持区间条件，不能随意 round-robin 分配 |
| `shell_wrapper/kahe.rs`、`shell_wrapper/kahe.cc` | Rust 包装先构造完整 `packed_values`；C++ 的 `EncodeAndEncryptVector` 已按环维数分块，但先复制全部明文块再产出密文 | 候选切口是去中间物化和重复复制，不是“首次分块” |
| `shell_wrapper/kahe.cc` | `CreateKahePublicParameters` 提前生成并持有全部 public polynomials | 候选切口是公参驻留和重计算 |

来源：[accumulator][accumulator] · [verifier][verifier] · [KAHE FFI 包装][kahe-ffi] · [KAHE C++ 实现][kahe]

### 必须写入复现报告的安全限制

`shell_parameters.rs` 中 `AHE_FIXED_MAX_NUM_DECRYPTORS = 1`，参数创建函数对更大值报错。`e2e_shell.rs` 的多解密者测试明确说明当前安全参数限制，并为功能测试用单解密者参数构造后再执行多个解密者。

**多解密者功能测试不等于多委员会安全部署。** 不能修改这个常量以获得更好的并发数字，也不能把官方 benchmark 的单解密者配置描述成论文完整委员会复现。[参数源文件][parameters] · [端到端测试及注释][e2e]

这是源码可直接确认的限制；它与 WillowFold 所讨论的 simulation-extractability 证明缺口是不同问题，不能相互混同。

### Benchmark 有明确的测量口径

`shell_benchmarks.rs` 在计时前预生成 `n_iterations` 份客户端贡献，保存在向量中。`-n` 对应最大客户端数量的参数上限，不代表该次程序真的处理了那么多份贡献；部分角色实际处理数由 `--n-iterations` 决定。该程序固定单解密者，设置阶段不计入所报算子时间。客户端 handler 对结果使用 `black_box`，没有据此断言每次加密成功。[benchmark 源码][benchmark]

所以要分别记录：

- 密码参数中的 `max_num_clients` 与实际贡献数 `N_actual`。
- 输入库存、公参、聚合状态、输出密文各自的内存。
- 算子计时与包含设置、生成、序列化、I/O 的完整流程计时。
- 每次调用成功、输出长度及最终聚合结果正确性。

只删去 benchmark 的预生成向量，可能降低测量进程 RSS，却不能据此宣布协议内存下降。生产角色与负载生成器宜分进程；使用磁盘 trace 时须计入 I/O，不把成本移出计时区冒充收益。

## 5. 三个候选优化的具体范围

### A. 逐块编码与临时缓冲复用

**修改范围：** `EncodeAndEncryptVector` 及直接测试。保持输入编码、环参数、随机数使用顺序、输出密文数量和消息格式，逐块构造、编码、加密，减少完整明文中间数组。不能把本来输出所需的密文存储也从统计中删掉。[现有实现][kahe]

**假设：** 大向量场景中临时对象物化是峰值内存的重要来源；减少它们能降低峰值 RSS 和分配量。此假设应先由剖析证实。

**最小对照：** 原实现、逐块版；固定单线程、相同参数和数据。测试环块边界前后、非整块尾部、模空间边界和多个客户端求和。报告加密时间、峰值 RSS、分配量、输出字节数及正确性。随机密文默认用解密语义检查；只有可注入相同测试随机源时才比较字节。

**限制：** 属于实现层常数优化；输出仍保留完整密文数组，只降低临时工作区，不声称总内存变为 `O(1)`。若证明验证占绝大部分总耗时，加密更省内存不等于整个聚合显著更快。

### B. 公共参数的预算缓存与重计算

**修改范围：** KAHE 公共多项式生成、持有和使用路径；复用已有 PRG、编码器和参数定义，不重新设计密码参数。[KAHE C++ 实现][kahe] · [Rust KAHE 包装][shell-kahe]

**候选算法：** 先标定“公参多项式占用”和“在线工作区峰值”，在公开内存预算内保留可复用公参，其余按原 PRG 序列重计算。缓存容量由内存预算决定，不能依赖秘密输入；预算不足以放下必要工作区时应报错，而不是静默降低安全参数。

**关键核查：** 原 PRG 是否支持所需访问顺序或状态恢复。现有公开 FFI 只有创建、取字节和计算 HKDF 等接口，没有已核实的 seek/checkpoint 能力，不能假定按索引常数时间恢复。不能为便于随机访问随意改 seed，也不能把从头重放的成本漏掉。冷启动、多次复用、不同角色分别计时，防止把初始化转移到未计时部分。[HKDF 接口][hkdf]

公共参数顺序扫描时，容量小于工作集的普通 LRU 可能反复失效，因此不能把“加 LRU”当成完整方案。先比较可实测的预生成与忠实顺序重计算，再决定固定保留哪些公开参数。

**最小对照：** 全量公参缓存、无缓存重计算、预算策略。变化向量长度、预算、参数复用次数；比较总时间、峰值内存、公参生成次数。预算策略应与最佳固定策略比较，而不只与最差端点比较。

**继续条件：** 基线显示公共参数确实占较大空间，且存在重用或预算差异导致的可测时间与空间取舍。若公参很小或重计算成本明显主导，则该切口不成立，不强行实现复杂缓存框架。

### C. 按 nonce 区间的有界并发

**修改范围：** 负载调度及现有 `merge_states` 调用层。使用排序后互不重叠的连续 nonce 区间，限制同时存活的任务和局部状态数量，记录排序及合并成本。[verifier][verifier] · [accumulator][accumulator]

**前置条件：** 检查 Rust `Rc`、FFI 对象的真实线程契约；不能随意增加 `unsafe Send/Sync`。若只能使用进程隔离，需要计入公参复制、序列化和进程间通信。

**对照：** 既有单线程原地聚合、固定并发度、预算约束策略；测吞吐、峰值 RSS、尾延迟及聚合等价性，验证重复 nonce 与重叠区间仍被拒绝。

**限制：** 原论文已提出独立并行验证，现代码已有状态合并；“加线程”本身不是新贡献。与 A、B 相比，该方向涉及更多并发和状态契约，不作为第一阶段。

## 6. 复现环境与最小入口

官方 CI 使用 Ubuntu 24.04 的大型 runner，测试 Bazel 7、8、9；这是 CI 配置，**不是最低硬件要求**。`.bazelrc` 配置 Clang，不能把机器已有 MinGW GCC 当作等效构建环境。[CI][ci] · [Bazel 配置][bazelrc] · [依赖定义][module]

本机只读探测结果：

- 找到 `rustc`、`cargo`，路径位于 `D:\DevTools\languages\Rust\.cargo\bin\`。
- PATH 中未找到 `bazel`、`bazelisk`、`clang`、`docker`。
- WSL 枚举失败，未确认可直接使用的 Linux 发行版。
- CPU、RAM 的 CIM 查询受沙箱权限限制；旧笔记中机器规格不作为本轮实测值。

因此当前状态是**材料与入口已核实，本机环境未就绪，尚未跑通**。优先复用已有 Ubuntu 机器，而非立刻给 Windows 新装一整套环境。完整构建依赖下载总量尚未核算，不能保证低于 200 MB；实际安装前需先核算范围并按项目规则确认。

根 README 的旧测试名与当前目录不一致，应以 `willow/tests/BUILD` 为准。已核实的入口如下，命令在下载并检出上述 commit 的官方仓库中执行：[测试 BUILD][tests-build]

```bash
bazel test -c opt //willow/tests:e2e_shell --test_arg=encrypt_decrypt_multiple_clients
bazel test -c opt //willow/tests:e2e_shell
```

第一条是按 Rust 测试名称过滤，并非整套测试。还需结合第 4 节解释涉及多解密者的功能测试。

算子探测示例：

```bash
bazel run -c opt //willow/benches:run_shell_benchmark -- \
  -l 10000 -n 100 --handler server_handle_client_message --n-iterations 10
```

这条命令测对应算子的 10 次处理，`-n 100` 是参数配置，**不是 100 个客户端端到端实验**。其余 handler 包括 `client`、`verifier_verify_client_message`、`decryptor_partial_decryption`、`server_recover_aggregation_result`。[benchmark 源码][benchmark]

## 7. 建议实验和定题门槛

先保留官方参数生成与校验，不改模数、噪声、解密者上限和证明校验。正式实验用实际代码支持的配置，不把小范围功能测试外推为所有参数安全。[参数生成器][parameters-generation]

1. **正确性基线：** 跑通一个单解密者支持配置；在输入和人数上界内，用实际解密结果对照精确的逐元素明文求和，不能仅检查模同余而漏掉打包溢出。记录源码 commit、编译模式、CPU、内存、线程数、公开参数及实际客户端数。
2. **定位内存：** 在较小实际客户端数下增加向量长度，分离公参、输入库存、在线工作区和输出。再固定向量长度增加实际贡献数，辨别按向量规模与按客户端数量增长的成本。
3. **单点改动：** 先做 A；若画像支持 B，再建立全缓存、无缓存、预算策略三者对照，不同时叠加并行。
4. **扩大对照：** 选择 3 个向量规模、3 档内存预算以及至少两种复用次数；具体数值由首轮成功配置和实测资源决定。重复运行，报告中位数及波动、失败/OOM 和无收益点。

一张结果表至少包含：实现版本、`max_num_clients`、`N_actual`、向量长度、预算、实际峰值 RSS、设置时间、在线时间、完整流程时间、输出/通信字节数、聚合正确性。通信未变也是有效结果，不能省略后暗示通信获得优化。

三天用于定题时，验收应是“一组正确性基线、一张角色内存画像、一个值得改的具体对象”，不是三天完成所有协议实验。若环境始终未跑通，不承诺性能优化已成立。

## 8. 执行、下载与未完成项

本轮只改调研文档，不改算法、密码参数或上游代码。通过连接器在线读取源码和论文页面；终端只读请求部分成功，落盘源码 ZIP 请求被自动审批系统错误阻断，未执行。**未产生本机论文、源码包、数据集或依赖下载文件，未安装新工具。** 在线连接器的服务侧传输量没有提供。

未执行：编译、官方测试、基线性能/内存测量、优化实现与收益验证。尚未取得并比对 2025-07-09 版 Willow 完整 PDF；PDF 图表截图请求失败，本文不据此转录数值表。未审计所有上游代码，也未证明官方实现已解决 WillowFold 指出的安全证明问题。

## 参考入口

[paper-published]: https://link.springer.com/chapter/10.1007/978-3-032-01913-4_9
[paper-page]: https://eprint.iacr.org/2024/936
[paper-pdf]: https://eprint.iacr.org/2024/936.pdf
[willowfold]: https://eprint.iacr.org/2026/264
[lighthouse-page]: https://www.usenix.org/conference/usenixsecurity26/presentation/garg-sanjam
[lighthouse-pdf]: https://www.usenix.org/system/files/usenixsecurity26-garg-sanjam.pdf
[opa]: https://arxiv.org/html/2410.22303v3
[accumulator]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/willow/protocol/default_accumulator.rs
[verifier]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/willow/protocol/default_verifier.rs
[kahe]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/shell_wrapper/kahe.cc
[kahe-ffi]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/shell_wrapper/kahe.rs
[parameters]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/willow/crypto/shell_parameters.rs
[parameters-generation]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/willow/crypto/shell_parameters_generation.rs
[shell-kahe]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/willow/crypto/shell_kahe.rs
[e2e]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/willow/tests/e2e_shell.rs
[tests-build]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/willow/tests/BUILD
[benchmark]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/willow/benches/shell_benchmarks.rs
[ci]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/.github/workflows/presubmit.yml
[bazelrc]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/.bazelrc
[module]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/MODULE.bazel
[hkdf]: https://github.com/google/secure-aggregation/blob/fef1e99f91617268189c56c2373fc2968c2b4d44/shell_wrapper/single_thread_hkdf.h
