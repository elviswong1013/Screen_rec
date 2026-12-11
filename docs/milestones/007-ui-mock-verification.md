# 007 前端 mock 与界面复核记录

- 日期：2026-11-11
- 范围：REQ-9 控件、启动计划与呈现，以及 REQ-7 前端元数据合并。
- 结论：**本范围 mock 检查通过，不代表真实 Tauri/原生边框验收。** 规格仍为 Approved。

## 自动检查

`node tests/ui/region_controls.test.cjs` 最新日志记录 **46 PASS / 0 FAIL**。覆盖三档画质与边框/光标/帧率组合、混合目标作用域、DTO/摘要/确认签名、revision/终态/sticky/pending 合并及真实 headless Chrome 的 mock 控件交互。

- 日志：`C:\Users\elvis\AppData\Local\Temp\opencode\screen_rec-007-ui-copy-green\region_controls.green.log`。
- 测试 SHA256：`57C13A31CB483EF283BD67D5D926EE6CE8ECB1DCE751ABB8C3840AEF8EB4B1C2`，机械修正前后相同；父会话另行核对当前值。
- 父会话实际执行 `node --check ui/app.js`，退出成功。

前端 pending 合并循环已关闭；本次最后修正只作用于 `routeCard` 显示层：相同 code **且** message 的 error/borderError 仅显示一次，删除盲目追加的重复后缀。不同诊断仍显示；error、borderError、stopNotice 与状态数据均保留，不改变布局或样式。

## Designer 实际浏览器复核

原检查通过宽屏 1280×900、窄屏 800×900、唯一光标开关、Tab/Space 独立切换、两次 Ctrl+Enter 确认、非终态/完成警告及 mock 重载后的手工快照恢复。首次发现所属路重复错误块，未将该次检查记为整体通过。

机械修正后 focused 复查的实际 DOM：

- 故障后及完成后所属路均只有一个相同错误块，“请检查成品”只出现一次；冻结元数据仍显示“范围边框：异常关闭”。
- 完成后保持 done；其他路活动时保持 recording，只有非终态 warning，完成后同一 sticky warning 仍保留。

父会话已读取复查 JSON 和完成态截图。证据目录：`C:\Users\elvis\AppData\Local\Temp\opencode\007-ui-design-review\`。

- 原始：`review-results.json` 与 `wide-warning-active-1280x900.png`，保留首次失败证据。
- 修正后：`afterfix-results.json`、`afterfix-wide-warning-active-1280x900.png`、`afterfix-wide-warning-done-1280x900.png`。

## 明确未通过的范围

浏览器重载后手工注入 snapshot，不是真实 Tauri 进程快照恢复；mock 警告不是后端故障传播证明。原生边框像素、排除、焦点、穿透、真实指针开关及 B3 接线仍待实施/运行验证。未据此构建替换用户当前应用、安装、提交或推送。
