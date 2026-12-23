<p align="center"><img src="assets/banner.png" alt="FetchTree banner" width="100%"></p>

# FetchTree

**本地数据获取决策引擎。** FetchTree 根据取数需求的特征给出通道决策，判读被拒信号，
维护声明式的逐站配方库，机械核验任务书是否逐字携带在册配方，检查抓取结果是否真正完整，
并生成本地离线健康看板。

[English](README.md)

- 单个静态 Rust 二进制，无运行时依赖，**不做任何网络请求**。
- **不保存 cookie、凭据或登录态**。
- **不**绕过反爬、不打码、不伪造指纹、不轮换代理。遇到验证码、登录墙或站点明示拒绝时，
  一律导向*停手 / 人工接管 / 官方通道*。

## 为什么需要它

取数失败很少是"网站挂了"，更多是通道选错（把 JS 空壳当静态页读）、信号误判
（把可关弹窗当成登录墙），或者把空页面当成"成功"。FetchTree 把这些规则做成带停表条件的
可执行决策树，让人或 Agent 每次得到同样的答案，并且能追溯理由。

## 安装

需要 Rust 1.85 或更高版本。

```bash
git clone <repository-url> fetchtree
cd fetchtree
cargo install --path . --locked
fetchtree --version
```

也可以只构建不安装：`cargo build --release`，然后运行 `./target/release/fetchtree --help`。

## 快速上手

```bash
# 这条 X 帖子该走哪个通道？
fetchtree decide --url https://x.com/a/status/1

# 整站爬取，200 页
fetchtree decide --need site_crawl --pages 200

# 用 JSON 传完整需求（覆盖同名参数）
fetchtree decide --json '{"need":"single_page","requires_js":true}'

# 429 意味着什么？哪些做法是禁忌？
fetchtree signal 429

# 这个 URL 命中哪条配方？（输出须逐字随书的原文）
fetchtree recipes match https://www.bilibili.com/video/BV1

# 任务书是否逐字携带了在册配方？
fetchtree gate taskbook.md

# 抓取结果真的完整吗？（HTTP 200 不算成）
fetchtree accept result.json

# 离线健康检查与静态看板
fetchtree health
fetchtree dashboard --out ./dashboard     # 打开 dashboard/index.html

# 交互式本地工作台（仅回环地址，离线，零密钥）
# 填写请求看决策、粘贴或载入任务书跑配方门、提交抓取结果做验收、查看健康状态
fetchtree serve                           # http://127.0.0.1:8765/（--port 0 随机端口）

# 零密钥离线演示：决策、配方门、结果验收与看板
fetchtree demo --out ./demo
```

## 命令

| 命令 | 作用 | 退出码 |
|---|---|---|
| `decide` | 主通道、降级链、停表条件、配方、理由 | 0，输入非法 1 |
| `signal <s>` / `signals` | 被拒信号判读 / 列出信号 | 0，未知信号 1 |
| `channels` | 通道登记及验证状态 | 0 |
| `recipes list\|show <site>\|match <text>` | 配方库（`--dir` 可覆盖） | 0、1、2 库无效 |
| `gate <taskbook>` | 配方随书门（`--recipes DIR`，环境变量 `RECIPE_GATE_DIR`） | 0 通过，2 不通过，1 IO 错误 |
| `accept <result.json>` | 结果回读验收 | 0 接受，2 拒绝，1 IO 错误 |
| `ledger <attempts.json>` | 同法失败账（第 2 次失败必须换路） | 0、1 |
| `health` | 离线健康检查；可选 `--probe name=cmd`、`--core name` | 0，2 有 FAIL |
| `dashboard --out DIR` | 静态离线 HTML + JSON | 0、2 |
| `serve` | 交互式本地工作台，仅回环地址（`--bind 127.0.0.1`、`--port 8765`）；只接受 `Host` 为 `127.0.0.1`、`localhost`、`[::1]`（可带端口），其他返回 403 | 持续运行直至停止，绑定/端口非法为 1 |
| `demo --out DIR` | 离线演示 | 0 |
| `self-test` | 内置决策（16）、判读表（13）、配方门（8）用例 | 0、2 |

`api_covers` 默认值：在库函数、工作台 API 中，省略 `api_covers` 时默认等于 `has_api`。`decide` 命令行
保持参考 CLI 的行为：先按命令行开关构造请求，此时只有给出 `--api-covers` 或 `--has-api` 时 `api_covers`
才为真，`--json` 对象只覆盖其中出现的字段。因此 `fetchtree decide --json '{"need":"structured","has_api":true}'`
按 `api_covers=false` 路由（`firecrawl_local`），而同一对象交给库函数或 `POST /api/decide` 时按
`api_covers=true` 路由（`official_api_connector`）。在命令行 `--json` 输入中如有影响请显式写出
`"api_covers"`；工作台界面总会显式发送该字段。

