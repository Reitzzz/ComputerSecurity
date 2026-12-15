# Willow 原子提交记录

2026-11-10，从 `codex/willow-balanced-baseline@6370203` 追加提交并推送到既有同名远端分支。用户要求直接推送，本次拆分未运行新增测试或构建验证。

## 提交范围

| 批次 | 目的 | 前置批次 | 本次验证 |
| --- | --- | --- | --- |
| 1 | CRT 素域归约与直接导出 | 基线 | 按用户要求跳过 |
| 2 | 合并证明生成 MSM 并优化负标量 | 1 | 按用户要求跳过 |
| 3 | 抽查与有界二分定位失败批次 | 2 | 按用户要求跳过 |
| 4 | 按响应数量预分配解码向量 | 3 | 按用户要求跳过 |
| 5 | 实验位置场景、报告与原始证据 | 4 | 按用户要求跳过 |

第二批和第三批按函数及对应测试拆分 `zk_linear_ip.rs`。最终实验报告汇总组合性能和设计记录。

历史测试记录覆盖昨天的组合工作树，各中间提交未单独执行。格式化后的性能补测仍待继续。[实验报告](../../WILLOW_BALANCED_REFINEMENT_2026-11-09.md)

原有的两份 Willow PDF、timeline 图片新增及原位置删除留在工作区。实验目录的 `.gitattributes` 禁止换行转换，以保留证据清单绑定的原始字节。

## 数据审阅范围

业务代码差异、测试、构建配置和实验脚本已读取。下列数据及日志在本次提交阶段未逐行通读，保留前轮生成过程、哈希清单、汇总与失败测试记录作为审阅依据。本次未重新执行这些校验。

- [balance2-baseline-profile.log](balance2-baseline-profile.log)
- [balance2-baseline-profile.txt](balance2-baseline-profile.txt)
- [balance2-capacity-current.log](balance2-capacity-current.log)
- [balance2-capacity-previous.log](balance2-capacity-previous.log)
- [balance2-client-profile.log](balance2-client-profile.log)
- [balance2-client-profile.txt](balance2-client-profile.txt)
- [balance2-codec-build.log](balance2-codec-build.log)
- [balance2-codec-identity.json](balance2-codec-identity.json)
- [balance2-codec-paired.jsonl](balance2-codec-paired.jsonl)
- [balance2-codec-suffix-paired.jsonl](balance2-codec-suffix-paired.jsonl)
- [balance2-crt-build.log](balance2-crt-build.log)
- [balance2-crt-identity.json](balance2-crt-identity.json)
- [balance2-crt-paired.jsonl](balance2-crt-paired.jsonl)
- [balance2-dense-harness2-build.log](balance2-dense-harness2-build.log)
- [balance2-dense-harness2-identity.json](balance2-dense-harness2-identity.json)
- [balance2-encoding-repeat-paired.jsonl](balance2-encoding-repeat-paired.jsonl)
- [balance2-evidence-sha256.json](balance2-evidence-sha256.json)
- [balance2-final-build.log](balance2-final-build.log)
- [balance2-final-identity.json](balance2-final-identity.json)
- [balance2-final-paired.jsonl](balance2-final-paired.jsonl)
- [balance2-isolation-build.log](balance2-isolation-build.log)
- [balance2-isolation-identity.json](balance2-isolation-identity.json)
- [balance2-isolation-paired.jsonl](balance2-isolation-paired.jsonl)
- [balance2-matrix-build.log](balance2-matrix-build.log)
- [balance2-matrix-identity.json](balance2-matrix-identity.json)
- [balance2-matrix-paired.jsonl](balance2-matrix-paired.jsonl)
- [balance2-matrix-profile.log](balance2-matrix-profile.log)
- [balance2-matrix-profile.txt](balance2-matrix-profile.txt)
- [balance2-msm-build.log](balance2-msm-build.log)
- [balance2-msm-identity.json](balance2-msm-identity.json)
- [balance2-msm-paired.jsonl](balance2-msm-paired.jsonl)
- [balance2-mutation-batch-weight-test.log.gz](balance2-mutation-batch-weight-test.log.gz)
- [balance2-mutation-batch-weight.log](balance2-mutation-batch-weight.log)
- [balance2-mutation-checks.json](balance2-mutation-checks.json)
- [balance2-mutation-commitment-sign-test.log.gz](balance2-mutation-commitment-sign-test.log.gz)
- [balance2-mutation-commitment-sign.log](balance2-mutation-commitment-sign.log)
- [balance2-mutation-crt-reduction-test.log.gz](balance2-mutation-crt-reduction-test.log.gz)
- [balance2-mutation-crt-reduction.log](balance2-mutation-crt-reduction.log)
- [balance2-mutation-failed-half-test.log.gz](balance2-mutation-failed-half-test.log.gz)
- [balance2-mutation-failed-half.log](balance2-mutation-failed-half.log)
- [balance2-perf.log](balance2-perf.log)
- [balance2-postfmt-build.log](balance2-postfmt-build.log)
- [balance2-postfmt-identity.json](balance2-postfmt-identity.json)
- [balance2-refined-build.log](balance2-refined-build.log)
- [balance2-refined-identity.json](balance2-refined-identity.json)
- [balance2-resource-inventory.json](balance2-resource-inventory.json)
- [balance2-signed-sampling-build.log](balance2-signed-sampling-build.log)
- [balance2-signed-sampling-identity.json](balance2-signed-sampling-identity.json)
- [balance2-signed-sampling-paired.jsonl](balance2-signed-sampling-paired.jsonl)
- [balance2-stop-check.json](balance2-stop-check.json)
- [balance2-verified-binary.json](balance2-verified-binary.json)
- [balance2-verified-source-sha256.json](balance2-verified-source-sha256.json)
- [balance2-verified-tests.log](balance2-verified-tests.log)
- [comparisons.json](comparisons.json)
- [evidence-import.json](evidence-import.json)
- [source-check.json](source-check.json)
- [summary.csv](summary.csv)
- [supplemental-summary.json](supplemental-summary.json)
