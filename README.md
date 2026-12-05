# asmrone-rs

一个用 Rust 编写的 [asmr.one](https://asmr.one) 命令行客户端与类型化异步 SDK。

- **`asmrone` CLI**：浏览、搜索、查看作品，下载音轨与封面，管理播放列表、评价与推荐。
- **`asmrone-sdk`**：对 asmr.one 公开 API 的分层封装，可直接作为库依赖使用。

项目已对全部端点做过真实端到端验证（匿名只读 + 登录态读写），并保留了离线回归测试，`cargo test` 无需网络即可运行。

---

## 目录

- [特性](#特性)
- [安装](#安装)
- [快速开始](#快速开始)
- [全局选项与环境变量](#全局选项与环境变量)
- [配置文件](#配置文件)
- [命令参考](#命令参考)
- [高级搜索语法](#高级搜索语法)
- [JSON 输出](#json-输出)
- [镜像与代理](#镜像与代理)
- [作为 SDK 使用](#作为-sdk-使用)
- [项目结构](#项目结构)
- [开发与测试](#开发与测试)
- [已知的服务端行为](#已知的服务端行为)
- [常见问题](#常见问题)
- [许可证](#许可证)

---

## 特性

| 能力 | 说明 |
|---|---|
| 浏览与搜索 | 支持分页、8 种排序字段、升降序，以及 `$tag:…$` 高级过滤语法 |
| 作品详情 | 元数据、评分、社团、声优、标签、音轨树 |
| 下载 | 流式下载、并发控制、断点续传（`Range`）、glob 包含/排除过滤、封面一并下载 |
| 登录态 | 未提供凭据时自动以内置 `guest` 账号登录；令牌缓存到磁盘并自动恢复；支持播放列表、评价、投票、个性化推荐 |
| 稳健传输 | 客户端级 `read_timeout`（只对空闲超时），大文件不会被总时限截断；5xx/429 指数退避重试 |
| 多镜像 | `original` / `mirror-100` / `mirror-200` / `mirror-300` 一键切换 |
| 机器可读 | 全局 `--json`，所有命令都能输出结构化 JSON |
| 离线友好 | 单元测试与集成测试均不依赖网络；联网测试由环境变量显式开启 |

---

## 安装

### 预编译二进制（GitHub Releases）

每个 `v*` 标签都会由 GitHub Actions 构建多平台产物，直接下载解压即可：

| 平台 | 目标三元组 | 产物 |
|---|---|---|
| Linux x86_64（glibc） | `x86_64-unknown-linux-gnu` | `asmrone-<tag>-x86_64-unknown-linux-gnu.tar.gz` |
| Linux aarch64（glibc） | `aarch64-unknown-linux-gnu` | `asmrone-<tag>-aarch64-unknown-linux-gnu.tar.gz` |
| Linux x86_64（musl） | `x86_64-unknown-linux-musl` | `asmrone-<tag>-x86_64-unknown-linux-musl.tar.gz` |
| Linux aarch64（musl） | `aarch64-unknown-linux-musl` | `asmrone-<tag>-aarch64-unknown-linux-musl.tar.gz` |
| macOS Intel | `x86_64-apple-darwin` | `asmrone-<tag>-x86_64-apple-darwin.tar.gz` |
| macOS Apple Silicon | `aarch64-apple-darwin` | `asmrone-<tag>-aarch64-apple-darwin.tar.gz` |
| Windows x64 | `x86_64-pc-windows-msvc` | `asmrone-<tag>-x86_64-pc-windows-msvc.zip` |

每个压缩包都附带同名的 `.sha256` 校验文件。

```bash
# macOS Apple Silicon 示例
curl -L -O https://github.com/fireinrain/asmrone-rs/releases/latest/download/asmrone-v0.1.0-aarch64-apple-darwin.tar.gz
shasum -a 256 -c asmrone-v0.1.0-aarch64-apple-darwin.tar.gz.sha256
tar -xzf asmrone-v0.1.0-aarch64-apple-darwin.tar.gz
sudo install -m 755 asmrone /usr/local/bin/
```

### 从 crates.io 安装

```bash
cargo install asmrone-cli   # 安装 CLI，可执行文件名为 asmrone
```

SDK 单独可用：

```toml
[dependencies]
asmrone-sdk = "0.1"
```

### 从源码构建

需要 Rust **1.85+**（`edition = 2024`）。

```bash
git clone https://github.com/fireinrain/asmrone-rs.git
cd asmrone-rs

# 方式一：直接构建二进制
cargo build --release
./target/release/asmrone --help

# 方式二：安装到 PATH
cargo install --path bins/asmrone-cli
asmrone --help
```

构建产物为单个二进制 `asmrone`，无运行时依赖。

---

## 快速开始

```bash
# 1. 确认能连上 API
asmrone health

# 2. 浏览最新作品
asmrone works --page-size 10

# 3. 搜索（支持高级语法）
asmrone search '$tag:耳かき$' --page-size 10

# 4. 查看作品详情（含音轨树）
asmrone work RJ01400566 --tracks

# 5. 下载整个作品到 ./downloads
asmrone download RJ01400566 -o ./downloads

# 6. 需要登录的功能：未提供凭据时自动使用内置 guest 账号
asmrone recommend for-user        # 个性化推荐
asmrone playlist list --filter owned

# 想用自己的账号时再手动登录，覆盖 guest 会话
asmrone login your-user-name            # 交互式输入密码
```

---

## 全局选项与环境变量

所有子命令都共享以下选项，可写在命令的任意位置：

| 选项 | 环境变量 | 说明 |
|---|---|---|
| `--config <PATH>` | `ASMRONE_CONFIG` | 指定 TOML 配置文件路径 |
| `--mirror <NAME>` | `ASMRONE_MIRROR` | 镜像：`original`、`mirror-100`、`mirror-200`、`mirror-300`（也接受 `100`/`200`/`300`、`latest` 等别名） |
| `--base-url <URL>` | `ASMRONE_BASE_URL` | 完全覆盖 API 基地址（优先级高于 `--mirror`） |
| `--token <JWT>` | `ASMRONE_TOKEN` | 直接使用指定 Bearer 令牌，跳过本地缓存 |
| `--proxy <URL>` | `ASMRONE_PROXY` | 代理，支持 `http` / `https` / `socks5` |
| `--timeout <SECONDS>` | — | 请求超时（默认 30 秒）。只对**空闲**连接生效，持续传输中的下载不会被中断 |
| `--retries <N>` | — | 单请求最大尝试次数（默认 3，指数退避 500ms 起） |
| `--json` | — | 输出机器可读 JSON 而非表格 |
| `-v` / `-vv` / `-vvv` | — | 日志级别：`info` / `debug` / `trace`（默认只输出 `warn`） |

> 优先级：命令行参数 > 环境变量 > 配置文件 > 内置默认值。

---

## 配置文件

用 `asmrone login` 手动登录成功后会记住用户名（自动 guest 登录不写入该字段）。配置文件由 `--config` 或 `ASMRONE_CONFIG` 指定；未指定时按平台默认目录解析：

| 平台 | `config.toml` 默认路径 |
|---|---|
| Linux | `~/.config/asmrone/config.toml` |
| macOS | `~/Library/Application Support/asmrone/config.toml` |
| Windows | `%APPDATA%\asmrone\config.toml` |

所有字段都是可选的，允许部分配置：

```toml
mirror = "mirror-200"        # original | mirror-100 | mirror-200 | mirror-300
base-url = "https://api.asmr.one/api"
proxy = "socks5://127.0.0.1:1080"
timeout = 60                 # 秒
retries = 5
username = "your-user-name"        # 手动 login 后写入；guest 自动登录不写入
output-dir = "/data/asmr"    # 预留字段，当前下载仍以 --output 为准
```

登录令牌缓存在独立的 `tokens.json` 中，路径固定为 `$XDG_CONFIG_HOME/asmrone/tokens.json`，未设置 `XDG_CONFIG_HOME` 时回退到 `~/.config/asmrone/tokens.json`（**与 `config.toml` 的目录规则不同**，跨平台都是这一套）。

令牌按 `base_url|username` 分条存储，并记录 JWT 的 `exp` 过期时间；过期后不会自动用于请求。

自动 guest 登录产生的令牌同样写入该缓存，因此第二次运行不需要重新认证。

`logout` 只清除当前基地址下、与当前令牌对应的那一条缓存；下次运行需要登录的命令时会重新回退到 guest 账号。

---

## 命令参考

### 认证

```bash
asmrone login [NAME] [--password <PASSWORD>]
asmrone whoami
asmrone logout
```

- 省略 `NAME` 会交互式提示；省略 `--password` 会从终端读取（非 TTY 时从 stdin 读取，便于管道）。
- 登录成功后令牌写入 `tokens.json`，用户名写入 `config.toml`，后续命令自动恢复会话。
- **无需手动登录**：需要认证的命令（`whoami`、`recommend for-user`、`playlist`、`review`、`vote`）在没有 `--token` 也没有可用缓存令牌时，会自动以内置 `guest` / `guest` 账号登录，并把令牌写入缓存。显式 `asmrone login` 仍然优先，登录自己的账号后 guest 会话即被取代。

```bash
asmrone login your-user-name
# 输出：logged in as your-user-name (https://api.asmr.one/api)

asmrone whoami
# 输出：your-user-name
#         email ...
#         logged in true
```

### 健康检查

```bash
asmrone health
```

API 返回纯文本 `OK` 时会直接打印该文本（SDK 同时兼容纯文本与 JSON 两种响应）。

### 浏览与搜索

```bash
asmrone works [--page N] [--page-size N] [--order FIELD] [--sort asc|desc]
asmrone search <KEYWORD> [--page N] [--page-size N] [--order FIELD] [--sort asc|desc]
```

`--order` 可选值：

| 值 | 含义 |
|---|---|
| `release`（默认） | 发售日 |
| `create-date` | 上架时间 |
| `rating` | 评分（见[已知行为](#已知的服务端行为)） |
| `dl-count` | 下载量 |
| `price` | 价格 |
| `rate-average` | 平均分 |
| `review-count` | 评价数 |
| `random` | 随机 |

`--sort` 为 `asc` 或 `desc`（默认 `desc`）。

> CLI 的 `--order` 只暴露上表 8 个取值；SDK 的 `SortOrder` 还包含 `Id`、`Nsfw`、`BetterRandom`（`betterRandom`），可用 `api::works::list_raw` 直接传原始参数使用。

```bash
asmrone works --order dl-count --sort desc --page-size 20
asmrone search "asmr" --order release --sort desc
asmrone search '$tag:耳かき$ $-age:adult$' --page-size 30
```

### 作品详情与音轨

```bash
asmrone work <ID> [--tracks]
asmrone tracks <ID>
```

`<ID>` 接受多种写法，均可解析为同一个数字 ID：

- `RJ01400566`
- `01400566` / `1400566`
- 含该编号的 URL 或文本（如 `https://www.dlsite.com/.../RJ01400566.html`）

```bash
asmrone work RJ01400566
asmrone work https://www.dlsite.com/maniax/work/=/product_id/RJ01400566.html --tracks
asmrone tracks RJ01400566
```

`work` 输出一张卡片（评分、下载量、时长、价格、社团、声优、标签、字幕/adult 标记、我的评分与进度）；`--tracks` 会追加音轨树表格。`tracks` 只输出音轨树。

### 下载

```bash
asmrone download <ID>... [OPTIONS]
```

| 选项 | 默认 | 说明 |
|---|---|---|
| `-o, --output <DIR>` | `.` | 输出根目录 |
| `--overwrite` | 关 | 覆盖已存在文件（否则跳过） |
| `--no-cover` | 关 | 不下载封面（默认会写 `cover.jpg`） |
| `--flatten` | 关 | 丢弃目录层级，全部平铺到作品目录 |
| `--no-resume` | 关 | 关闭断点续传（默认开启） |
| `--include <GLOB>` | 无 | 只下载匹配的路径，可重复 |
| `--exclude <GLOB>` | 无 | 跳过匹配的路径，可重复 |
| `--concurrency <N>` | `4` | 并发下载文件数 |

目录布局：

```
<output>/<RJxxxxxxxx> <作品标题>/
├── cover.jpg                 # 未指定 --no-cover 时
└── <原始音轨相对路径...>      # 如 01/01_xxx.mp3
```

作品目录名由 `format_work_id` 生成，规则与网页端 `formatProductID` 一致：编号 > 100,000,000 原样输出，≥ 1,000,000 补足 8 位（`RJ01400566`），其余补足 6 位。作品标题中的 `/`、`\`、`:` 与控制字符会被替换为 `_`；标题为空时目录名退化为纯 ID。

传输细节：

- 每个文件先写入 `<file>.part`，完成后原子重命名到目标路径。
- 中断后再次运行会自动发送 `Range: bytes=N-` 续传；若服务端忽略 `Range`（返回 200），会丢弃陈旧前缀重新下载，保证内容一致。
- `.part` 已达到预期大小时直接落盘，不再传输。
- 服务端返回 416 视为已完成，直接跳过。
- `--include` / `--exclude` 使用 `*`、`?` 通配符；模式不含 `/` 时同时匹配完整路径与文件名（`*.mp3` 能命中 `Disc 1/01.mp3`）。
- **封面不受 glob 过滤影响**，只要没加 `--no-cover` 就会下载。
- `--flatten` 会把目录层级压平，同名文件自动去重（追加序号）。
- 单个文件失败会记录到 stderr，最终以非零退出码返回失败数量。

```bash
# 下载两个作品到指定目录
asmrone download RJ01400566 RJ01234567 -o ./downloads

# 只下文本类音轨（封面仍会下载，可用 --no-cover 关闭）
asmrone download RJ01400566 -o ./out --include '*.txt' --no-cover

# 只下音频，排除图片
asmrone download RJ01400566 -o ./out --exclude '*.jpg' --exclude '*.png' --concurrency 8
```

### 封面

```bash
asmrone cover <ID> [--kind main|sam|thumb] [-o <FILE>]
```

| `--kind` | 说明 |
|---|---|
| `main`（默认） | 主图 |
| `sam` | 预览图（较小） |
| `thumb` | 缩略图（240×240） |

省略 `-o` 时保存为当前目录下的 `RJxxxxxxxx.jpg`（如 `RJ01400566.jpg`）。

SDK 侧 `CoverKind` 还接受别名：`detail`（= `main`）、`sample`（= `sam`）、`thumbnail`/`240x240`（= `thumb`）；CLI 的 `--kind` 只暴露 `main`/`sam`/`thumb` 三个值。

```bash
asmrone cover RJ01400566 --kind sam -o ./covers/sam.jpg
```

### 标签 / 社团 / 声优

```bash
asmrone tags list <tags|circles|vas>
asmrone tags show <tags|circles|vas> <ID>
```

- `tags` 的 ID 为数字（标签 ID）。
- `circles` 的 ID 为社团 UUID。
- `vas` 的 ID 为声优 UUID（必须是真实 UUID，伪 UUID 会明确报错）。

`show` 会同时统计该条目下的作品总数（通过 `/tags|circles|vas/{id}/works` 的 `pagination.totalCount`）。

```bash
asmrone tags list tags
asmrone tags show tags 305
asmrone tags show circles <uuid>
asmrone tags show vas <uuid>
```

### 播放列表

```bash
asmrone playlist list   [--page N] [--page-size N] [--filter all|owned|liked]
asmrone playlist show   <ID> [--page N] [--page-size N]
asmrone playlist create <NAME> [--description <TEXT>] [--privacy private|known|public]
asmrone playlist delete <ID>
asmrone playlist add    <ID> <WORK_ID>...
asmrone playlist remove <ID> <WORK_ID>...
asmrone playlist like   <ID>
asmrone playlist unlike <ID>
```

`--filter`：`all`（默认）、`owned`（我的）、`liked`（我点赞的），也接受 `mine` / `favorite` 别名。

`--privacy`：`private`（默认，0）、`known`（1，仅链接可见）、`public`（2）；也接受数字 `0`/`1`/`2` 与 `shared` 别名（等同 `known`）。

```bash
asmrone playlist create "睡前" --description "助眠合集" --privacy private
asmrone playlist add <PLAYLIST_ID> RJ01400566 RJ01234567
asmrone playlist show <PLAYLIST_ID>
asmrone playlist remove <PLAYLIST_ID> RJ01234567
asmrone playlist delete <PLAYLIST_ID>
```

> 不能给自己的播放列表点赞——服务端会返回 `canNotLikeOwnPlaylist`。

### 推荐

```bash
asmrone recommend for-user [--keyword <TEXT>] [--page N] [--page-size N]
asmrone recommend popular  [--keyword <TEXT>] [--page N] [--page-size N]
asmrone recommend similar  <ID> [--keyword <TEXT>]
```

- `for-user` 需要登录（未提供凭据时自动使用 guest 账号）；内部先调用 `auth/me` 获取 `recommenderUuid` 再请求个性化列表。
- `popular` 为全站热门，可匿名调用。
- `similar` 基于作品邻近度推荐（见[已知行为](#已知的服务端行为)）；结果为空时会额外提示：该接口只对有收听历史的账号返回邻近作品（guest 账号通常没有历史）。

```bash
asmrone recommend for-user --page-size 30
asmrone recommend popular
asmrone recommend similar RJ01400566
```

### 评价

```bash
asmrone review list   [--page N] [--page-size N] [--filter marked|listening|listened|replay|postponed]
asmrone review set    <ID> [--rating 1-5] [--progress marked|listening|listened|replay|postponed] [--note <TEXT>]
asmrone review delete <ID>
```

`--filter`：`marked`（也接受 `mark`）、`listening`、`listened`、`replay`、`postponed`。

`review set` 至少需要 `--rating`、`--progress`、`--note` 之一；`--rating` 必须是 1–5；`--progress` 与 `--filter` 取值相同。

```bash
asmrone review set RJ01400566 --rating 5 --progress listened --note "很棒的助眠作品"
asmrone review list --filter listened
asmrone review delete RJ01400566
```

### 投票

```bash
asmrone vote <WORK_ID> <TAG_ID> --up
asmrone vote <WORK_ID> <TAG_ID> --down
```

`--up` 与 `--down` 互斥；两者都不传时默认为点赞（upvote）。标签 ID 可通过 `asmrone work <ID>` 的 `tags` 行或 `tags list tags` 获取。

```bash
asmrone vote RJ01400566 305 --up
```

---

## 高级搜索语法

`search` 的 `<KEYWORD>` 会被原样发送到 `/api/search/{keyword}`，并支持 asmr.one 的过滤语法。多个词项以空格分隔，按出现顺序保留。

| 语法 | 含义 |
|---|---|
| `hello world` | 自由文本（多词时以引号包裹为单个词项） |
| `"two words"` | 带空格的单个词项 |
| `-hello` | 排除包含 `hello` 的文本 |
| `$tag:耳かき$` | 标签包含「耳かき」 |
| `$-tag:耳かき$` | 排除该标签 |
| `$circle:サークル名$` | 按社团 |
| `$va:声優名$` | 按声优 |
| `$rate:4.5$` | 按评分 |
| `$price:0$` | 按价格 |
| `$sell:2024-01-01$` | 按发售日 |
| `$age:adult$` | 年龄分级 |
| `$duration:60$` | 时长 |
| `$lang:ja$` | 语言 |

命名空间别名：`tag`/`t`、`circle`/`c`、`va`/`v`、`duration`/`d`；其余使用完整名称。未闭合的 `$ns:value`（缺少结尾 `$`）也会被识别为部分词项，便于边输入边查询。

```bash
asmrone search '$tag:耳かき$ -sleep'
asmrone search '$va:佐倉綾音$ $rate:4.5$' --order rating
asmrone search '$circle:○○工房$ $duration:30$' --page-size 50
```

> SDK 侧若使用 `SearchQuery::validate_namespaces()`，未知命名空间会返回 `InvalidInput`。

---

## JSON 输出

所有命令都支持全局 `--json`，输出结构随命令而异：

```bash
asmrone works --json                          # { works: [...], pagination: { totalCount, ... } }
asmrone work RJ01400566 --json --tracks       # { work: {...}, tracks: [...] }
asmrone download RJ01400566 --json            # [ { workId, downloaded, skipped, failed, bytes } ]
asmrone cover RJ01400566 --json               # { work, path, bytes }
asmrone playlist show <ID> --json             # { playlist: {...}, works: {...} }
asmrone recommend for-user --json             # 与 works 相同结构
```

便于配合 `jq` 做脚本化处理：

```bash
asmrone works --json | jq -r '.works[].title'
asmrone recommend for-user --json | jq -r '.works[0].id'
```

---

## 镜像与代理

asmr.one 提供多个站点镜像，API 主机为 `api.<host>`：

| `--mirror` 值 | 站点 | API 主机 |
|---|---|---|
| `original`（默认） | asmr.one | `api.asmr.one` |
| `mirror-100` | asmr-100.com | `api.asmr-100.com` |
| `mirror-200` | asmr-200.com（当前「latest」） | `api.asmr-200.com` |
| `mirror-300` | asmr-300.com | `api.asmr-300.com` |

```bash
asmrone --mirror mirror-200 works
asmrone --proxy socks5://127.0.0.1:1080 health
ASMRONE_PROXY=http://127.0.0.1:7890 asmrone recommend for-user
```

> 登录令牌按 `base_url` 分条缓存；切换镜像后 guest 账号会自动重新登录，自己的账号则需要在新镜像上再执行一次 `asmrone login`。

---

## 作为 SDK 使用

```toml
[dependencies]
asmrone-sdk = { path = "crates/asmrone-sdk" }
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

### 最小示例

```rust
use asmrone_sdk::{Client, ClientConfig, api, query::WorkQuery};
use asmrone_sdk::util::format_work_id;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new(ClientConfig::default())?;

    let query = WorkQuery::new().page(1).page_size(10);
    let page = api::works::list(&client, &query).await?;

    println!("total = {}", page.pagination.total_count);
    for work in &page.works {
        println!("{} {}", format_work_id(work.id), work.display_title());
    }
    Ok(())
}
```

### 自定义客户端

```rust
use std::time::Duration;
use asmrone_sdk::{Client, ClientConfig, Mirror};

let client = Client::new(
    ClientConfig::builder()
        .mirror(Mirror::Mirror200)
        .timeout(Duration::from_secs(60))
        .connect_timeout(Duration::from_secs(10))
        .max_retries(5)
        .retry_backoff(Duration::from_millis(800))
        .proxy("socks5://127.0.0.1:1080")
        .build()?,
)?;
```

`Client` 是 `Clone` 且内部共享连接池，可放心在多任务间复用。

### 登录与会话

```rust
use asmrone_sdk::{Client, ClientConfig, Session};

let client = Client::new(ClientConfig::default())?;
let mut session = Session::with_default_cache(client);   // 令牌持久化到 tokens.json

// 用内置 guest 账号登录（未提供凭据时的默认行为）
let user = session.login_guest().await?;
println!("hello {}", user.name);

// 或用自己的账号登录并缓存
let user = session.login("your-user-name", "password").await?;
println!("hello {}", user.name);

// 下次启动直接恢复
let _ = session.restore("your-user-name")?;

// 需要时登出
session.logout()?;
```

`Session::new(client)` 不持久化；`Session::with_cache(client, path)` 使用自定义路径。

`Session::login_guest()` 等价于 `login("guest", "guest")`；账号与密码常量 `asmrone_sdk::GUEST_USERNAME` / `GUEST_PASSWORD` 也已导出，方便调用方自行判断当前会话是否为 guest。

### 下载

```rust
use asmrone_sdk::{Client, ClientConfig, DownloadOptions};

let client = Client::new(ClientConfig::default())?;

let mut options = DownloadOptions::new("./downloads");
options.concurrency = 8;
options.include = vec!["*.mp3".into()];
options.exclude = vec!["*.wav".into()];
options.resume = true;

let summary = asmrone_sdk::download::download_work(&client, 1400566, &options).await?;
println!(
    "downloaded {} / skipped {} / failed {} ({} bytes)",
    summary.downloaded, summary.skipped, summary.failed, summary.bytes
);
```

需要进度事件时用 `download_work_with_events`，通过 `tokio::sync::mpsc::unbounded_channel` 接收 `DownloadEvent`：`WorkStarted` / `FileStarted` / `FileProgress` / `FileFinished` / `FileSkipped` / `FileFailed` / `CoverFinished` / `WorkFinished`。跳过原因由 `SkipReason` 区分（`Exists` / `Filtered` / `NoUrl`）。

### 端点一览

| 模块 | 主要函数 |
|---|---|
| `api::system` | `health` |
| `api::auth` | `me`、`login`、`registration_status`、`register`、`change_password`、`start_password_reset`、`check_password_reset`、`reset_password`、`link_email`、`check_email_link`、`unlink_email` |
| `api::works` | `list`、`list_post`、`list_raw`、`info`、`detail`、`tracks`、`resolve_work_id` |
| `api::search` | `search`、`search_query`、`search_get`、`search_post`、`search_plain` |
| `api::media` | `cover`、`download`、`stream`、`verify_hash`、`cover_url`、`download_url`、`stream_url` |
| `api::taxonomy` | `tags`、`tag`、`tag_works`、`circles`、`circle`、`circle_works`、`vas`、`va`、`va_works` |
| `api::playlists` | `list`、`metadata`、`works`、`works_by_keyword`、`create`、`edit`、`delete`、`add_works`、`remove_works`、`like`、`unlike`、`liked_status`、`default_mark_target`、`work_exist_status` |
| `api::recommender` | `recommend_for_user`、`popular`、`item_neighbors`、`feedback` |
| `api::reviews` | `list`、`update`、`delete`、`export_to_playlist` |
| `api::votes` | `vote_tag`、`attach_tags` |

`*_url` 系列是纯函数，只拼接 URL 不做请求，适合自行交给其他 HTTP 客户端或播放器使用。

`api::works::info` 走 `/workInfo/{id}`（不附带令牌），`api::works::detail` 走 `/work/{id}`（已登录时自动附带 Bearer 令牌，响应会额外包含 `userRating`、`progress`）。CLI 的 `work`、`download` 使用后者。

### 错误处理

```rust
use asmrone_sdk::Error;

match api::works::detail(&client, 1400566).await {
    Ok(work) => println!("{}", work.display_title()),
    Err(err) if err.is_unauthorized() => eprintln!("令牌失效，请重新登录"),
    Err(err) if err.is_retryable() => eprintln!("服务端繁忙，稍后重试"),
    Err(err) => return Err(err.into()),
}
```

### 工具函数

```rust
use asmrone_sdk::util::{format_work_id, parse_work_id, format_bytes, format_duration};

assert_eq!(format_work_id(1400566), "RJ01400566");
assert_eq!(parse_work_id("https://www.dlsite.com/.../RJ01400566.html"), Some(1400566));
println!("{}", format_bytes(1_234_567));       // 1.2 MiB
println!("{}", format_duration(3725));          // 1:02:05
```

---

## 项目结构

```
asmrone-rs/
├── Cargo.toml                  # workspace 根
├── README.md
├── checklist.txt               # 端到端验收记录
├── crates/asmrone-sdk/         # 库：客户端 + 端点 + 领域模型 + 下载
│   ├── src/
│   │   ├── lib.rs
│   │   ├── client.rs           # HTTP 传输、重试、认证头
│   │   ├── config.rs           # ClientConfig / Mirror
│   │   ├── error.rs            # Error 分类
│   │   ├── query.rs            # QueryParams / WorkQuery
│   │   ├── util.rs             # ID 解析、单位格式化
│   │   ├── auth.rs             # JWT 解析、令牌缓存、Session
│   │   ├── download.rs         # 流式下载、断点续传、过滤
│   │   ├── api/                # 10 个端点模块
│   │   └── domain/             # 纯模型与搜索语法（无 I/O）
│   └── tests/
│       ├── download_transfer.rs    # 离线：本地假服务器验证传输行为
│       └── live_authenticated.rs   # 联网：环境变量门控的登录态测试
└── bins/asmrone-cli/           # 二进制 asmrone
    └── src/
        ├── main.rs
        ├── cli.rs              # clap 命令定义
        ├── app.rs              # 配置合并、客户端构建、分发
        ├── config.rs           # config.toml 读写
        ├── render.rs           # 表格 / JSON 渲染
        └── commands/           # 每组命令一个模块
```

---

## 开发与测试

```bash
# 快速检查
cargo check --workspace --all-targets

# 离线测试（默认，不需要网络）
cargo test --workspace

# 质量门
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace
```

### 联网端到端测试

[tests/live_authenticated.rs](crates/asmrone-sdk/tests/live_authenticated.rs) 覆盖 CLI 未暴露的 SDK 函数，默认全部跳过。设置令牌后才会真实请求 API：

```bash
TOKEN=<你的 JWT>
ASMRONE_LIVE_TOKEN="$TOKEN" \
ASMRONE_LIVE_PROXY=http://127.0.0.1:7890 \
  cargo test -p asmrone-sdk --test live_authenticated -- --test-threads=1
```

- `ASMRONE_LIVE_PROXY` 可选。
- 未设置 `ASMRONE_LIVE_TOKEN` 时每个测试立即返回，CI 保持绿色。
- 测试会创建并在结束时删除临时播放列表；若中途失败可能残留，用 `asmrone playlist list --filter owned` 检查。

### 离线传输回归测试

[tests/download_transfer.rs](crates/asmrone-sdk/tests/download_transfer.rs) 内置一个本地 TCP 假服务器，锁定三项关键行为：

1. 稳态分块传输时长超过单请求 `timeout` 仍完整落盘（防止大文件被总时限截断）。
2. 预置 1000 字节 `.part` 时发送 `Range: bytes=1000-`，服务端 206 只回剩余字节。
3. 服务端忽略 `Range` 返回 200 时，丢弃陈旧前缀重新下载，最终内容一致。

---

## 已知的服务端行为

以下现象**不是**本项目的缺陷，而是 asmr.one 服务端的既定行为，已通过实测确认：

| 现象 | 服务端响应 | 说明 |
|---|---|---|
| 给自己的播放列表点赞 | `400 canNotLikeOwnPlaylist` | 服务端禁止自赞；`unlike` 正常 |
| 提交标签建议（attach tags） | `400 vote.mustBindEmailFirst` | 账号未绑定邮箱前不允许提标签 |
| `recommend similar` 返回空 | `200` 且 `totalCount=0` | 多个作品/关键词均如此，服务端未返回邻近作品 |
| `works --order rating` 返回空 | `200` 且 `totalCount=0` | 服务端不支持该排序取值；`rate-average` 正常 |
| `vas` 详情对伪 UUID 报错 | `400` | 必须使用真实声优 UUID |

---

## 常见问题

**Q：`health` 报连接被重置？**
A：网络无法直连 `api.asmr.one`。换镜像或走代理：

```bash
asmrone --mirror mirror-200 health
asmrone --proxy socks5://127.0.0.1:1080 health
```

**Q：登录后换个镜像还要再登录？**
A：令牌按 `base_url` 分条缓存，各镜像的会话相互独立，属预期行为。guest 账号在新镜像上会自动重新登录，无需手动操作。

**Q：下载到一半中断了怎么办？**
A：直接重跑同一条命令，会自动 `Range` 续传。若想强制重新下载，加 `--overwrite --no-resume`。

**Q：下载很慢？**
A：提高并发：`--concurrency 8`；或换更快的镜像。

**Q：`asmrone work <ID>` 提示 ID 无效？**
A：ID 必须是 DLsite 风格编号（`RJ`/`VJ`/`BJ` + 数字），或包含该编号的 URL/文本。

**Q：`--json` 和 `-v` 一起用，日志会混进 stdout 吗？**
A：日志走 stderr，stdout 只输出数据，可安全用于管道。

**Q：未登录能做什么？**
A：`health`、`works`、`search`、`work`、`tracks`、`download`、`cover`、`tags`、`recommend popular` 均可匿名使用；播放列表、评价、投票、`whoami`、`recommend for-user` 需要登录，但**不需要手动登录**——未提供凭据时会自动使用内置 `guest` 账号。

**Q：guest 账号能做什么、不能做什么？**
A：guest 与普通账号走同一套接口，可创建/管理自己的播放列表、写评价、投票、获取个性化推荐；但受服务端策略限制，不能给自己的播放列表点赞，未绑定邮箱也无法提交标签建议（见[已知的服务端行为](#已知的服务端行为)）。

**Q：自动登录会不会覆盖我自己的账号？**
A：不会。`--token` 和可用缓存令牌优先级更高，`asmrone login` 登录自己的账号后，后续命令会恢复该账号而不是 guest。`asmrone logout` 清除当前账号缓存后，下次运行会回退到 guest。

---

## 许可证

MIT