每个子命令都接受 `--help` 或 `-h`（可出现在参数中的任意位置），打印该子命令自己的英文帮助并以 0 退出，不会执行命令、启动服务或写文件。帮助判定规则：`--help`、`-h` 及 `--HELP` 等大小写变体，在 `--` 之前的任何位置都视为帮助请求。裸写的 `help`、`HELP` 或 `-help` 只有在不是选项值、也不处于该命令接受的位置参数槽时，才视为帮助请求。例外：`gate`、`accept`、`ledger` 的位置参数是文件，若当前目录存在同名文件，裸写的 help 就作为该文件处理，否则视为帮助请求；因此存在任务书 `help` 时 `gate help` 会检查该文件，不存在时打印帮助。注意：当不存在名为 `help` 的文件、`gate help` 因此打印帮助时，该文件实际上是缺失的；要得到“文件缺失”错误，请使用 `gate ./help` 或 `gate -- help`。`recipes` 和 `signal` 的位置参数不是文件名，其中的裸写 help 仍视为帮助。除 `decide`（保持参考 CLI 行为）外，`--` 表示选项结束，其后的参数按位置参数处理，因此 `gate -- help` 读取文件 `help`。未知选项，以及不接受位置参数的命令收到的多余位置参数，都按用法错误处理（退出码 1），不会启动服务或写文件。

## 决策树

优先级顺序（与参考实现一致）：

1. **已遇验证码** → 停手，交人工或走正门 API，不打码、不反复重试。
2. **本人账号数据、写动作或需登录内容** → 已登录浏览器或官方连接器。
3. **X 公开内容** → FxEmbed 镜像，禁直抓 x.com。
4. **platform-a 可关弹窗** → 浏览器任务 + 弹窗配方；关不掉才按登录墙处理。
5. **有官方 API 且覆盖需求** → 接口层先行，保留 UI 降级路。
6. **实时状态**（价格、库存、账号状态） → 活页或连接器，搜索摘要不作数。
7. **搜索 / 发现** → 先搜，再回溯一手原文。
8. **整站爬取或超过 20 页** → 本地爬虫，限速并设页数上限。
9. **交互型** → 浏览器任务。
10. **JS 单页** → 无头渲染；**结构化** → 本地抽取；其余 → 文本抓取。

未验证的通道永远不会被选为主通道。

## 配方库

来自源 playbook 的 7 个平台：`amazon`、`bilibili`、`platform-a`、`wechat`、
`x`、`xiaohongshu`、`youtube`。

- `recipes/<site>.md`：任务书须逐字携带的随书行，单源。
- `platforms/<site>.toml`：声明式 playbook，包含通道顺序、命令、带日期的源记录实测、
  被拒判读、合规说明，以及证据状态（`verified`、`present_unverified`、`unverified`）。

两者一旦漂移，`health` 会判 FAIL。状态只反映源 playbook 中记录的证据，FetchTree 不会实时探测平台。

<p align="center"><img src="assets/chart-platform-status.png" alt="平台证据状态" width="90%"></p>

## 配方随书门

站点别名匹配不区分大小写，忽略不可见字符和 HTML 实体，并把中文句号 `。` 当作 `.`（因此 `X。com` 也会被拦下）；这比参考实现更严格。

任务书只要提到在册站点的任一 alias，就必须有 `## 站点配方` 节，并在空白归一后逐字包含该站
每一条随书行。对在册站点写"无在册站点配方"判不通过。配方库缺失时，单独运行配方门会判失败，
不会静默放行。

## 结果验收

```json
{"status": 200, "body": "Widget price USD 12.00", "required_fields": ["price"],
 "fields": {"price": "12.00"}, "qualifiers": ["USD"], "need": "live_state", "source_kind": "live_page"}
```

匹配前会先归一化正文：解码 HTML 实体（数字实体和常见命名实体）、去除不可见/格式字符、折叠全角 ASCII、
把西里尔/希腊同形字母折叠为拉丁字母；`c a p t c h a`、`c.a.p.t.c.h.a` 这类逐字母分隔的写法会被合并。
还能识别 "Press & Hold"、"Slide right to complete the puzzle"、"Pardon Our Interruption"、`cf-turnstile`
等验证页用语，以及登录提示 "登录后查看全部内容"。

以下情况判拒绝，并给出失败分类：正文为空；验证码页、登录页、明示拒绝页；必需字段缺失或为空；
限定词丢失；实时状态需求却来自搜索摘要或缓存；HTTP 401/403/429 及其他错误。

## 看板

<p align="center"><img src="assets/dashboard-preview.png" alt="FetchTree 看板" width="80%"></p>

静态 HTML 与 JSON，本地生成，不引用外部资源，可直接用 `file://` 打开。

## 验证

<p align="center"><img src="assets/chart-parity.png" alt="与源实现的一致性" width="90%"></p>

一致性图的读法：决策柱表示 57,600 组输入的**路由不一致数为 0**。决策**文本**一致（0 处不一致）的前提是
做了已记录的措辞中性化，其中包括去掉 11,136 行源 `forbidden` 末尾的策略出处；不去掉时，文本在这
11,136 处不同（全部在 `forbidden` 字段），路由不受影响。配方门柱表示 2,657 份任务书 0 处不一致。

`docs/demo-output/` 中提交的演示输出由 `fetchtree demo` 生成；`cargo test` 会把演示重新生成到临时目录，
任何已提交文件与二进制输出不一致时测试失败（演示生成是确定性的，不含时间戳）。

<p align="center"><img src="assets/chart-performance.png" alt="实测 CLI 延迟" width="90%"></p>

实测结果、覆盖率、已记录的差异与已知限制见 [FINAL_RELEASE_SPEC.md](FINAL_RELEASE_SPEC.md)。

## 开发

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## 许可证

可选择 [MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE) 任一许可证。

请只用于你有权访问的数据，并遵守 robots.txt 与站点条款。
