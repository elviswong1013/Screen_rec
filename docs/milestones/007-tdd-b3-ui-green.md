# 007 TDD B3 UI Green（机械单点）

日期：2026-11-12

## 范围

仅实现已批准的 007 v3 REQ-7/REQ-9、B3-AC13 文案修正：`unavailable` 状态从“范围边框：异常关闭”改为“范围边框：不可用”。未修改其他生产代码、测试、控件、布局、API、route-state、依赖或 Rust 代码。

## 精确差异

`ui/app.js:1176` 相对 parent freeze `app-before-green.js` 只有这一行不同，文件行数均为 1964：

```diff
-      closed: '范围边框：已关闭', unavailable: '范围边框：异常关闭',
+      closed: '范围边框：已关闭', unavailable: '范围边框：不可用',
```

- 修改前 `ui/app.js` SHA-256：`08B44ECBFDFC81DB427306A71F7707C3DA347F0C9EE03855927639226592E10A`
- 修改后 `ui/app.js` SHA-256：`FA337DFFA623FDF3413C70BCFCD79F4C99037C6940C0312B870BE153B207C398`

## 验证

- `node tests/ui/region_controls.test.cjs`：exit 0；47 PASS、0 FAIL，输出“全部通过”。
- `node --check ui/app.js`：exit 0；stderr 为空。
- 冻结测试 `tests/ui/region_controls.test.cjs` SHA-256 保持为 `8FB8F90459B41EBA2C3A0669266C58BCF88DBA5B06FDE434DF864B2EA6F1706A`，并与 parent freeze 的 `region_controls.test.cjs` 逐字节相同。

原始 UTF-8 命令、stdout、stderr、exit 记录及差异/哈希摘要位于：

`C:\Users\elvis\AppData\Local\Temp\opencode\screenrec-007-b3-ui-green-20261111`

其中 `integrity-and-diff.json` 记录单行差异、修改前后哈希、47/0 计数、退出码和测试二进制一致性。

## 验收边界

本次仅是现有 Node headless mock runner 的 focused UI green 与语法检查，不是 Native、完整功能、全前端回归或运行时验收。未执行浏览器交互、Tauri/Win32、Cargo、安装或提交。007 规格状态仍为 Approved。
