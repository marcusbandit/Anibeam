# zh-CN translation of en/desktop.ftl. An ID missing here is shown in English.

## Nav

nav-home = 首页
nav-library = 媒体库
nav-airing = 正在播出
nav-feed = 动态
nav-watching = 在看
nav-stats = 统计
nav-metadata = 番剧信息
nav-downloads = 下载
nav-settings = 设置
nav-series = 番剧
nav-player = 播放器
# The control panel of a linked TV (#1977)
nav-cast = 投屏
nav-show = 番剧
nav-recommended = 推荐

## StatusStrip

status-strip-errors = { $count } 个错误

## ScanSummary

scan-summary-nothing = 还没有可显示的内容
scan-summary-found = 找到 { $count } 部番剧，已识别 { $recognised } 部
scan-summary-found-need = 找到 { $count } 部番剧，已识别 { $recognised } 部，{ $need } 部需要匹配
scan-summary-episodes = 磁盘上有 { $count } 集。
scan-summary-episodes-watched = 磁盘上有 { $count } 集，其中 { $watched } 集已在 { $tracker } 上看过。
scan-summary-title = 文件夹已添加
scan-summary-count-found = 找到
scan-summary-count-recognised = 已识别
scan-summary-count-need = 需要匹配
scan-summary-later = 稍后
scan-summary-match = 匹配 { $count } 部
scan-summary-open-library = 打开媒体库

## UpdateNotice

update-notice-check-failed = Anibeam 无法检查更新。请检查网络连接后重试。
update-notice-up-to-date = Anibeam 已是最新版本
update-notice-downloading = 正在下载 Anibeam { $version }
update-notice-ready = Anibeam { $version } 已就绪
update-notice-failed = 更新失败
update-notice-on-aur = Anibeam { $version } 已上架 AUR
update-notice-in-repo = Anibeam { $version } 已上架 { $manager } 软件源
update-notice-out = Anibeam { $version } 已可更新
update-notice-out-titled = Anibeam { $version }“{ $title }”已可更新
update-notice-progress = { $percent }%，{ $got } / { $total } MB
update-notice-from-source = 这份副本由源码构建：请拉取并重新构建
update-notice-no-download = 没有适用于这台电脑的下载
update-notice-retry = 重试
update-notice-update = 更新
update-notice-restart = 重启
update-notice-copied = 已复制
update-notice-copy = 复制
update-notice-release-page = 发布页
update-notice-later = 稍后

## WhatsNew

whats-new-title = 更新内容
whats-new-got-it = 知道了
whats-new-github = 在 GitHub 上查看完整更新日志

## ActivityDrawer

activity-drawer-time-format = HH:mm:ss
activity-drawer-stamp-format = M月d日 HH:mm
activity-drawer-stage-library = 媒体库
activity-drawer-stage-metadata = 元数据
activity-drawer-stage-trackers = 追踪
activity-drawer-stage-franchise = 系列
activity-drawer-stage-playback = 播放
activity-drawer-stage-store = 存储
activity-drawer-stage-system = 系统
activity-drawer-stage-downloads = 下载
activity-drawer-level-info = 信息
activity-drawer-level-warn = 警告
activity-drawer-level-error = 错误
activity-drawer-copied-line = 已复制这一行
activity-drawer-title = 活动
activity-drawer-copied = 已复制
activity-drawer-copy = 复制
activity-drawer-clear-every = 清除所有记录
activity-drawer-copy-tip = 点击复制这一行
activity-drawer-fold = 收起
activity-drawer-empty-technical = 还没有记录。
activity-drawer-empty = 还没有可报告的内容。Anibeam 的活动会显示在这里。
activity-drawer-watched-one = 已看第 { $episode } 集
activity-drawer-watched-run = 已看第 { $first } 至 { $last } 集
activity-drawer-watched-list = 已看第 { $list } 集
activity-drawer-reached = 已看到第{ $episode }集
activity-drawer-moved = 已移到“{ $list }”
activity-drawer-out = 第 { $episode } 集已播出
activity-drawer-yesterday = 昨天
activity-drawer-log = 日志

## ActivityColumn

activity-column-episode-run = 第 { $first } 至 { $last } 集
activity-column-episode-list = 第 { $list } 集
activity-column-downloads = { $count } 个下载
activity-column-batch = 合集下载
activity-column-download = 下载
activity-column-name-batch = 《{ $title }》合集
activity-column-name-episode = 《{ $title }》第 { $number } 集
activity-column-title = 活动
activity-column-down = 下载
activity-column-up = 上传
activity-column-not-connected = { $client } 未连接，所以 Anibeam 无法显示它的下载。
activity-column-connect-again = 重新连接
activity-column-downloading = 正在下载
activity-column-fewer = 收起
activity-column-more = 还有 { $count } 个
activity-column-nothing-downloading = 没有正在下载的内容。
activity-column-finished-today = 今天完成
activity-column-today = 今天
activity-column-today-empty = 搜索、下载和新订阅会实时显示在这里。
activity-column-stopping = 正在停止
activity-column-starting = 正在开始
activity-column-start-tip = 开始下载
activity-column-stop-tip = 停止下载，已下载的数据会保留
activity-column-cancelling = 正在取消
activity-column-cancel-all-tip = 取消这些下载
activity-column-cancel-tip = 取消此下载
activity-column-size-of = { $got } / { $total }
activity-column-time-format = HH:mm
activity-column-left = 剩余 { $time }
activity-column-waiting-peers = 正在等待节点
activity-column-episodes-done = 已完成 { $done } / { $count } 集
activity-column-cube-skipped = 第 { $number } 集：已跳过
activity-column-cube-done = 第 { $number } 集：已完成
activity-column-cube-progress = 第 { $number } 集：{ $percent }%

## Frame

frame-window-title = { $page } - Anibeam
frame-strip-ready = 就绪
frame-strip-progress = { $doing }，{ $done } / { $total }
frame-strip-idle = 没有运行中的任务
frame-strip-time-format = HH:mm
frame-finish-sign-in = 请先完成 { $tracker } 登录
frame-did-not-work = 操作没有成功。
frame-could-not-open = Anibeam 无法打开它。请复制后自行打开。
frame-copy = 复制
frame-copied = 已复制
frame-status-refused = { $tracker } 拒绝了更新
frame-status-refused-why = { $tracker } 拒绝了更新：{ $why }
frame-lists-refused = 无法把 { $count } 部番剧移到 { $tracker }，请查看活动日志
frame-lists-moved = 已把 { $count } 部番剧移到 { $tracker }
frame-notes-refused = { $tracker } 无法保存你的笔记
frame-notes-refused-why = { $tracker } 无法保存你的笔记：{ $why }
frame-notes-saved = 笔记已保存
frame-connected = 已以 { $user } 连接 { $tracker }
frame-sign-in-stopped = { $tracker } 登录在完成前停止了。
frame-toast-hide-details = 隐藏详情
frame-toast-details = 详情
frame-toast-details-tip = 逐字显示出错内容，并可复制
frame-forward = 前进
frame-copy-magnet = 复制磁力链接
frame-copy-link = 复制种子链接
frame-magnet-copied = 已复制磁力链接
frame-link-copied = 已复制链接
frame-open-release-page = 打开资源页面
frame-open-folder = 打开文件夹
frame-copy-path = 复制路径
frame-path-copied = 已复制路径
frame-mark-unwatched = 从这里起标为未看
frame-mark-watched = 标为已看到这里
frame-copy-title = 复制标题
frame-open-on-anilist = 在 AniList 上打开
frame-list-home-online = 在每个已连接的列表上更改
frame-list-home-unmatched = 保存在这台设备上：没有追踪服务收录这部番剧
frame-list-home-not-carried = 保存在这台设备上：你的追踪服务没有收录这部番剧
frame-list-home-offline = 连接 AniList 或 MyAnimeList 之前，保存在这台设备上
frame-moving-to = 正在移到“{ $list }”
frame-moved-to = 已移到“{ $list }”
frame-plan-added = 正在把《{ $title }》加入“想看”列表
frame-plan-listed = 《{ $title }》已在你的列表中
frame-delete-watched = { $kind ->
    [film] 删除已看的剧场版
   *[episode] 删除已看的剧集
    }
frame-delete-all = { $kind ->
    [film] 删除全部 { $count } 部剧场版
   *[episode] 删除全部 { $count } 集
    }
frame-delete-all-unfollow =
    { $count ->
       *[other] 删除并取消追更
    }
frame-series-gone = 该番剧已不存在
frame-delete-none-watched = 磁盘上没有《{ $title }》已看的剧集
frame-delete-none = 磁盘上没有《{ $title }》的内容
frame-delete-files = { $watched ->
    [yes] { $kind ->
        [film] { $count } 部已看的剧场版
       *[episode] 已看的 { $count } 集
    }
   *[no] { $kind ->
        [film] { $count } 部剧场版
       *[episode] { $count } 集
    }
    }
frame-delete-extras = { $count } 个附加内容
frame-delete-and = { $first }和{ $second }
frame-join-comma = { $first }，{ $second }
frame-delete-heading = 删除《{ $title }》的{ $what }？
frame-delete-base = 文件及其字幕会移到回收站，可以从那里找回。它们的种子会从种子客户端移除，之后可以重新下载。
frame-delete-confirm = 移到回收站
frame-delete-unfollow-base =
    { $count ->
       *[other] 订阅“{ $names }”也会一并移除，新剧集将停止下载。
    }
frame-delete-unfollow-confirm = 删除并取消追更
frame-delete-downloading =
    { $kind ->
        [film] 这部剧场版仍在下载中。下载会停止，未完成的文件会被删除。
       *[episode] { $count ->
               *[other] 第 { $episodes } 集仍在下载中。下载会停止，未完成的文件会被删除。
            }
    }
frame-delete-done = 《{ $title }》的{ $what }已移到回收站
frame-delete-watched-done = { $count } 集，{ $size }，已移到回收站
frame-delete-nothing = 没有可删除的内容
frame-fix-not-drafted = 已修正，但无法起草问题报告
frame-fix-agent = 已修正。{ $agent } 正在调查，完成后会打开问题报告
frame-fix-opening = 已修正。正在打开问题报告
frame-fix-not-saved = 无法保存修正：{ $error }
frame-fix-undone = { $count } 个文件已恢复按文件名识别
frame-fix-done = 已修正 { $count } 个文件的识别方式
frame-report-failed = 无法起草问题报告：{ $error }
frame-report-untriaged = 问题报告已在浏览器中打开，未经分诊。{ $error }
frame-report-open = 问题报告已在浏览器中打开，可以直接提交
frame-downloads-not-read = 未读取。

## Main.qml
start-failed-title = 无法打开你的媒体库
start-failed-locked = Anibeam 没有权限写入数据文件夹。请授予权限后再重试。
start-failed-full = 磁盘已满，请腾出一些空间后再重试。
start-failed-unreadable = { -app-name } 无法读取它的媒体库，请重试或反馈下方的内容。
start-failed-retry = 重试
start-failed-quit = 退出
start-failed-copy = 复制

## HomePage

home-title = 首页
home-ago-minutes = { $count } 分钟前
home-ago-hours = { $count } 小时前
home-ago-days = { $count } 天前
home-today = 今天
home-weekday-format = dddd
home-weekday-short-format = ddd
home-date-format = M月d日
home-day-date-format = M月d日 ddd
home-time-format = HH:mm
home-day-time-format = ddd HH:mm
home-no-date-yet = 暂无日期
home-unit-hours = 小时
home-unit-minutes = 分钟
home-tile-season-span = S{ $season } { $span }
home-coming-up-title = 即将播出
home-coming-feed = 动态
home-coming-airing = 正在播出
home-recently-aired = 最近播出
home-recently-aired-when = { $ago }，{ $when }
home-recently-aired-meta = { $episode }，{ $count } 集待看
home-next-up-at = 下一集，{ $time }
home-unit-days-short = 天
home-tile-estimated = 估计
home-tile-not-out = 尚未播出
home-tile-downloading = 下载中
home-out-not-downloaded = 尚未下载
home-continue = 继续观看
home-continue-fact = { $count } 部番剧正在观看
home-on-hold = 搁置
home-on-hold-fact = { $count } 部番剧等你回来
home-hero-open = 打开《{ $title }》
home-hero-min-left = 剩余 { $count } 分钟
home-hero-previous = 上一部作品
home-hero-next = 下一部作品
home-card-episode = 第{ $number }集
home-card-episode-season = 第{ $season }季 第{ $number }集
home-card-episode-titled = { $episode }，{ $title }
home-added = 最近添加
home-added-fact = 最近两周添加了 { $count } 部番剧
home-recommended = 为你推荐
home-recommended-scope = 推荐范围
home-recommended-all = 全部
home-recommended-in-library = 媒体库内
home-recommended-on-list = 列表内
home-fresh = 开新番
home-fresh-fact = { $count } 部番剧还没开始看
home-failed-title = 首页没有加载

## Onboarding

onboarding-language = 语言
onboarding-step-welcome = 欢迎
onboarding-step-library = 媒体库
onboarding-step-lists = 你的列表
onboarding-step-downloads = 下载
onboarding-step-ready = 就绪
onboarding-group-setup = 设置向导
onboarding-scan-reading = 正在读取文件夹
onboarding-scan-found = 找到 { $count } 部番剧
onboarding-scan-starter-empty = 新文件夹目前是空的
onboarding-scan-no-video = 没有找到视频文件。请确认你选择的文件夹是否正确。
onboarding-scan-your-shows = 你的番剧
onboarding-scan-looking-up = 正在查找{ $what }
onboarding-scan-looking-up-tally = 正在后台查找{ $what }，已找到 { $posters } / { $count }
onboarding-scan-posters = 正在获取海报
onboarding-scan-posters-tally = 正在后台获取海报，已找到 { $posters } / { $count }
onboarding-scan-seasons = 正在查找相关季度
onboarding-scan-seasons-tally = 正在后台查找相关季度，已找到 { $posters } / { $count }
onboarding-choose-folder = 选择你的动漫文件夹
onboarding-step-later = 稍后
onboarding-skip-setup = 跳过设置
onboarding-title-welcome = 欢迎使用 Anibeam
onboarding-title-library = 你的动漫在哪里？
onboarding-title-lists = 连接你的动漫列表
onboarding-title-downloads = 下载如何运作
onboarding-title-ready = 一切就绪
onboarding-title-later = { $count ->
    [1] 已就绪，还有一项稍后处理
    [2] 已就绪，还有两项稍后处理
    [3] 已就绪，还有三项稍后处理
   *[other] 已就绪，还有 { $count } 项稍后处理
    }
onboarding-body-welcome = Anibeam 把你的动漫集中在一处。它会找到磁盘上的番剧，直接在这里播放，并在你观看时同步更新 AniList 或 MyAnimeList。
onboarding-body-library = 选择存放番剧的文件夹。每个子文件夹都会成为一部番剧，带有海报、剧集和观看进度。Anibeam 只读取你的文件夹，从不移动或重命名文件。
onboarding-body-lists = 登录一次，你看完的每一集都会自动标记到列表上。登录在浏览器中进行，Anibeam 永远看不到你的密码。
onboarding-body-downloads = 在“下载”页面追更一部番剧，新剧集播出后就会下载到你的媒体库。这需要两样东西：用来搜索的来源，以及负责下载的种子客户端。
onboarding-skip-step = 暂时跳过
onboarding-get-started = 开始使用
onboarding-open-app = 打开 Anibeam
onboarding-continue = 继续
onboarding-payoff-library = 你的媒体库
onboarding-payoff-plays = 内置播放器
onboarding-payoff-list = 列表自动同步
onboarding-payoff-episodes = 自动下载
onboarding-films-too = 存放电影的文件夹也行：把它命名为 Movies。
onboarding-choose-folder-button = 选择文件夹
onboarding-no-folder = 我还没有文件夹
onboarding-starter-where = 在 { $dir } 中创建一个 Anime 文件夹并添加它。
onboarding-add-another = 再添加一个文件夹
onboarding-shelf-more = 更多
onboarding-preview-show = 你的番剧
onboarding-preview-finished = 在这里看完第 3 集
onboarding-preview-on-list = 你的列表：已看 3 集
onboarding-search-title = 下载来源
onboarding-search-tab-rss = RSS 搜索源
onboarding-search-tab-list = 来源列表
onboarding-search-rss-added = 已将 { $name } 添加为搜索源。
onboarding-search-terms-note = 条款：Anibeam 不包含任何来源
onboarding-search-ready = 有 { $count } 个来源可供搜索。
onboarding-pipe-source = 来源订阅源
onboarding-pipe-client-auto = 内置客户端
onboarding-pipe-client-existing = 你的 qBittorrent
onboarding-pipe-client-none = 仅本地媒体库
onboarding-pipe-library = 你的媒体库
onboarding-fetch-title = 种子客户端
onboarding-fetch-auto = 交给 Anibeam
onboarding-fetch-recommended = 推荐
onboarding-fetch-existing = 我已经在用 qBittorrent
onboarding-fetch-none = 我有自己的文件
onboarding-ready-library = 媒体库
onboarding-ready-library-series = { $count } 个文件夹，目前有 { $series } 部番剧
onboarding-ready-library-empty = { $count } 个文件夹，目前为空
onboarding-ready-library-scanning = { $count } 个文件夹，正在扫描
onboarding-ready-lists = 你的列表
onboarding-ready-lists-as = { $tracker }，账号 { $user }
onboarding-ready-downloads = 下载
onboarding-ready-downloads-sources = { $sources ->
    [0] 还没有来源
   *[other] { $sources } 个来源
}
onboarding-ready-downloads-opens = 接下来将打开下载设置
onboarding-ready-set-up = 立即设置

## Rail.qml

rail-home = 首页
rail-library = 媒体库
rail-airing = 播出
rail-downloads = 下载
rail-settings = 设置
rail-downloads-complete = 下载：{ $count } 个订阅已完成
rail-settings-note = 设置：{ $note }

## FixSheet.qml

fix-kind-episode = 正片
fix-kind-opening = 片头曲
fix-kind-ending = 片尾曲
fix-kind-preview = 预告
fix-kind-special = 特别篇
fix-kind-other = 其他
fix-reads-season-episode = 第 { $season } 季第 { $number } 集
fix-reads-extra = { $kind } { $index }
fix-apply-not-started = { -app-name }无法开始修正。按“应用”重试。
fix-title = 修正文件识别
fix-rescan = 重新扫描文件夹
fix-rescan-started = 正在重新读取文件夹
fix-filled-in = 已填写
fix-fill-in = 填写
fix-column-file = 文件
fix-column-reads-as = 识别为
fix-column-should-be = 应为
fix-fixed = 已修正
fix-number-placeholder = 编号
fix-index-placeholder = 无
fix-keep = 保留修正
fix-leave-as-read = 保持当前识别
fix-read-by-name = 重新按文件名识别
fix-report = 在 GitHub 上提交公开问题
fix-close-unapplied = 关闭而不应用 { $count } 项修正？
fix-number-invalid = 请先修正标红的数字
fix-close-anyway = 仍然关闭
fix-keep-editing = 继续编辑
fix-apply-count = 应用 { $count } 项修正

## MatchPanel.qml

match-matched-to = 已匹配为《{ $title }》
match-applied = 已应用匹配
match-found-tvmaze = 已在 TVmaze 上找到
match-found-tmdb = 已在 TMDB 上找到
match-found-anilist = 已在 AniList 上找到
match-found-anilist-season = 已在 AniList 上找到，第 { $season } 季
match-found-mal = 已在 MyAnimeList 上找到
match-sites-and = { $first } 和 { $next }
match-matched-on = 已在 { $sites } 上匹配
match-provider-silent = { $provider } 没有响应
match-title-walk = 匹配，{ $walk }
match-title = 匹配
match-skip = 跳过
match-refresh-info = 刷新信息
match-refreshing = 正在刷新《{ $title }》
match-clear-confirm = 确认清除：会移除关联和设置的集数
match-clear = 清除匹配
match-cleared = 已清除匹配
match-search-placeholder = 搜索 { $provider }
match-link-tvmaze = 粘贴 TVmaze 或 IMDb 链接
match-link-tmdb = 粘贴 TMDB 或 IMDb 链接
match-link-anilist = 粘贴 AniList 或 MyAnimeList 链接
match-look-up = 查找
match-searching = 正在搜索 { $provider }
match-type-more = 至少输入两个字才能搜索 { $provider }。
match-no-results = 在 { $provider } 上没有找到标题。
watching-on-disk = 磁盘上
watching-on-anilist = AniList 上
watching-not-in-library = 不在媒体库中
watching-anilist-updated = AniList 更新于{ $when }
watching-airing = 播出中
watching-next-in = 下一集：《{ $title }》，{ $wait }后
watching-episodes-waiting = 有剧集待看
watching-up-to-date = 已追上
watching-anilist-only = 仅在 AniList 上
watching-summary-waiting = { $count } 部番剧有剧集待看。
watching-caught-up = 全部追上了。
watching-start-watching = 开始观看
watching-play-next = 播放下一集
watching-open-on-anilist = 在 AniList 上打开
watching-refreshing = 正在刷新
watching-connect-title = 未连接 AniList
watching-connect-waiting = 正在等待浏览器
watching-connect-anilist = 连接 AniList
watching-load-failed-title = “在看”列表没有加载
watching-planning-failed-title = “想看”列表没有加载
watching-empty-title = “在看”列表是空的
watching-open-anilist = 打开 AniList
watching-planning-on-disk = 磁盘上有 { $count } 部

## LibraryPage.qml

library-hidden = 已隐藏 { $count } 部番剧
library-hidden-sync-stops = 已隐藏 { $count } 部番剧，它们的追踪同步已暂停
library-unhidden = { $count } 部番剧已恢复显示，并重新同步
library-undo = 撤销
library-clearing-score = 正在清除 { $count } 部番剧的评分
library-rating = 正在给 { $count } 部番剧评 { $score } 分
library-moving = 正在把 { $count } 部番剧移到“{ $list }”
library-rescanning = 正在重新扫描 { $count } 部番剧
library-finding-matches = 正在为 { $count } 部番剧查找匹配
library-sort-last-viewed = 最近观看
library-sort-downloaded = 最近下载
library-sort-title = 标题
library-sort-progress = 进度
library-sort-average-score = 平均分
library-sort-my-score = 我的评分
library-dir-a-to-z = A 到 Z
library-dir-z-to-a = Z 到 A
library-dir-oldest = 最早优先
library-dir-newest = 最新优先
library-dir-least-watched = 看得最少优先
library-dir-most-watched = 看得最多优先
library-dir-lowest = 最低优先
library-dir-highest = 最高优先
library-group-none = 不分组
library-group-season = 季度
library-group-type = 类型
library-group-genre = 题材
library-group-watch-state = 观看状态
library-empty-none = 媒体库是空的
library-empty-scanning = { $count ->
   *[other] 正在文件夹中查找视频
}
library-empty-nothing = { $count ->
   *[other] 文件夹里还没有视频
}
library-empty-missing = { $count ->
   *[other] 找不到文件夹
}
library-empty-guide = 入门指南
library-empty-add-folder = 添加文件夹
library-empty-get = 找点东西看
library-empty-airing = 浏览正在播出
library-empty-scan-again = 重新扫描
library-empty-settings = 媒体库设置
library-empty-pick-folder = 为媒体库选择文件夹
library-tab-all = 全部
library-tab-series = 番剧
library-tab-movies = 剧场版
library-tab-watched = 已看
library-tab-hidden = 已隐藏
library-tab-on-my-list = 我的列表
library-tab-health = 媒体库状态
library-tab-stats = 统计
library-tab-fix-matches = 修正匹配
library-count-movies = { $count } 部剧场版
library-count-watched = 已看 { $count }
library-count-hidden = 已隐藏 { $count }
library-count-series = { $count } 部番剧
library-title = 媒体库
library-all-genres = 所有题材
library-all-library = 全部媒体库
library-search-placeholder = 搜索标题或文件夹
library-sort = 排序
library-group = 分组
library-display = 显示
library-grid-style = 网格样式
library-grid-compact = 紧凑
library-grid-comfortable = 宽松
library-franchises-together = 同系列放一起
library-watched-shows = 已看的番剧
library-franchise-releases =
    { $count ->
       *[other] { $count } 部作品
    }
library-franchise-meta = 系列
library-load-failed-title = 媒体库没有加载
library-no-matches = 没有与“{ $query }”匹配的内容
library-none-in-genre =
    { $what ->
        [series] 这里没有{ $genre }番剧
        [films] 这里没有{ $genre }剧场版
        [watched] 这里没有已看的{ $genre }番剧
        [hidden] 这里没有已隐藏的{ $genre }番剧
       *[shows] 这里没有{ $genre }番剧
    }
library-none-here =
    { $what ->
        [series] 这里没有番剧
        [films] 这里没有剧场版
        [watched] 这里没有已看的番剧
        [hidden] 这里没有已隐藏的番剧
       *[shows] 这里没有番剧
    }
library-clear-search = 清除搜索
library-show-all = 显示全部
library-picked = 已选 { $count } 项
library-pick-all = 全选
library-pick-all-tip = 选择所有显示的卡片（Ctrl+A）
library-unhide = 取消隐藏
library-hide = 隐藏
library-rate = 评分
library-rate-tip = 在所有已连接的追踪服务上为每部选中的番剧打同一个分
library-needs-tracker = 需要已连接的追踪服务和已匹配的番剧
library-move-to-list = 移到列表
library-rescan = 重新扫描
library-find-match = 查找匹配
library-find-match-tip = 为每个未匹配的选中项搜索匹配
library-all-matched = 所有选中的番剧都已匹配

## MetadataPage.qml

metadata-title = 番剧信息
metadata-filter-all = 全部 { $count }
metadata-filter-series = 番剧 { $count }
metadata-filter-films = 剧场版 { $count }
metadata-filter-missing = 曾经追踪 { $count }
metadata-scan-started = 已开始扫描
metadata-sort-added = 添加时间
metadata-sort-season = 季度
metadata-sort-a-to-z = A 到 Z
metadata-section-unmatched = 未识别
metadata-section-missing = 曾经追踪
metadata-section-incomplete = 缺少剧集
metadata-section-empty = 未下载
metadata-section-airing = 播出中
metadata-section-complete = 完整
metadata-no-info = 还没有番剧信息
metadata-state-aired = { $have } / { $aired } 已播
metadata-state-of = { $have } / { $expected }
metadata-state-of-extra = { $have } / { $expected } +{ $extra }
metadata-detail-none-aired = 已播出的 { $aired } 集都不在磁盘上
metadata-detail-aired = 已播出 { $aired } 集，磁盘上有 { $have } 集
metadata-detail-aired-missing = 已播出 { $aired } 集，磁盘上有 { $have } 集，缺少 { $missing } 集
metadata-detail-none = { $expected } 集都不在磁盘上
metadata-detail-missing = 共 { $expected } 集，磁盘上有 { $have } 集，缺少 { $missing } 集
metadata-walk-position = { $at } / { $total }
metadata-walk-done = 这是最后一个
metadata-walk-left = “未识别”下还剩 { $count } 个
metadata-next-in = { $wait }后更新下一集
metadata-files-of = { $have } / { $expected }
metadata-files-on-disk = 磁盘上的文件
metadata-forgot = 已移除《{ $title }》
metadata-refreshed-failed = 已刷新 { $refreshed } 部，{ $failed } 部无法刷新
metadata-refreshed = 已刷新 { $count } 部番剧
metadata-found = 找到 { $count } 部番剧
metadata-found-some-left = 找到 { $count } 部番剧，还有 { $unmatched } 部未识别
metadata-found-nothing = 没有找到新内容，还有 { $unmatched } 部未识别
metadata-all-recognised = 所有番剧都已识别
metadata-count = { $count } 部番剧
metadata-search-placeholder = 筛选标题
metadata-find-rest = 查找其余
metadata-find-rest-started = 正在查找 Anibeam 尚未识别的文件夹
metadata-find-rest-tip = 按设置中的顺序，用番剧信息网站查找每个未匹配的文件夹
metadata-refresh-all = 全部刷新
metadata-refresh-all-started = 正在更新所有番剧的信息
metadata-refresh-all-tip = 重新获取每部已识别番剧的信息
metadata-crawling = 正在查找系列关联
metadata-crawl-progress = { $done } / { $total }
metadata-load-failed-title = 番剧信息没有加载
metadata-empty-scanned-title = 文件夹里还没找到内容
metadata-no-matches = 没有与“{ $query }”匹配的内容
metadata-nothing-under =
    { $filter ->
        [Series] “番剧”下没有内容
        [Movies] “剧场版”下没有内容
        [MissingFiles] “缺失”下没有内容
       *[other] “{ $filter }”下没有内容
    }
metadata-scan-all = 全部扫描
metadata-add-folder = 添加文件夹
metadata-clear-search = 清除搜索
metadata-show-all = 显示全部
metadata-refreshing = 正在刷新《{ $title }》
metadata-refresh-tip = 重新获取这部番剧的信息
metadata-forget-armed = 确认移除
metadata-forget-confirm-tip = 再点一次，从 Anibeam 移除这部番剧及其观看记录
metadata-forget-tip = 磁盘上已没有这个文件夹：从 Anibeam 移除这部番剧及其记录

## AiringPage.qml

airing-title = 正在播出
airing-sort-popular = 人气
airing-sort-score = 评分
airing-sort-trending = 热度
airing-sort-favourites = 收藏数
airing-sort-soonest = 下一集
airing-sort-aired = 已播集数
airing-sort-episodes = 总集数
airing-sort-start = 开播日期
airing-sort-duration = 单集时长
airing-sort-title = 标题
airing-dir-most-popular = 最热门优先
airing-dir-least-popular = 最冷门优先
airing-dir-lowest = 最低优先
airing-dir-highest = 最高优先
airing-dir-least-trending = 热度最低优先
airing-dir-most-trending = 热度最高优先
airing-dir-fewest = 最少优先
airing-dir-most = 最多优先
airing-dir-soonest = 最近优先
airing-dir-latest = 最晚优先
airing-dir-oldest = 最早优先
airing-dir-newest = 最新优先
airing-dir-shortest = 最短优先
airing-dir-longest = 最长优先
airing-dir-a-to-z = A 到 Z
airing-dir-z-to-a = Z 到 A
airing-season =
    { $season ->
        [Winter] { $year } 年冬季
        [Spring] { $year } 年春季
        [Summer] { $year } 年夏季
        [Fall] { $year } 年秋季
       *[other] { $year } 年{ $season }
    }
airing-ago-minutes = { $minutes } 分钟前
airing-ago-hours = { $hours } 小时前
airing-ago-days = { $days } 天前
airing-episode-out = { $episode }，{ $ago }播出
airing-no-date = 暂无日期
airing-in-library = 已在库中
airing-out-today = 今天播出 { $count } 集
airing-dismissed-one = 《{ $title }》不会再出现在这里
airing-dismissed = { $count } 部番剧不会再出现在这里
airing-planned-already-one = 《{ $title }》已在你的列表中
airing-planned-already-all = 它们都已在你的列表中
airing-planned = 正在把 { $count } 部番剧加入“想看”列表
airing-planned-some-already = 正在把 { $count } 部番剧加入“想看”列表（{ $already } 部已在列表中）
airing-play-next = 播放下一集
airing-plan-to-watch = 想看
airing-get-more-episodes = 获取更多剧集
airing-get-episodes = 获取剧集
airing-open-on-anilist = 在 AniList 上打开
airing-not-interested = 不感兴趣
airing-not-interested-count = { $count } 部不感兴趣
airing-not-interested-tip = 你标记为不感兴趣的番剧，在设置中
airing-refreshing = 正在刷新
airing-pick-season = 选择其他季度
airing-filter-all = 全部
airing-filter-lists = 我的列表
airing-filter-library = 我的媒体库
airing-hide-lists = 隐藏我的列表
airing-hide-lists-tip = 排除你 AniList 或 MAL 列表中的番剧
airing-hide-library = 隐藏我的媒体库
airing-hide-library-tip = 排除你已有剧集的番剧
airing-out-now = 已播出
airing-out-last-day = 过去 24 小时播出 { $count } 集
airing-out-fewer = 收起
airing-out-all = 全部 { $count }
airing-sort = 排序
airing-load-failed-title = 无法连接 AniList
airing-reading-title = 正在加载播出中的番剧
airing-nothing-now = 目前没有播出中的番剧
airing-nothing-for = { $season }没有播出中的番剧
airing-nothing-read = 还没有加载
airing-hides-empty-title = 这里的内容都被筛选隐藏了
airing-lists-empty-title = 这里没有你列表中的番剧
airing-library-empty-title = 这里没有你媒体库中的番剧
airing-show-everything = 显示全部
airing-picked = 已选 { $count } 项
airing-undo = 撤销
airing-season-name =
    { $season ->
        [Winter] 冬季
        [Spring] 春季
        [Summer] 夏季
        [Fall] 秋季
       *[other] { $season }
    }

## EpisodeRow.qml

episode-row-date-time-format = M月d日 ddd HH:mm
episode-row-date-upcoming-format = M月d日 ddd
episode-row-date-format = yyyy年M月d日
episode-row-mark-unwatched-tip = { $state }。点击从这里起标为未看
episode-row-mark-watched-tip = { $state }。点击标为已看到这里
episode-row-next-up = 下一集
episode-row-versions = { $count } 个版本
episode-row-versions-tip = 同一集有 { $count } 个资源。点击选择播放哪个
episode-row-downloading = 下载中 { $percent }%
episode-row-get = 获取这一集
episode-row-predicted = 预计
episode-row-extra = 附加内容
episode-row-resume = 从 { $time } 继续

## EpisodeCubes.qml

episode-cubes-one = 一集
episode-cubes-range = { $count } 集，第 { $first } 至 { $last } 集
episode-cubes-tip = 第 { $number } 集：{ $state }

## EpisodesPane.qml

episodes-pane-extras = { $count } 个附加内容
episodes-pane-unmatched = { $count } 个未匹配文件
episodes-pane-on-disk = 磁盘上
episodes-pane-not-on-disk = 不在磁盘上
episodes-pane-season = S{ $season }
episodes-pane-get-tip = 获取第 { $number } 集
episodes-pane-none-on-disk = 磁盘上没有剧集
episodes-pane-get-episodes = 获取剧集
episodes-pane-change-match = 更改匹配
episodes-pane-refreshing = 正在刷新《{ $title }》

## ShowDetail.qml

show-detail-not-in-library = 这个文件夹还不在媒体库中。扫描找到它后，它的海报和剧集会显示在这里。
show-detail-film-on-disk = 剧场版已在磁盘上。
show-detail-film-not-on-disk = 剧场版还不在磁盘上。
show-detail-complete-line = 已完结，全部 { $total } 集都在这里。不会再有新剧集，订阅已无事可做。
show-detail-finished = 已完结。
show-detail-airing = 播出中。
show-detail-have-of-total = 这里有 { $have } / { $total } 集。
show-detail-have = 这里有 { $count } 集。
show-detail-next-predicted = { $span }预计在 { $wait }后播出。
show-detail-next-airs = { $span }将在 { $wait }后播出。
show-detail-missing = 第 { $list } 集不在这里。
show-detail-missing-more = 第 { $list } 集及另外 { $more } 集不在这里。
show-detail-downloaded = 已下载
show-detail-downloading = 下载中 { $percent }%
show-detail-taken-adding = 规则已选中，正在添加
show-detail-taken = 规则已选中
show-detail-left-out = 规则已排除
show-detail-subscribed-reading = 已订阅。qBittorrent 正在读取订阅源。
show-detail-taken-moving = 规则从订阅源的 { $releases } 个资源中选中了 { $taken } 个；{ $moving } 个正在下方下载。
show-detail-taken-held = 规则从订阅源的 { $releases } 个资源中选中了 { $taken } 个；客户端中有 { $torrents } 个种子。
show-detail-taken-adding-line = 规则从订阅源的 { $releases } 个资源中选中了 { $taken } 个；qBittorrent 正在添加。
show-detail-feed-holds-nothing = 订阅源中还没有发布。符合条件的发布一出现就会自动下载。
show-detail-nothing-fits = 订阅源中还没有符合规则的内容。符合条件的发布一出现就会自动下载。
show-detail-complete = 已完成
show-detail-open-in-library = 在媒体库中打开
show-detail-feed-finds-nothing = 此订阅源找不到任何内容
show-detail-feed-empty-query = 它在 { $source } 搜索“{ $query }”，没有结果，所以规则匹配不到新内容。更短的搜索通常会有结果；去掉的词可以改放在规则里。
show-detail-feed-empty = 它在 { $source } 搜索，没有结果，所以规则匹配不到新内容。更短的搜索通常会有结果；去掉的词可以改放在规则里。
show-detail-feed-empty-earlier = qBittorrent 仍显示此订阅源早先版本找到的内容。
show-detail-repairing = 正在修复
show-detail-repair = 修复
show-detail-unsubscribe = 取消订阅
show-detail-remove-torrents = 移除 { $count } 个种子
show-detail-searches = 搜索
show-detail-quoted = “{ $words }”
show-detail-whole-feed = 整个订阅源
show-detail-from = 来源
show-detail-rule = 规则
show-detail-rule-unfollowable = 无法获取新剧集：它的来源能响应搜索，但没有订阅源
show-detail-rule-active = 生效中
show-detail-keeps = 保留
show-detail-keeps-value = 含“{ $words }”的资源
show-detail-drops = 排除
show-detail-drops-value = 含 { $words } 的资源
show-detail-or = { $first }或{ $second }
show-detail-last-took = 上次选中
show-detail-saves-to = 保存到
show-detail-folder = 文件夹
show-detail-in-the-feed = 订阅源内容
show-detail-feed-reading = 正在读取订阅源。
show-detail-feed-is-empty = 订阅源是空的。
show-detail-read-again = 重新读取
show-detail-seeders = { $count } 个做种
show-detail-download = 下载
show-detail-torrents = 种子
show-detail-torrents-waiting = 正在等待 qBittorrent 添加规则选中的内容。
show-detail-torrents-none = 客户端中没有属于这个文件夹的种子。
show-detail-episode-code = S{ $season }E{ $number }
show-detail-source-host = { $source }（{ $host }）

## SeriesPage.qml

series-trackers-both = { $first } 和 { $second }
series-count-cleared = 已清除集数
series-count-set = 已设为 { $count } 集
series-held-one-undated = 第 { $first } 集尚无日期
series-held-range-undated = 第 { $first } 至 { $last } 集尚无日期
series-held-one-due = 第 { $first } 集预计于 { $when } 播出
series-held-range-due = 第 { $first } 至 { $last } 集预计于 { $when } 播出
series-held-month-format = yyyy年M月
series-fix-schedule = 剧集和日期
series-fix-files = 文件
series-fix-rescan-folder = 重新扫描文件夹
series-fix-match = 匹配
series-find-match = 查找匹配
series-rescan-show = 重新扫描番剧
series-open-in-show-info = 在“番剧信息”中打开
series-delete-done =
    { $kind ->
        [film] { $count } 部剧场版已移到回收站
        [episode] { $count } 集已移到回收站
       *[file] { $count } 个文件已移到回收站
    }
# $device is the other computer's name
series-delete-done-on =
    { $kind ->
        [film] 已将 { $device } 上的 { $count } 部剧场版移到回收站
        [episode] 已将 { $device } 上的 { $count } 集移到回收站
       *[file] 已将 { $device } 上的 { $count } 个文件移到回收站
    }
series-delete-picked =
    { $kind ->
        [film] 已选 { $count } 部剧场版。
        [episode] 已选 { $count } 集。
       *[file] 已选 { $count } 个文件。
    }
series-delete-move-picked =
    { $kind ->
        [film] 把 { $count } 部剧场版移到回收站
        [episode] 把 { $count } 集移到回收站
       *[file] 把 { $count } 个文件移到回收站
    }
series-delete-move-picked-on =
    { $kind ->
        [film] 把 { $device } 上的 { $count } 部剧场版移到回收站
        [episode] 把 { $device } 上的 { $count } 集移到回收站
       *[file] 把 { $device } 上的 { $count } 个文件移到回收站
    }
series-delete-click = 点击要删除的文件。
series-delete-move = 移到回收站
series-delete-move-on = 移到 { $device } 的回收站
series-pick-none = 全不选
series-pick-all = 全选
series-rescan-started = 已开始重新扫描
series-rated = 已评 { $score } 分
series-rated-cleared = 已清除评分
series-score-not-saved = 无法保存评分。
series-still-downloading-plays = { $episode }仍在下载。下载完成后即可播放。
series-open-downloads = 打开下载
series-format-series = 番剧
series-tracker-refused = { $tracker } 拒绝了更新
series-tracker-refused-why = { $tracker } 拒绝了更新：{ $why }
series-tracker-check-accounts = { $list }。请在设置的“账号”中检查连接。
series-watched-up-to = 已看到{ $episode }
series-unwatched-from = 从{ $episode }起标为未看
series-undo = 撤销
series-play-downloading = 正在下载第 { $number } 集
series-play-downloading-unnumbered = 正在下载
series-play-continue = 继续
series-play-again = 重新观看
series-play-continue-episode = 继续第 { $number } 集
series-play-next-season = 继续观看下一季
series-play-again-from = 从第 { $number } 集重新观看
series-play-episode = 播放第 { $number } 集
series-stop-rewatching = 停止重看
series-page-not-tracked = 未追踪
series-not-tracked-on-disk = 未追踪，磁盘上有 { $count } 集
series-watched = 已看 { $count } 集
series-watched-of = 已看 { $watched } / { $total }
series-watched-of-estimate = 已看 { $watched } / { $total }+
series-facts-episodes-estimate = { $count }+ 集
series-facts-each = 每集 { $runtime }
series-facts-on-disk = 磁盘上 { $count } 集
series-facts-details = 详情
series-facts-hide-details = 隐藏详情
series-next = 下一集：{ $episode }
series-episodes-downloading = { $count } 集正在下载
series-all-watched = 全部已看
series-no-poster = 无海报
series-next-season-span = S{ $season } { $span }
series-next-predicted = { $span }预计于 { $date } 播出，{ $wait }后
series-next-date-format = M月d日 ddd
series-next-airs = { $span }将在 { $wait }后播出
series-downloading-episodes = 正在下载 { $count } 集
series-downloading-film = 下载中
series-count-season-ends = 第 { $season } 季到第 { $number } 集结束
series-count-ends = 到第 { $number } 集结束
series-count-gave-way = 你设置的 { $count } 集已不再适用
series-count-set-by-you = { $line }，由你设置
series-change = 更改
series-get-episodes = 获取剧集
series-your-score = 我的评分 { $score }
series-rate = 评分
series-page-average-score = 平均分 { $score }
series-page-imdb = IMDb { $score }
series-page-imdb-votes = { $votes } 票
series-page-mal = MyAnimeList { $score }
series-add-to-list = 加入列表
series-page-rewatched = 重看过 { $count } 次
series-your-notes = 你的笔记
series-studio = 制作公司
series-open-anilist = 在 AniList 上打开
series-open-mal = 在 MyAnimeList 上打开
series-add-notes = 添加笔记
series-unhide = 取消隐藏
series-show-title-text = 以文本显示标题
series-show-logo = 显示 Logo
series-hide = 隐藏
series-hidden-toast = 《{ $title }》已在这里隐藏，Anibeam 不再把它同步到 AniList 和 MyAnimeList
series-unhidden-toast = 《{ $title }》已恢复显示，并重新同步
series-quick-fix = 快速修正
series-film = 剧场版
series-film-watched = 已看
series-film-not-started = 尚未观看
series-film-mark-watched = 标为已看
series-film-mark-unwatched = 标为未看
series-episodes = 剧集
series-extras = 片头曲、片尾曲及其他
series-extras-openings = 片头曲
series-extras-endings = 片尾曲
series-extras-previews = 预告和宣传片
series-extras-specials = 特别篇
series-extras-other = 其他
series-extras-group = { $kind }，{ $count }
series-extra-files = 多余文件
series-synopsis = 简介
series-other-titles = 其他标题
series-less = 收起
series-more = 更多
series-match = 匹配
series-naming-title = 能匹配的命名
series-fix-how-files-read = 修正文件识别
series-characters = 角色
series-related-filling = 仍在从 AniList 补全。
series-stills-hide = 隐藏缩略图
series-stills-show = 显示缩略图
series-tab-seasons = 分季与关联作品
series-seasons = 分季
series-relations = 关联作品
series-seasons-here = 当前所在
series-relations-joins = 关联至 { $title }
series-seasons-none = AniList 上没有分季或关联作品
series-tags = 标签
series-hide-spoilers = 隐藏剧透
series-spoilers = 剧透
series-all-tags = 所有标签
series-tag = { $name }，{ $rank }%
series-recommendations = 推荐
series-relation-owned = 已在库中
series-relation-unreleased = 尚未发布
series-relation-on-anilist = AniList 上有
series-score-saved = 评分已保存
series-score-cleared = 评分已清除

## GetShow.qml

get-show-the-client = 种子客户端
get-show-group-batch = { $group } 的合集
get-show-run = { $first } 至 { $last }
get-show-episodes = 第 { $list } 集
get-show-episodes-inline = 第 { $list } 集
get-show-sending-to = 正在发送到 { $client }
get-show-go = 获取 { $count } 集
get-show-go-replace = 获取 { $count } 集并替换
get-show-go-subscribe = 获取 { $count } 集并订阅
get-show-go-replace-subscribe = 获取 { $count } 集，替换并订阅
get-show-subscribe = 订阅新剧集
get-show-nothing-new = 没有新内容可获取
get-show-pick-episode = 选择一集
get-show-replace-off = 已关闭。{ $episodes }的选中文件会被跳过，因为媒体库中已有。开启后可以替换。
get-show-replace-on = 新文件下载完成后，{ $episodes }的现有文件会移到回收站。
get-show-replace-on-the-way = { $episodes }正在下载：该下载会被取消，未完成的文件会移到回收站。
get-show-kind-on-demand = 搜索需要时启动
get-show-kind-rss-search = RSS 搜索
get-show-kind-rss-feed = RSS 订阅源
get-show-kind-json-search = JSON 搜索
get-show-kind-indexer-search = 索引器搜索
get-show-ready = 就绪
get-show-running = 运行中
get-show-not-running = 未运行
get-show-switched-off = 已关闭
get-show-show-releases = 查看资源
get-show-show-releases-on = 查看 { $name } 上的资源
get-show-try-again = 重试
get-show-searching = 搜索中
get-show-searching-source = 正在搜索 { $name }
get-show-searching-elapsed = { $label }，{ $seconds } 秒
get-show-releases = { $count } 个资源
get-show-releases-covered = { $count } 个资源，覆盖 { $cover } / { $total } 集
get-show-on-your-list = 已在列表中
get-show-plan-to-watch = 想看
get-show-on-your-list-tip = 它已在你的列表中
get-show-plan-to-watch-tip = 加入“想看”列表
get-show-open-series-tip = 番剧页面：详情、剧集和播放
get-show-about = 关于番剧
get-show-about-tip = 番剧页面：剧情、相关作品和预告片
get-show-next-in = 第 { $number } 集，{ $wait }后
get-show-airing = 播出中
get-show-finished = 已完结
get-show-total-episodes = 共 { $count } 集
get-show-downloading-episodes = 正在下载 { $count } 集
get-show-downloading-torrents = 正在下载 { $count } 个种子
get-show-in-library = 已在媒体库中
get-show-not-in-library = 不在媒体库中
get-show-downloading = 下载中
get-show-stop-all = 全部停止
get-show-start-all = 全部开始
get-show-stop-all-tip = 停止这部番剧的所有下载，已下载的部分会保留
get-show-start-all-tip = 重新开始这部番剧的所有下载
get-show-cancel-all = 全部取消
get-show-cancel-all-tip = 取消这部番剧的所有下载，并把已写入的内容移到回收站
get-show-sources = 可用来源
get-show-check-again = 重新检查
get-show-check-again-tip = 询问每个按需启动的来源是否在运行，不会启动任何服务。
get-show-search-source = 搜索 { $name }
get-show-release-list = 以列表显示所有资源
get-show-your-library = 你的媒体库
get-show-library-on-disk = 磁盘上 { $have } / { $total }
get-show-library-downloading = { $count } 集下载中
get-show-library-nothing = 还没有
get-show-row-batch = { $group }，合集
get-show-batch-unlisted = 未列出剧集，按标题获取整部番剧，一个种子
get-show-nothing-new-picked = 没有选择新内容
get-show-nothing-picked = 未选择任何内容
get-show-pick-provider = 选择来源
get-show-plan-line = 从 { $source } 获取 { $groups } 的{ $episodes }。
get-show-and = { $first } 和 { $second }
get-show-not-on-host = 不在 { $device } 上
get-show-host-has = { $device } 上已有{ $episodes }。
get-show-library-has = 媒体库中已有{ $episodes }。
get-show-together = 合计
get-show-torrents-unit = 个种子
get-show-replace = 替换你已有的剧集
get-show-sequential = 按顺序下载
get-show-sequential-on = 开启：每个新种子从头开始下载分块，前面的剧集先下完，你可以边下边看。总体会稍慢一些。
get-show-sequential-off = 关闭：客户端按节点提供的任意顺序下载分块。
get-show-rolling = 滚动下载
get-show-rolling-on = 开启：现在下载 { $count } 集，看完一集就开始下载下一集。
get-show-rolling-on-delete = 开启：现在下载 { $count } 集，看完一集就开始下载下一集。看过的剧集会自动删除。
get-show-rolling-off = 关闭：所有选中的剧集同时下载。
get-show-follow-off = 关闭：新剧集会在这里显示为空缺，不会自动下载。
get-show-follow-no-feed = { $source } 没有可追更的订阅源，所以新剧集无法从它自动下载。
get-show-follow-pick-group = 请先选择字幕组：一个订阅只追踪一个字幕组和画质。
get-show-follow-batch-only = { $group } 在这里只有合集，没有单集订阅源可订阅。
get-show-follow-on = 开启：在 { $source } 上订阅 { $feed }。新剧集出现后会自动下载。
get-show-confirm = { $episodes }正在下载。替换会取消该下载，并把未完成的文件移到回收站。
get-show-confirm-go = 取消并替换
get-show-state-error = 错误
get-show-state-files-missing = 文件缺失
get-show-state-stopped = 已停止
get-show-state-waiting-peers = 正在等待节点
get-show-state-metadata = 正在获取元数据
get-show-state-queued = 排队中
get-show-state-checking = 正在校验文件
get-show-state-allocating = 正在分配空间
get-show-state-moving = 正在移动文件
get-show-state-waiting = 等待中
get-show-a-batch = 合集
get-show-no-group = 名称中没有字幕组
get-show-likely = 可能来自 { $source }
get-show-tracker = Tracker { $tracker }
get-show-not-known = 尚不清楚
get-show-bytes-of = { $done } / { $size }
get-show-speed-down = 下载 { $speed }/s
get-show-time-left = 剩余 { $wait }
get-show-stopping = 正在停止
get-show-starting = 正在开始
get-show-stop = 停止
get-show-start-tip = 重新开始下载
get-show-stop-tip = 停止下载，已下载的数据会保留
get-show-cancelling = 正在取消
get-show-cancel-tip = 取消此下载，并把已写入的内容移到回收站
get-show-episode-order = 按集数顺序下载
get-show-episode-order-on = 开启：从每个文件的开头下载分块，前面的剧集先下完。
get-show-cube-skipped = 第 { $number } 集：已跳过
get-show-cube-done = 第 { $number } 集：已完成
get-show-cube-percent = 第 { $number } 集：{ $percent }%
get-show-fact-torrent = 种子
get-show-fact-release = 资源
get-show-fact-from = 来源
get-show-fact-saving-to = 保存到
get-show-span-counting = 统计中
get-show-span-unknown = { $runs }？
get-show-span-episodes = 第 { $runs } 集
get-show-cube-no-release = 第 { $number } 集：{ $group } 没有资源
get-show-seeders = { $count } 个做种
get-show-cube-on-disk = 已在磁盘上，点击替换
get-show-cube-downloading = 正在下载，点击替换
get-show-extra-complete-series = 全集
get-show-extra-multi-season = 多季
get-show-extra-ova = OVA
get-show-extra-ovas = OVA
get-show-extra-specials = 特别篇
get-show-extra-movie = 剧场版
get-show-extra-movies = 剧场版
get-show-extra-extras = 附加内容
get-show-extra-ep = 第 { $runs } 集
get-show-extra-badge-count = +{ $count }
get-show-extra-badge-more = +更多
get-show-other-zero = { $title } 0
get-show-span-note-plus = + { $items }
get-show-extra-count =
    { $count ->
       *[other] + { $count } 个附加内容
    }
get-show-extra-videos =
    { $count ->
       *[other] { $count } 个视频
    }
get-show-extra-episodes-more = { $episodes } + 更多
get-show-batch-counting-short = 统计中…
get-show-plan-also = 此种子还包含
get-show-plan-different-show = 另一部番剧
get-show-plan-whole-torrent = 整个种子
get-show-plan-videos-unit =
    { $count ->
       *[other] 个视频
    }
get-show-plan-other-summary = 这个种子是《{ $other }》的，不是《{ $show }》的。
get-show-plan-other-fallback = 这部番剧
get-show-plan-complete-with = 全集，含 { $items }。
get-show-plan-complete-only = 全集合集包。
get-show-plan-includes = 包含 { $items }。
get-show-plan-items = { $items }。
get-show-plan-extra-beyond =
    { $count ->
       *[other] 除了这些剧集外，还有 { $count } 个附加视频。
    }
get-show-go-other = 获取 { $title }
get-show-go-other-batch = 获取 { $title } 合集
get-show-go-more-count = { $base } + 另外 { $count } 项
get-show-go-more = { $base } + 更多

## TorrentRow

torrent-row-state-downloading = 下载中
torrent-row-state-stalled = 停滞
torrent-row-state-metadata = 正在获取元数据
torrent-row-state-queued = 排队中
torrent-row-state-stopped = 已停止
torrent-row-state-done = 已完成
torrent-row-state-seeding = 做种中
torrent-row-state-checking = 校验中
torrent-row-state-moving = 移动中
torrent-row-state-error = 错误
torrent-row-state-files-missing = 文件缺失
torrent-row-state-making-room = 正在腾出空间
torrent-row-state-finding-peers = 正在寻找节点
torrent-row-state-waiting = 等待中
torrent-row-done-of-size = { $done } / { $size }
torrent-row-speed-down = 下载 { $speed }/s
torrent-row-speed-up = 上传 { $speed }/s
torrent-row-time-left = 剩余 { $time }
torrent-row-seeders = { $count } 个做种
torrent-row-rolling = 滚动下载，第 { $next } 至 { $through } 集，共 { $total } 集
torrent-row-stop = 停止
torrent-row-seed = 做种

## SourceRow

source-row-counts = { $count } 部番剧
source-row-counts-movies = { $count } 部番剧，{ $movies } 个电影文件夹
source-row-unavailable = 不可用
    .tip = Anibeam 无法访问这个文件夹。如果它在未接入或未挂载的磁盘上，接上后 Anibeam 会重新识别。如果文件夹移动了，请在这里移除它并添加新位置。
source-row-rescan = 重新扫描
source-row-remove-question = 移除 { $name }、其中 { $count } 部番剧及观看记录？

## StartSourceSheet

start-source-title = 为 { $name } 启动 { $service }？
start-source-busy = 正在启动 { $service }。它响应后 { $name } 就会开启，最多可能需要一分钟。
start-source-body = { $service } 是替 Anibeam 搜索 { $name } 的服务。启动后它会在这台电脑的后台运行，Anibeam 关闭后也会继续运行。
start-source-starting = 正在启动

## SearchProgress

search-progress-why-slow = { $endpoint } 现在响应较慢。
search-progress-searching = 搜索中
search-progress-seconds = { $seconds } 秒
search-progress-try = 试试 { $endpoint }

## ReleaseTable

release-table-col-release = 资源
release-table-col-group = 字幕组
release-table-col-res = 分辨率
release-table-col-rip = 片源
release-table-col-ep = 集
release-table-col-size = 大小
release-table-col-seeders = 做种
release-table-col-leechers = 下载者
release-table-col-downloads = 完成数
release-table-col-released = 发布时间
release-table-tick-all = 选择所有发布
release-table-untick-all = 取消选择所有发布
release-table-on-disk = 已在磁盘上
release-table-other-on-disk = 磁盘上有其他资源
release-table-season-batch = 第 { $season } 季合集
release-table-batch = 合集
release-table-via = 来自 { $source }
release-table-season-episode = S{ $season } { $episode }
release-table-episode-range = { $first }-{ $last }
release-table-date-format = yyyy年M月d日 HH:mm
release-table-download = 下载
release-table-more = 还有 { $count } 个。缩小范围或排序可以先看到其他资源。
release-table-pick = 选择此资源

## DownloadsPage

downloads-title = 下载
downloads-builtin-client = 内置客户端
downloads-start-done = { $name } 正在运行并已开启
downloads-disk-film = 剧场版
downloads-disk-watched = 已看 { $size }
downloads-disk-all-watched = 全部已看
downloads-delete-watched-menu = 所有已看剧集：{ $count } 集，{ $size }
downloads-delete-finished-menu = 所有看完的已完结番剧：{ $count } 部，{ $size }
downloads-titles-and = { $list }和{ $last }
downloads-titles-more = { $list }等 { $count } 部
downloads-delete-finished-none = 没有已完结且全部看完的番剧
downloads-delete-watched-none = 磁盘上没有已看的内容
downloads-delete-finished-heading = 删除 { $count } 部已完结番剧，{ $size }？
downloads-delete-finished-base = { $titles }。只包括标为已完结且每集都已看过的番剧；仍在播出或未确认完结的番剧会保留。它们的所有文件（包括附加内容）都会移到回收站，它们的种子会从 { $client } 移除，之后可以重新下载。
downloads-delete-watched-heading = 删除 { $count } 集已看剧集，{ $size }？
downloads-delete-watched-base = 所有番剧中你看过的每一集。没看的剧集和附加内容会保留。文件和字幕会移到回收站，可以从那里找回。它们的种子会从 { $client } 移除，之后可以重新下载。
downloads-move-to-trash = 移到回收站
downloads-remove-group-torrents = 移除它的 { $count } 个种子
downloads-run-span = { $from } 至 { $to }
downloads-run-pair = { $first } 和 { $second }
downloads-gap-missing = 缺少第 { $runs } 集
downloads-gap-not-downloaded = 第 { $runs } 集未下载
downloads-gap-then-not-downloaded = { $runs } 未下载
downloads-trying-query = 正在尝试 { $query }
downloads-client-settings = 种子客户端设置
downloads-error-unknown = 出了点问题，请重试。
downloads-search-all-off = 所有来源都已关闭。开启一个才能搜索。
downloads-turn-on = 开启 { $name }
downloads-search-no-sources = 还没有搜索来源。请在设置的“下载”中添加来源列表。
downloads-no-sources = 还没有可搜索的来源
downloads-search-none-started = 没有来源能开始搜索，请稍后再试。
downloads-auto-resolution = 已筛选为 { $resolution }，可用的最高清晰度
downloads-search-one-failed = 在 { $name } 上的搜索没有成功。请重试，或换个来源搜索。
downloads-search-all-failed = 所有来源都无法搜索，请稍后再试。
downloads-narrowing-on = 正在 { $name } 上缩小范围
downloads-refine-zero = 这样会什么都不剩，所以列表保持原样。
downloads-refine-no-match = 没有资源匹配这个词。
downloads-refine-empty = 输入一个词来缩小范围。
downloads-refine-no-change = 这样不会有任何变化。
downloads-movie-tick-one = 选择一个发布，然后点“作为电影下载”。
downloads-group-downloading = 下载中
downloads-group-seeding = 做种中
downloads-group-done = 已完成
downloads-group-stopped = 已停止
downloads-group-broken = 文件缺失
downloads-sub-nofeed = 无法追更
downloads-sub-complete = 已完成
downloads-sub-airing = 播出中
downloads-sub-incomplete = 不完整
downloads-sub-missing = 不在媒体库中
downloads-torrents = { $count } 个种子
downloads-rule-film-on-disk = 剧场版，已在磁盘上
downloads-rule-all-here = 全部 { $total } 集都在
downloads-rule-next =
    { $predicted ->
        [yes] 第 { $episode } 集预计 { $time }后
       *[no] 第 { $episode } 集 { $time }后
    }
downloads-rule-next-span =
    { $predicted ->
        [yes] 第 { $episode } 至 { $through } 集预计 { $time }后
       *[no] 第 { $episode } 至 { $through } 集 { $time }后
    }
downloads-rule-have-of = 这里有 { $have } / { $total } 集
downloads-rule-have = 这里有 { $count } 集
downloads-tag-not-downloaded = 未下载
downloads-tag-missing = 缺少 { $count } 集
downloads-tag-n-not-downloaded = { $count } 集未下载
downloads-tag-unknown = 未知
downloads-speed-down = 下载 { $speed }/s
downloads-time-left = 剩余 { $time }
downloads-repair-trying = 正在尝试更短的搜索
downloads-sent-to-client = 已把《{ $title }》发送到 { $client }
downloads-sent-to-client-adding = 已把《{ $title }》发送到 { $client }，对方仍在添加中。
downloads-files-torrents = 种子下载的内容
downloads-files-torrents-remote = 种子下载的内容，由 { $client } 删除
downloads-files-folder-and = { $folder } 和{ $torrents }
downloads-unsubscribe-heading = 取消订阅《{ $title }》？
downloads-followed-times = 已追更 { $count } 次
downloads-keep-one = 只留一个
downloads-keep-heading = 为《{ $title }》只保留一个订阅
downloads-keep-confirm =
    { $count ->
       *[other] 移除其余 { $count } 个
    }
downloads-unsubscribe-base = 它的订阅源和下载规则会从 { $client } 移除，不会再下载新剧集。
downloads-unsubscribe-complete-heading = 取消全部 { $count } 部已完成番剧的订阅？
downloads-unsubscribe-complete-base = 它们的订阅源和下载规则会从 { $client } 移除。它们的所有剧集都已在媒体库中。
downloads-files-folders-and-torrents = 它们的文件夹和种子下载的内容
downloads-subscription-stays = { $base } 订阅会保留。
downloads-cancel-heading = 取消《{ $title }》？
downloads-cancel-group-base = 它的 { $count } 个下载会停止，并从 { $client } 移除。
downloads-files-so-far-it = 它目前已下载的内容
downloads-files-so-far-they = 它们目前已下载的内容
downloads-cancel-download = 取消下载
downloads-keep-downloading = 继续下载
downloads-remove-heading = 移除《{ $title }》？
downloads-remove-group-base = 它的 { $count } 个种子会从 { $client } 移除；除非勾选下方选项，文件会保留。
downloads-remove-detail-base = 它的 { $count } 个种子会从 { $client } 移除；除非勾选下方选项，文件会保留。
downloads-remove-broken-heading = 移除全部 { $count } 部文件缺失番剧的种子？
downloads-remove-broken-base = 它们的 { $count } 个种子会从 { $client } 移除。它们的文件夹已不存在，所以不会动任何文件；订阅会保留。
downloads-remove-torrent-heading = 移除这个种子？
downloads-files-it-downloaded = 它下载的内容
downloads-cancel-torrent-heading = 取消此下载？
downloads-cancel-many-heading = 取消 { $count } 个下载？
downloads-cancel-many-base = 这部番剧的所有下载都会停止，并从 { $client } 移除。
downloads-cancel-many-finished = { $base } 已完成的（{ $count } 个）也会从 { $client } 移除，文件会保留。
downloads-cancel-all = 全部取消
downloads-summary-connecting = 正在连接。
downloads-summary-client-on = { $client } { $version } 已连接。
downloads-summary-client-off = { $client } 未连接。请在设置的“下载”中检查它的地址和密码。
downloads-summary-native = Anibeam 自己搜索你的来源。
downloads-summary-native-with = Anibeam 自己搜索你的来源。{ $client }
downloads-subscribed-as = 已订阅为“{ $name }”。
downloads-asked-to-subscribe = 已请求 { $client } 订阅《{ $name }》，对方仍在设置中。
downloads-repaired = 已修复“{ $name }”：订阅源找到 { $count } 个资源
downloads-repaired-keeps = 已修复“{ $name }”：订阅源找到 { $count } 个资源，规则保留“{ $term }”
downloads-sent-torrents = 已把 { $count } 个种子发送到 { $client }。
downloads-sent-torrents-adding = 已把 { $count } 个种子发送到 { $client }，对方仍在添加中。
downloads-added-torrents = 已添加 { $count } 个种子。
downloads-trashed-paths = 《{ $title }》的 { $count } 个路径已移到回收站
downloads-show-gone = 这部番剧已不在媒体库中
downloads-activity-hide = 隐藏活动
downloads-activity = 活动
downloads-moving = { $count } 个下载进行中
downloads-back = 返回下载
downloads-chip-search-ready = 搜索就绪
downloads-chip-search-starting = 搜索启动中
downloads-chip-search-off = 搜索已关闭
downloads-chip-client-on = { $client } { $version }
downloads-chip-client-off = { $client } 已关闭
downloads-chip-client-not-connected = { $client } 未连接。请重新连接，或在设置中检查它的地址
downloads-chip-client-switch = 点击切换客户端
downloads-connecting = 正在连接
downloads-reconnect = 重新连接
downloads-search-placeholder = 搜索番剧或资源名称
downloads-search-go-tip = 在 { $names } 上搜索资源名称
downloads-search-go-off = 所有来源都已关闭。
downloads-suggest-airing =
    { $predicted ->
        [yes] 播出中，第 { $episode } 集预计 { $time }后
       *[no] 播出中，第 { $episode } 集 { $time }后
    }
downloads-suggest-airing-span =
    { $predicted ->
        [yes] 播出中，第 { $episode } 至 { $through } 集预计 { $time }后
       *[no] 播出中，第 { $episode } 至 { $through } 集 { $time }后
    }
downloads-suggest-finished = 已完结
downloads-suggest-in-library = 已在媒体库中
downloads-suggest-on-anilist = AniList 上有，不在媒体库中
downloads-plan-to-watch = 想看
downloads-suggest-release-search = 改为在 { $names } 上搜索资源名称“{ $query }”
downloads-key-return = Enter
downloads-magnet-invalid = 这个磁力链接没有指向任何种子
downloads-magnet-film = 作为电影下载
downloads-sources = 来源
downloads-source-hint-starting = 启动中
downloads-source-hint-down = 未运行
downloads-source-with-state = { $name }：{ $state }
downloads-source-tip-down = { $name } 需要的辅助服务没有运行。点击启动。
downloads-source-tip-on = 搜索会询问 { $name }。点击关闭。
downloads-source-tip-off = 已关闭。点击重新询问 { $name }。
downloads-source-tip-url = { $tip } { $url }
downloads-check = 检查
    .tip = 询问每个按需启动的来源是否在运行，不会启动任何服务。
downloads-check-busy = 检查中
downloads-back-to-grid = 返回网格
    .tip = 回到《{ $title }》及各来源找到的内容。按 Esc 也可以。
downloads-releases-on = { $name } 上有 { $count } 个资源
downloads-found-searching = 搜索中
downloads-found-failed = 失败
downloads-found-cancelled = 已取消
downloads-found-retry-tip =
    { $why }
    点击重试
downloads-facet-groups = 字幕组
downloads-facet-quality = 画质
downloads-facet-words = 关键词
downloads-filters-fewer = 收起筛选
downloads-filters-more = 更多筛选（{ $count }）
downloads-narrow-placeholder = 输入词语缩小范围，-词语 表示排除
downloads-best-match = 最佳匹配
    .tip = 保留看起来最符合的资源：{ $query }
downloads-best-match-none = 这里没有特别突出的资源
downloads-strip-have-of = 磁盘上有 { $have } / { $total } 集
downloads-strip-have = 磁盘上有 { $count } 集
downloads-strip-next =
    { $predicted ->
        [yes] 第 { $episode } 集预计 { $time }后
       *[no] 第 { $episode } 集 { $time }后
    }
downloads-strip-next-span =
    { $predicted ->
        [yes] 第 { $episode } 至 { $through } 集预计 { $time }后
       *[no] 第 { $episode } 至 { $through } 集 { $time }后
    }
downloads-strip-complete = 已完整
downloads-strip-line-more = { $disk }，{ $more }。
downloads-sentence = { $text }。
downloads-strip-none-on-disk = 这些资源都不是你已有的剧集。
downloads-strip-on-disk = 这里有 { $count } 个资源就是你已有的文件，标为“已在磁盘上”
downloads-strip-other-on-disk = 有 { $count } 个资源对应的剧集你已从其他资源获得
downloads-strip-both = { $first }；{ $second }。
downloads-tick-missing = 选择缺少的 { $count } 集
    .tip = 为缺少的每一集选择做种最多的发布
downloads-open-in-library = 在媒体库中打开
downloads-not-this-show = 不是这部番剧
downloads-no-releases = 没有资源
downloads-try-source = 试试 { $name }
downloads-ticked = 已选 { $count } 个发布
downloads-nothing-ticked = 未选择任何内容
downloads-ticked-size = 合计 { $size }。
downloads-tick-all = 全选
downloads-working = 处理中
downloads-download-ticked = 下载 { $count } 个资源
downloads-download-shown = 下载显示的 { $count } 个
downloads-download-all = 全部下载 { $count } 个
downloads-download-movie = 作为电影下载
    .tip = 一个选中的发布，直接存入电影文件夹
downloads-subscribe = 订阅
downloads-name-placeholder = 取自第一个资源
downloads-subscribe-search = 订阅此搜索
downloads-subscribe-no-feed = 这里没有可订阅的订阅源
downloads-preview-again = 再次显示规则
downloads-preview-show = 显示它生成的规则
downloads-preview-from = 来自 { $host }
downloads-preview-from-named = 来自 { $host }（{ $name }）
downloads-preview-must = 必须包含 { $terms }
downloads-preview-must-not = 不能包含 { $terms }
downloads-lens-gaps-count = 媒体库空缺  { $count }
downloads-lens-airing-count = 播出中  { $count }
downloads-lens-following-count = 追更中  { $count }
downloads-lens-downloaded-count = 已下载  { $count }
downloads-nothing-missing = 没有缺失文件
downloads-need-files =
    { $count ->
       *[other] { $count } 项下载缺失文件
    }
downloads-need-errors =
    { $count ->
       *[other] { $count } 个下载因错误停止
    }
downloads-need-show = 查看
downloads-lens-airing-none = 媒体库中没有播出中的番剧
downloads-airing-now = 正在播出
downloads-lens-following = 追更中
downloads-card-next =
    { $predicted ->
        [yes] 第 { $episode } 集预计 { $time }后
       *[no] 第 { $episode } 集 { $time }后
    }
downloads-card-next-span =
    { $predicted ->
        [yes] 第 { $episode } 至 { $through } 集预计 { $time }后
       *[no] 第 { $episode } 至 { $through } 集 { $time }后
    }
downloads-rules-error = Anibeam 无法读取你的订阅，请稍后再试。
downloads-removing-to-go = 正在移除，还剩 { $count } 个
downloads-unsubscribe-all = 全部取消订阅 { $count } 个
downloads-unsubscribe = 取消订阅
downloads-no-rules = 没有订阅
downloads-search = 搜索
downloads-usage-watched = 已看
downloads-usage-not-watched = 未看
downloads-deleting = 正在删除
downloads-delete-watched = 删除已看
downloads-delete-watched-frees = 删除已看的 { $size }
downloads-remove-all = 全部移除 { $count } 个
downloads-on-disk = 磁盘上
downloads-nothing-downloaded = 还没有下载
downloads-client-off-title = { $client } 未连接
downloads-connect-again = 重新连接
downloads-view-grid = 网格
downloads-view-list = 列表
downloads-chip-subscribed = 已订阅
downloads-speed-up = 上传 { $speed }/s
downloads-broken-some = { $count } 个文件缺失
downloads-tag-watched = 已看

## PlayerDelays.qml

player-delays-title = 延迟
player-delays-subtitles = 字幕
player-delays-audio = 音频
player-delays-subtitles-earlier = 字幕提前 0.1 秒
player-delays-subtitles-later = 字幕延后 0.1 秒
player-delays-audio-earlier = 音频提前 0.1 秒
player-delays-audio-later = 音频延后 0.1 秒
player-delays-reset = 重置为 0，直到下一个文件
player-delays-none = 无延迟

## TrackPicker.qml

track-picker-off = 关闭

## RollControls.qml

roll-controls-window = 保持 { $ahead } 集就绪：第 { $next } 至 { $through } 集，共 { $total } 集
roll-controls-window-watched = 保持 { $ahead } 集就绪：第 { $next } 至 { $through } 集，共 { $total } 集，已看 { $watched } 集
roll-controls-more = 再获取 { $count } 集
roll-controls-more-tip = 现在就下载后面的剧集。你追上后，滚动下载会继续。
roll-controls-fewer-tip = 少预留一集
roll-controls-ahead = 预留 { $count } 集
roll-controls-further-tip = 多预留一集
roll-controls-all = 全部获取
roll-controls-all-tip = 不再只预留几集，下载剩下的所有剧集
roll-controls-all-question = 下载剩下的全部 { $count } 集？

## PlayerChrome.qml

player-chrome-delays = 字幕和音频延迟
player-chrome-audio = 音轨
player-chrome-subtitles = 字幕
player-chrome-subtitles-off = 关闭字幕
player-chrome-casting-to = 正在投屏到 { $device }
player-chrome-cast = 投屏到电视
player-chrome-mark-watched = 标为已看
player-chrome-shortcuts = 键盘快捷键
player-chrome-fullscreen = 全屏
player-chrome-exit-fullscreen = 退出全屏
player-chrome-stay = 留下
player-chrome-skip-intro = 跳过片头
player-chrome-skip-outro = 跳过片尾
player-chrome-playing-on = 正在 { $device } 上播放
player-chrome-replay = 重播

## CastPage.qml

# Tip of the control panel's button that goes back 10 seconds on the TV
cast-back-10 = 快退 10 秒
# Tip of the control panel's button that goes forward 10 seconds on the TV
cast-forward-10 = 快进 10 秒
# Once casting stopped: goes on in this window from where the TV was
cast-play-here = 在这里播放

## PlayerPage.qml

player-title = 播放器
player-next = 下一集
player-next-season = 下一季
player-extra-no-next = 附加内容没有下一集
player-last-episode = 这是最后一集
player-extra-no-previous = 附加内容没有上一集
player-first-episode = 这是第一集
player-resumed-at = 从 { $time } 继续
player-start-over = 从头开始
player-audio-track = 音频：{ $track }
player-subtitles-track = 字幕：{ $track }
player-subtitles-on = 字幕：开启
player-subtitles-off = 字幕已关闭
player-no-subtitles = 这个文件没有字幕
player-delay-seconds = { $value } 秒
player-audio-delay = 音频延迟 { $value }
player-subtitle-delay = 字幕延迟 { $value }
player-volume = 音量 { $volume }
player-speed = 速度 { $speed }×
player-hold-fast = 按住时 2×
player-no-chapters = 这个文件没有章节
player-last-chapter = 这是最后一章
player-chapter = 第 { $number } 章
player-chapter-titled = 第 { $number } 章：{ $title }
player-screenshot-saved = 已保存到 Pictures/Anibeam
player-skipped-intro = 已跳过片头
player-skipped-outro = 已跳过片尾
player-undo = 撤销
player-not-tracked-because = 未追踪：{ $reason }。
player-outcome-said = { $tracker }：{ $words }
player-outcome-failed = 无法更新 { $tracker }
player-outcome-ok = { $tracker } 已更新
player-outcome-at = { $tracker } 进度 { $progress }
player-outcome-tracked = 已追踪
player-outcome-not-tracked = 未追踪
player-outcome-could-not-update = 无法更新你的列表
player-outcome-tracked-list = 已追踪：{ $list }
player-outcome-not-tracked-list = 未追踪：{ $list }
player-outcome-failed-list = 无法更新你的列表：{ $list }
player-rated = 已评 { $score } 分
player-score-failed = 无法保存评分
player-would-not-play = 这一集无法播放。文件可能已损坏或不见了。
player-get-it-again = 重新获取
player-frame = 第 { $number } 帧，{ $time }
player-audio-title = 音频
player-subtitles-title = 字幕
player-cast-to = 投屏到
player-cast-looking = 正在查找 Chromecast 和电视
player-cast-unreachable = 无法连接电视
player-cast-tv = 电视
player-cast-stop = 停止投屏到 { $device }
player-cast-connecting = 正在连接
player-cast-loading = 正在加载
player-cast-playing = 正在播放
player-cast-paused = 已暂停
player-cast-finished = 已结束
player-cast-stopped = 已停止
player-cast-device = { $device }，{ $kind }
player-rate-prompt = 已追踪最后一集。给这部番剧评个分？
player-rate = 评分
player-not-now = 以后再说
player-rewatching = 在重看吗？

## EndpointReposPanel.qml

endpoint-repos-panel-title = 来源列表
endpoint-repos-panel-could-not-start = Anibeam 无法启动它，请稍后再试。
endpoint-repos-panel-needs-value = { $name } 需要填写值
endpoint-repos-panel-values-of = { $name } 的值
endpoint-repos-panel-asks-again = { $name } 版本 { $version } 再次请求填写
endpoint-repos-panel-needs-fields = 需要先填写 { $fields } 才能搜索。
endpoint-repos-panel-no-longer-offered = 它的来源列表已不再提供。
endpoint-repos-panel-update-requests-to = 更新后会向 { $host } 发送请求。
endpoint-repos-panel-unreadable = 无法读取此来源列表。点“刷新列表”重试。
endpoint-repos-panel-checking = 检查中
endpoint-repos-panel-add = 添加
endpoint-repos-panel-fingerprint = 密钥指纹  { $fingerprint }
endpoint-repos-panel-saving = 保存中
endpoint-repos-panel-install = 安装
endpoint-repos-panel-update = 更新
endpoint-repos-panel-added-by-you = 由你添加
endpoint-repos-panel-version = v{ $version }
endpoint-repos-panel-update-to = 更新到 v{ $version }
endpoint-repos-panel-add-value = 填写它的值
endpoint-repos-panel-change = 更改 { $fields }
endpoint-repos-panel-asks-for = 需要你的 { $fields }。
endpoint-repos-panel-by-hand = 手动添加
endpoint-repos-panel-name = 名称
endpoint-repos-panel-refreshing = 正在刷新
endpoint-repos-panel-refresh = 刷新列表
# A source list link (anibeam://add-repo) asks before adding, or says why it adds nothing
endpoint-repos-panel-link-ask = 要从链接添加此来源列表吗？
endpoint-repos-panel-link-no-url = 此链接中没有来源列表地址。
endpoint-repos-panel-link-not-a-url = 无法读取此链接中的来源列表地址。
endpoint-repos-panel-link-not-https = 此链接中的来源列表地址未使用 https，因此没有添加任何内容。
endpoint-repos-panel-adult-name = { $name }（18+）

## SourceAttach.qml

source-attach-placeholder = 粘贴来源列表的地址
source-attach-what = 什么是来源列表？
source-attach-recent = 用过的
source-attach-added = { $count ->
    [one] 已添加 { $name }：已开启 { $count } 个来源。
   *[other] 已添加 { $name }：已开启 { $count } 个来源。
}
source-attach-added-none = 已添加 { $name }。没有可新开启的来源。
source-attach-waiting = { $count ->
    [one] { $names } 需要先填一个值。
   *[other] { $names } 需要先填值。
}
source-attach-fill-in = 填写

## ScheduleSheet.qml

schedule-episodes-range = 第 { $first } 至 { $last } 集
schedule-day-format = yyyy年M月d日 ddd
schedule-month-format = yyyy年M月
schedule-tile-day-format = M月d日
schedule-tile-month-format = yyyy年M月
schedule-some-time-in = { $year } 年内
schedule-no-date-yet = 暂无日期
schedule-tile-guess = ≈ { $date }
schedule-tile-no-date = 无日期
schedule-tile-last = 最终
schedule-tile-out = 已播
schedule-ends-at = 到第 { $number } 集结束
schedule-dated-by-site = { $count } 集日期来自 { $site }
schedule-dated-by-record = { $count } 集日期来自番剧信息
schedule-set-by-you = { $count } 集由你设置
schedule-guessed-weekly = { $count } 集按每周推算
schedule-nothing-set = 还没有设置
schedule-saved = 已保存
schedule-cleared = 已清除排期备注
schedule-title = 剧集和日期
schedule-season = 第 { $number } 季
schedule-ask-agent = 询问 { $agent }
schedule-done-pasting = 粘贴完成
schedule-paste-list = 粘贴列表
schedule-agent-looking = { $agent } 正在查找日期。点“保存”之前不会保存任何内容。
schedule-agent-stopped = { $agent } 已停止：{ $error }
schedule-stop = 停止
schedule-paste-placeholder = 粘贴放送列表、表格或帖子
schedule-show-more = 显示更多剧集
schedule-picked-one = 第 { $number } 集：
schedule-picked = { $count } 集：
schedule-date-placeholder = 1月7日、2027年3月、2027
schedule-set-date = 设置日期
schedule-weekly = 每周
schedule-not-last = 不是最后一集
schedule-last-episode = 最后一集
schedule-clear-date = 清除日期

## ShowPage.qml

show-title = 番剧
show-runtime-each = 每集 { $runtime }
show-add-to-list = 加入列表
show-moving-to = 正在移到“{ $list }”
show-moved-to = 已移到“{ $list }”
show-relation-related = 相关
show-relation-format = { $relation }，{ $format }
show-no-poster = 无海报
show-reading-anilist = 正在读取 AniList
show-not-in-library = 不在媒体库中
show-get-episodes = 获取剧集
show-trailer = 预告片
show-forecast = 契合度 { $percent }%
show-because-you-watched = 因为你看过
show-hidden-loved = 符合 { $count } 个你常喜欢的隐藏标签
show-you-gave-it = 你给了 { $score } 分
show-story = 剧情
show-related = 相关作品
show-recommendations = 推荐
show-from-anilist = 来自 AniList
show-reading-rest = 正在从 AniList 读取其余内容

## ConnectSheet.qml

connect-connected-to = 已连接 { $name }
connect-connect-to = 连接 { $name }
connect-did-not-finish = 登录没有完成
connect-finish-in-browser = 请在浏览器中完成
connect-signed-in-anilist = 已登录为 { $account }。你的列表在“在看”页面中。
connect-signed-in-mal = 已登录为 { $account }。观看时会在那里标记剧集。
connect-page-open = { $name } 的登录页面已在浏览器中打开。在那里批准 Anibeam 后，此对话框会自动关闭。
connect-page-opening = 正在浏览器中打开 { $name } 的登录页面。
connect-open-watching = 打开“在看”
connect-done = 完成
connect-open-again = 重新打开登录页面
connect-client-secret = 客户端密钥
connect-save-try-again = 保存并重试
connect-change-client-id = 更改客户端 ID
connect-step-create-anilist = 在 AniList 上创建客户端
connect-step-create-mal = 在 MyAnimeList 上创建应用
connect-step-create-anilist-body = 打开 AniList 的开发者设置，创建新客户端，并把这个地址原样粘贴到它的 Redirect URL 框中。
connect-step-create-mal-body = 打开 MyAnimeList 的 API 页面，以 App Type“other”创建 ID，并把这个地址原样粘贴到它的 App Redirect URL 框中。
connect-open-developer-page = 打开开发者页面
connect-copy-address = 复制地址
connect-step-paste-id = 粘贴应用的 ID
connect-step-paste-id-anilist = AniList 称它为 Client ID：新客户端页面上的数字。
connect-step-paste-id-mal = MyAnimeList 称它为 Client ID：新应用页面上的长字符串。
connect-client-id = 客户端 ID
connect-client-secret-web = 客户端密钥（仅限 Web 应用）
connect-step-connect-body = 浏览器会打开，你可以登录 { $name } 并批准 Anibeam。

## SettingsPage

settings-title = 设置
settings-search-placeholder = 搜索设置
settings-needs-attention = 需要注意
settings-section-library = 媒体库
settings-section-player = 播放器
settings-section-accounts = 账号
settings-section-appearance = 外观
settings-section-playback = 播放
settings-section-keys = 键盘
settings-section-downloads = 下载
settings-section-tracking = 观看追踪
settings-section-connections = 连接
settings-section-plugins = 插件
settings-section-browse = 浏览
settings-section-storage = 数据与存储
settings-section-security = 安全与隐私
settings-section-advanced = 高级
settings-section-about = 关于
settings-section-supporters = 支持者
settings-section-developer = 开发者
settings-results = { $count } 项设置匹配
settings-results-none = 没有匹配项

settings-find-folders =
    .words = 添加 文件夹 扫描 重新扫描 移除 来源 路径 收藏
settings-find-matching =
    .words = 元数据 番剧信息 信息来源 anilist tvmaze 顺序 匹配
settings-find-hidden-shows =
    .words = 隐藏 显示 取消隐藏
settings-find-hidden-airing =
    .words = 不感兴趣 播出 重新显示
settings-find-calendar =
    .words = 日历 ics ical 播出 排期 订阅
settings-find-anime-lists =
    .words = anilist myanimelist mal 登录 连接 账号 断开 追踪
settings-find-main-list =
    .words = 进度 卡片 主要 追踪
settings-find-sync-now =
    .words = 刷新 进度 列表 追踪 同步
settings-find-on-hold =
    .words = 搁置 暂停 闲置 未动 天数
settings-find-language =
    .words = 语言 翻译 区域 英语 中文
settings-find-title-language =
    .words = 标题 罗马字 英语 日语 名称
settings-find-mode =
    .words = 深色 浅色 系统 主题 夜间
settings-find-theme =
    .words = 终端 桌面 系统 主题 来源 kitty 配色 颜色 方案 base16 强调色 高亮
settings-find-text-size =
    .words = 字体 文字 字号 更大 更小 缩放 阅读 无障碍
settings-find-density =
    .words = 紧凑 舒适 间距 大小 密度
settings-find-poster-size =
    .words = 卡片 小 中 大 海报
settings-find-grid-display =
    .words = 紧凑 宽松 网格 卡片 海报 标题 下方 显示 布局
settings-find-out-now =
    .words = 播出 已播出 卡片 列表 行 样式 横幅 海报
settings-find-out-now-cards =
    .words = 播出 已播出 网格 列 行 布局
settings-find-reduce-motion =
    .words = 动画 动效 无障碍
settings-find-app-icon =
    .words = 图标 标志 启动器 程序坞 任务栏 窗口 深色
settings-find-skip-intros =
    .words = 片头 op 自动 跳过 aniskip 章节
settings-find-skip-outros =
    .words = 片尾 ed 演职员表 自动 跳过 aniskip
settings-find-mpv-settings =
    .words = mpv mpv.conf 配置 高级
settings-find-discord =
    .words = discord rich presence 状态 个人资料
settings-find-next-episode =
    .words = 下一集 按钮 标题 自动播放 结束
settings-find-subtitle-languages =
    .words = 语言 轨道 字幕
settings-find-audio-languages =
    .words = 语言 音轨 配音 日语
settings-find-start-over =
    .words = 重置 默认 字幕 样式
settings-find-size =
    .words = 大小 缩放 字幕
settings-find-position =
    .words = 位置 高度 边距 字幕
settings-find-styled =
    .words = 特效字幕 ass 覆盖 强制
settings-find-font =
    .words = 字体
settings-find-text-colour =
    .words = 颜色 文字颜色
settings-find-outline =
    .words = 描边 边框 轮廓
settings-find-background =
    .words = 背景框 透明度 背景
settings-find-bold =
    .words = 粗体 字重
settings-find-keys-player =
    .words = 键盘 快捷键 按键 热键
settings-find-keys-player-around =
    .words = 键盘 快捷键 全屏 下一集 上一集 返回
settings-find-keys-around =
    .words = 键盘 快捷键 返回 前进 右键 菜单 全屏
settings-find-keys-anywhere =
    .words = 键盘 快捷键 按键 热键 设置 退出
settings-find-torrent-client =
    .words = qbittorrent 密码 用户名 地址 webui seedbox 种子 客户端
settings-find-next-few =
    .words = 滚动 预留 剧集 提前 删除 已看 保留 磁盘 空间
settings-find-seeding =
    .words = 做种 上传 分享率 种子 房间 seed seeding
settings-find-unsubscribe =
    .words = 清理 订阅源 完结 取消订阅
settings-find-delete-watched =
    .words = 删除 已看 看完 番剧 释放 磁盘 空间 清理 回收站
settings-find-last-search =
    .words = 下载 搜索 记住
settings-find-search-sources =
    .words = 端点 订阅源 配置 来源
settings-find-source-lists =
    .words = 仓库 端点 签名 jackett prowlarr 来源列表
settings-find-share-tailscale =
    .words = 手机 android tailnet tailscale 远程 主机 共享
settings-find-stream =
    .words = 串流 播放 投屏 剧集 手机 文件
settings-find-devices =
    .words = 信任 关闭 屏蔽 设备 tailscale
settings-find-paired =
    .words = 配对 已配对 取消配对 手机 设备 移除 代码
settings-find-back-up =
    .words = 导出 备份 文件 json
settings-find-restore =
    .words = 导入 恢复 文件 json
settings-find-image-cache =
    .words = 海报 清除 图片 磁盘 缓存
settings-find-files =
    .words = 数据库 数据 配置 缓存 文件夹 路径
settings-find-help-folders =
    .words = 帮助 文件夹 结构 命名 剧集 季 电影 文件
settings-find-help-else =
    .words = 帮助 设置 新手引导 向导 报告 bug 问题 反馈
settings-find-version =
    .words = 版本 build 更新内容 更新日志
settings-find-setup =
    .words = 首次运行 向导 新手引导 重新设置
settings-find-updates =
    .words = 稳定版 nightly 通道 检查 更新
settings-find-developer-options =
    .words = 调试 计时 开发者
settings-find-ratings =
    .words = imdb 评分 致谢
settings-find-tmdb =
    .words = tmdb themoviedb 致谢 电影 剧场版 影片
settings-find-usage =
    .words = 使用日志 遥测 分析 统计 发送 导出
settings-find-licenses =
    .words = 开源 许可证 gpl 法律
settings-find-privacy-policy =
    .words = 隐私政策 法律 隐私
settings-find-supporters =
    .words = 支持 捐赠 patreon ko-fi kofi 赞助 discord
settings-find-time-format =
    .words = 时钟 时间 12小时 24小时 小时 格式 am pm
settings-find-date-format =
    .words = 日期 日历 yyyy mm dd 格式
settings-find-update-after-watching =
    .words = 自动 标记 更新 进度 追踪 已看
settings-find-open-menu-on-add =
    .words = 追踪 菜单 添加 媒体库 提示
settings-find-show-airing-time =
    .words = 下一集 播出 倒计时 时间表 时间
settings-find-show-recommended =
    .words = 为你推荐 发现 首页 隐藏 显示

## SettingsDownloadsTab

settings-downloads-title = 下载
settings-downloads-torrent-trying = 正在尝试 { $client }。
settings-downloads-torrent-answered = 已连接到 { $client } { $version }。
settings-downloads-torrent-failed = { $client } 没有连接。请检查上方的地址和密码，然后重新测试。
settings-downloads-torrent-untried = 尚未尝试。
settings-downloads-password-saved = 这里已为此客户端保存了密码。
settings-downloads-password-anirss = 正在使用搜索助手保存的密码；在这里保存一个就不再依赖它。
settings-downloads-password-none = 没有保存密码。对这台机器免登录的客户端不需要密码。
settings-downloads-torrent-title = 种子客户端
settings-downloads-which-client = 使用哪个客户端
settings-downloads-pick-for-me = 自动
settings-downloads-my-own = 我自己的
settings-downloads-built-in = 内置
settings-downloads-add-client = 添加
settings-downloads-name = 名称
settings-downloads-name-placeholder = 以地址命名
settings-downloads-address = 地址
settings-downloads-username = 用户名
settings-downloads-password = 密码
settings-downloads-secret-saved = 已保存
settings-downloads-secret-unset = 未设置
settings-downloads-save-to = 保存到
settings-downloads-save-to-client = qBittorrent 自己的文件夹
settings-downloads-save-to-reset = 重置
settings-downloads-save-to-pick = 下载保存到
settings-downloads-connection = 连接
settings-downloads-details = 详情
settings-downloads-details-torrent = { $client } 返回的错误。
settings-downloads-test-trying = 正在尝试
settings-downloads-test-save = 保存并测试
settings-downloads-test = 测试
settings-downloads-roll-title = 滚动下载
settings-downloads-roll-big = 长篇番剧自动开启
settings-downloads-roll-ahead = 预留集数
settings-downloads-unit-episodes = 集
settings-downloads-roll-over = 超过此集数时滚动下载
settings-downloads-roll-watched = 已看剧集
settings-downloads-roll-delete = 删除已看剧集
settings-downloads-keep-behind = 保留的已看集数
settings-downloads-seeding-title = 做种
settings-downloads-seeding-rooms = 一起看房间
settings-downloads-disk-title = 磁盘空间
settings-downloads-watched-on-disk = 磁盘上的已看剧集
settings-downloads-watched-none = 无
settings-downloads-subscriptions-title = 订阅和搜索
settings-downloads-last-search = 保留上次搜索
settings-downloads-prune = 取消订阅已完结番剧
settings-downloads-magnet = 磁力链接
settings-downloads-magnet-anibeam = 由 Anibeam 打开
settings-downloads-magnet-other = 由其他应用打开
settings-downloads-magnet-none = 没有应用打开
settings-downloads-magnet-use = 用 Anibeam 打开
settings-downloads-unsaved = 有未保存的更改
settings-downloads-discard = 放弃

## SettingsDeveloperTab

settings-developer-title = 开发者
settings-developer-ms = { $ms } ms
settings-developer-mb = { $mb } MB
settings-developer-seconds = { $seconds } 秒
settings-developer-switches = 开关
settings-developer-load-images = 加载图片
settings-developer-overlay = 页面加载浮层
settings-developer-hitboxes = 点击区域叠层 (F3, G)
settings-developer-read-cache = 保留媒体库读取结果
settings-developer-poster-pool = 在后台预热海报
settings-developer-options = 开发者选项
settings-developer-memory = 内存
settings-developer-memory-unknown = 此系统不提供应用的内存用量。
settings-developer-in-use = 使用中
settings-developer-peak = 峰值
settings-developer-heap = 堆
settings-developer-files-mapped = 映射文件
settings-developer-threads = 线程
settings-developer-give-back = 释放内存
settings-developer-released = { $before } 到 { $after }
settings-developer-free-now = 立即释放
settings-developer-images-total = 启动以来的图片
settings-developer-images-total-line = 解码 { $decodes } 次，{ $pixels } 像素，来自磁盘上的 { $disk }，{ $ms } ms
settings-developer-loads = 页面加载
settings-developer-touring = 正在计时，{ $at } / { $steps }
settings-developer-tour = 为每个页面计时
settings-developer-copy-report = 复制报告
settings-developer-col-page = 页面
settings-developer-col-built = 构建
settings-developer-col-painted = 绘制
settings-developer-col-settled = 完成
settings-developer-col-calls = 调用，数据
settings-developer-col-decodes = 解码，用时，像素
settings-developer-col-items = 元素
settings-developer-col-offscreen = 视野外的图片
settings-developer-col-memory = 内存
settings-developer-load-no-images = { $page }，无图片
settings-developer-offscreen-of = { $offscreen } / { $total }
settings-developer-loads-empty = 打开任意页面，它就会显示在这里。
settings-developer-load-images-off = { $page }，图片已关闭
settings-developer-load-frames = 加载期间绘制了 { $frames } 帧，最长帧间隔 { $gap }。
settings-developer-load-frames-timed-out = 加载期间绘制了 { $frames } 帧，最长帧间隔 { $gap }。等待图片 15 秒后超时。
settings-developer-built = 构建
settings-developer-settled = 完成
settings-developer-core-data = 来自核心的数据
settings-developer-pixels = 已解码像素
settings-developer-page-items = 页面上的元素
settings-developer-cached-images = 已在内存中的图片
settings-developer-calls = 核心调用，最慢在前
settings-developer-call-cached = { $name }  { $ms } ms  { $size }  已缓存
settings-developer-call = { $name }  { $ms } ms  { $size }  核心 { $core }，到 QML { $qml }
settings-developer-decodes = 最慢的解码
settings-developer-decodes-line = 图片线程上依次解码 { $count } 次，从第一次到最后一次共 { $span }；请求 { $requests } 次，{ $cached } 次已解码，{ $blocked } 次被阻塞
settings-developer-decode = { $ms } ms  { $srcW }x{ $srcH } 到 { $w }x{ $h }  { $size }
settings-developer-decodes-none = 没有解码：所有图片都已在内存中。
settings-developer-images-were-off = 图片已关闭。
settings-developer-scene = 页面的构成
settings-developer-scene-line = { $items } 个元素，{ $offscreen } 个在窗口外；{ $texts } 个文本，{ $shapes } 个形状，{ $icons } 个图标；{ $images } 张图片，其中 { $imagesOffscreen } 张在窗口外，占用 { $size }
settings-developer-copy-load = 复制此次加载
settings-developer-tour-title = 每个页面，开启和关闭图片
settings-developer-col-built-on = 构建，开启图片
settings-developer-col-built-off = 构建，关闭图片
settings-developer-col-settled-on = 完成，开启
settings-developer-col-settled-off = 完成，关闭
settings-developer-col-decodes-time = 解码，用时
settings-developer-col-data = 数据
settings-developer-tour-peak = 计时期间内存峰值 { $size }
settings-developer-events = 事件
settings-developer-event-rate = { $kind } { $count }/分钟，{ $size }
settings-developer-events-filter = 按词语、类型或阶段筛选
settings-developer-event-plain = { $message }   （原文：{ $plain }）
settings-developer-copy-events = 复制事件

## SettingsKeysTab

settings-keys-title = 键盘
settings-keys-player = 播放器中
settings-keys-player-around = 在播放器中导航
settings-keys-around = 导航
settings-keys-anywhere = 任何地方

## KeyHelp

key-help-title = 键盘快捷键
key-help-group-playback = 播放
key-help-group-navigation = 导航
key-help-group-library = 媒体库
key-help-key-space = 空格 / K
key-help-key-left-right = ← / →
key-help-key-ctrl-right = Ctrl+→
key-help-key-backspace = Backspace
key-help-key-up-down = ↑ / ↓
key-help-key-hold = 按住画面
key-help-key-page = Page Up / Page Down
key-help-key-home-end = Home / End
key-help-key-escape = Esc
key-help-key-alt-left = Alt+←
key-help-key-alt-right = Alt+→
key-help-key-shift-f10 = Shift+F10
key-help-key-ctrl-k = Ctrl+K
key-help-key-search = / 或 Ctrl+F
key-help-key-ctrl-f = Ctrl+F
key-help-key-ctrl-space = Ctrl+空格
key-help-key-shift-space = Shift+空格
key-help-key-ctrl-a = Ctrl+A
key-help-key-ctrl-l = Ctrl+L
key-help-key-ctrl-comma = Ctrl+,
key-help-key-ctrl-q = Ctrl+Q
key-help-play-pause = 播放或暂停
key-help-seek-5 = 快进快退 5 秒
key-help-seek-10 = 快进快退 10 秒
key-help-skip = 跳过片头或片尾，或跳 90 秒
key-help-frame-step = 后退或前进一帧
key-help-speed = 减速或加速，每次 0.25
key-help-normal-speed = 正常速度
key-help-volume = 音量增减 5
key-help-mute = 静音
key-help-subtitles-toggle = 开关字幕
key-help-subtitle-delay = 字幕延迟提前或延后 100 ms
key-help-audio-delay = 音频延迟提前或延后 100 ms
key-help-hold-speed = 按住时 2× 速度
key-help-screenshot = 截图保存到 Pictures
key-help-episode = 下一集或上一集
key-help-chapter = 上一章或下一章
key-help-start-end = 跳到开头或片尾
key-help-fullscreen = 全屏
key-help-escape-player = 关闭打开的内容、退出全屏或离开播放器
key-help-toggle-list = 显示或隐藏此列表
key-help-library-search = 媒体库和搜索
key-help-search-page = 搜索此页面
key-help-activity = 活动
key-help-settings = 设置
key-help-quit = 退出
key-help-forward = 前进
key-help-escape-app = 关闭打开的内容，或返回
key-help-context-menu = 右键菜单
key-help-pick-card = 选择卡片以批量操作
key-help-pick-range = 选择到这张为止的所有卡片
key-help-pick-all = 选择所有显示的卡片

## SettingsAboutTab

settings-about-title = 关于
settings-about-update-failed = 更新没有完成。请重试，或从发布页获取。
settings-about-update-ready = { $version } 已可安装。
settings-about-update-command = { $version } 已可更新。更新命令：{ $command }
settings-about-update-progress = { $headline }，{ $detail }
settings-about-update-source = { $version } 已可更新。这份副本由源码构建：请拉取并重新构建。
settings-about-update-elsewhere = { $version } 已可更新，但没有适用于这台电脑的安装包。
settings-about-version = 版本
settings-about-build = Anibeam { $build }
settings-about-whats-new = 更新内容
settings-about-install = 安装 { $version }
settings-about-setup = 设置向导
settings-about-run-setup = 重新运行设置
settings-about-updates = 更新
settings-about-stable = 稳定版
settings-about-nightly = Nightly
settings-about-check-now = 立即检查
settings-about-developer = 开发者选项
settings-about-credits = 致谢
settings-about-usage = 使用日志
settings-usage-keep = 保留本地使用日志
settings-usage-summary = { $days } 天，{ $events } 条记录
settings-usage-empty = 还没有记录
settings-usage-download = 下载
settings-usage-filter = 使用日志 (*.json)
settings-usage-send = 下载并发送
settings-usage-clear = 清除
settings-usage-clear-confirm = 要清除使用日志吗？
settings-usage-preview-title = 将要发送的内容
settings-usage-preview-send = 发送一次
settings-usage-saved = 已保存到 { $path }
settings-usage-sent = 使用日志已发送，谢谢。
settings-usage-send-failed = 无法发送使用日志：{ $error }
settings-usage-send-not-started = 无法开始发送。文件已保存到 { $path }
settings-usage-cleared = 使用日志已清除
settings-about-ratings = 评分
settings-about-ratings-helper = Information courtesy of IMDb (https://www.imdb.com). Used with permission.
settings-about-series-helper = AniList 和 TVmaze。剧集详情和图片来自 ani.zip，数据源自 AniDB 和 TheTVDB。跳过时间来自 AniSkip。
settings-about-logos-credit = 透明 Logo 由 fanart.tv 提供
settings-about-tmdb-credit = 本产品使用 TMDB API，但未获得 TMDB 的认可或认证。
settings-about-contribute = 参与贡献
settings-about-help-contribute = 参与项目贡献
settings-about-help-translate = 帮助翻译
settings-about-legal = 法律信息与致谢
settings-about-licenses = 开源许可证
settings-about-privacy-policy = 隐私政策
settings-about-link-website = 网站
settings-about-link-discord = Discord
settings-about-link-github = GitHub
settings-player-title = 播放器
settings-tracking-title = 观看追踪
settings-tracking-behavior = 行为
settings-tracking-update-after-watching = 观看后更新进度
settings-tracking-open-menu-on-add = 添加到媒体库时打开追踪菜单
settings-tracking-show-airing-time = 显示下一集播出时间
settings-connections-title = 连接
settings-connections-tailnet-details = Tailnet 地址与设备
settings-connections-open-advanced = 在“高级”中打开

## SettingsPluginsTab

settings-plugins-title = 插件
settings-plugins-empty = 未安装插件
settings-plugins-languages = 语言
settings-plugins-language-progress = { $total } 项中已翻译 { $done } 项
settings-plugins-language-changes =
    { $count ->
       *[other] 已修改 { $count } 个词语
    }
settings-plugins-language-problems =
    { $count ->
       *[other] 文件中有 { $count } 处错误
    }
settings-plugins-open-folder = 打开语言文件夹
settings-browse-title = 浏览
settings-browse-discovery = 发现
settings-browse-show-recommended = 显示“为你推荐”
settings-browse-airing = 正在播出
settings-appearance-datetime = 日期与时间
settings-appearance-time-format = 时间格式
settings-appearance-date-format = 日期格式
settings-appearance-format-system = 跟随系统
settings-appearance-time-24h = 24 小时制
settings-appearance-time-12h = 12 小时制
settings-storage-title = 数据与存储
settings-security-title = 安全与隐私
settings-advanced-title = 高级
settings-advanced-tailnet = Tailnet
settings-supporters-title = 支持者
settings-supporters-ways = 支持 Anibeam
settings-supporters-coming-soon = 即将推出
settings-supporters-contact = 社区
settings-supporters-join-discord = 加入 Discord

## SettingsPlaybackTab

settings-playback-title = 播放
settings-playback-skip-intros = 跳过片头
settings-playback-skip-intros-tip = 知道片头曲位置时会自动越过。点“撤销”按钮可以退回去。
settings-playback-skip-outros = 跳过片尾
settings-playback-skip-outros-tip = 知道片尾曲和演职员表位置时会自动越过。点“撤销”按钮可以退回去。
settings-playback-name-next = 显示下一集标题
settings-playback-name-next-tip = 关闭后，接近结尾时出现的下一集按钮只显示集数，避免剧透。
settings-playback-crop-bars = 裁剪黑边
settings-playback-crop-bars-tip = 去掉视频自带的黑边，让画面占满更多屏幕。真正的画面一点也不会少。
settings-playback-languages = 语言
settings-playback-subtitle-languages = 字幕语言
settings-playback-subtitle-languages-tip = 每集开始时，按你的列表顺序选用文件里第一个可用的字幕。
settings-playback-audio-languages = 音频语言
settings-playback-audio-languages-tip = 每集开始时，按你的列表顺序选用文件里第一个可用的语音。
settings-playback-language-more = 更多
settings-playback-language-up = 上移 { $language }
settings-playback-language-remove = 移除 { $language }
settings-playback-language-files = { $count } 个文件：{ $spellings }
settings-playback-scan = 扫描媒体库
settings-playback-scan-tip = 读取你的视频文件里有哪些字幕和音频语言，方便你挑选。不会改动任何文件。
settings-playback-scan-stop = 停止扫描
settings-playback-discord = 在 Discord 上显示你在看什么
settings-playback-discord-check-failed = Anibeam 刚才无法检查 Discord，请稍后再试。
settings-playback-discord-unavailable = 此版本没有 Discord 应用。
settings-playback-discord-connected = 已连接 Discord
settings-playback-discord-not-connected = 未连接
settings-playback-discord-no-discord = 未找到 Discord
settings-playback-discord-refused = Discord 拒绝了：{ $reason }
discord-ask-wants = { $name } 想加入你
discord-ask-start-room = 创建房间
discord-ask-let-in = 让对方加入
discord-ask-no = 不
settings-playback-discord-blocked = 在 Discord 上已屏蔽
room-panel-discord = 在 Discord 上
room-panel-discord-open = 公开
room-panel-discord-invite = 仅限邀请
room-panel-control = 谁可以控制播放
room-panel-control-everyone = 所有人
room-panel-control-host = 仅房主
room-panel-control-about = 设置谁能控制整个房间的播放、暂停和跳转
room-panel-control-about-episode = 无论怎么选，都只有房主能决定房间看哪一集
settings-playback-advanced = 高级
settings-playback-my-mpv = 使用我的 mpv 设置
settings-playback-no-mpv-conf = 没有找到 mpv 设置文件。把选项写入 mpv.conf 后再开启此项。

## SliderRow

slider-row-spoken-unit = { $name }，单位：{ $unit }
slider-row-readout = { $value } { $unit }

## SettingsAccountsTab

settings-accounts-title = 账号
settings-accounts-syncing = 正在同步列表
settings-accounts-synced = 列表已同步
settings-accounts-lists = 你的动漫列表
settings-accounts-progress = 进度
settings-accounts-main-list = 主列表
settings-accounts-local-lists = 这台电脑上的列表
settings-accounts-local-lists-helper = 有 { $count } 部番剧的状态或评分只在这里。
settings-accounts-nothing-to-move = 没有需要移动的内容
settings-accounts-sync-now = 立即同步
settings-accounts-move-on-hold = 移到“搁置”
settings-accounts-after-line = 没有播放任何一集的天数
settings-accounts-days-unit = 天

## SettingsAccountsTab: the phone app

settings-phone-online = 在线
settings-phone-offline = 离线
settings-phone-untrusted = 无权访问这台电脑
settings-phone-stream = 串流剧集
settings-phone-host-service = 主机服务
settings-tailnet-home-network = 在家庭网络共享
settings-phone-not-running = 未运行
settings-phone-running = 运行中
settings-phone-copy-command = 复制命令
settings-phone-command-copied = 已复制命令
settings-phone-nobody = 无权访问：Tailscale 没有报告此设备的用户
settings-phone-people = 用户
settings-phone-own-profile = 这台电脑的资料
settings-phone-person-own-devices =
    { $count ->
        [0] 这台电脑
       *[other] 这台电脑和 { $count } 台设备
    }
settings-phone-person-devices = { $count } 台设备
settings-phone-devices = 你 tailnet 上的设备
settings-phone-address-copied = 已复制地址

## SettingsConnectionsTab: host

settings-host-title = 主机
settings-computers-title = 电脑
settings-computers-intro = 这台电脑读取其资料库的、运行 Anibeam 的其他电脑。按其主机设置中显示的地址添加。
settings-computers-address = 地址，例如 desk:8790
settings-computers-add = 添加
settings-computers-none = 尚未添加电脑。
settings-computers-test = 测试
settings-computers-testing = 正在测试…
settings-computers-pair = 配对
settings-computers-forget = 移除
settings-computers-forget-question = 停止读取 { $name }？
settings-computers-state-unread = 尚未读取
settings-computers-state-online = 在线 · { $series } 部剧集 · { $episodes } 集
settings-computers-state-offline = 无法连接
settings-computers-state-pair-first = 配对后才能读取
settings-computers-paired = 已配对
settings-computers-unpaired = 配对后才能发送和编辑
settings-computers-test-serving = { $name } 与这台电脑共享 { $series } 部剧集、{ $episodes } 集。
settings-computers-test-not-sharing = { $name } 有响应，但未共享其资料库：{ $reason }
settings-computers-test-needs-pairing = 那台电脑配对后才会响应。请先配对。
settings-computers-test-refused = 那台电脑拒绝了：{ $reason }
settings-computers-test-unreachable = 无法连接：{ $reason }
settings-computers-test-not-anibeam = 那不是 Anibeam：{ $reason }
settings-computers-pair-title = 与 { $host } 配对
settings-computers-pair-code = 确认 { $host } 显示的是这个代码，然后在两台电脑上都选择“信任”。
settings-computers-pair-trust = 信任
settings-computers-pair-waiting = 正在等待 { $host } 信任这台电脑…
settings-computers-pair-done = 已与 { $host } 配对。
settings-computers-pair-declined = 另一台电脑未信任此次配对。
settings-computers-pair-failed = 无法与那台电脑配对：{ $reason }
settings-computers-default = 默认显示
settings-computers-default-line = 打开 Anibeam 时资料库和主页显示的资料库。
library-picker-button = 显示资料库
library-picker-title = 显示的资料库
library-picker-here = 这台电脑
library-picker-away = 无法连接，显示上次的内容
library-picker-fallback = 因无法读取其他媒体库而显示
settings-host-switch = 为其他设备托管媒体库
settings-host-starting = 正在启动
settings-host-stopping = 正在停止
settings-host-failed = 无法启动：{ $reason }
settings-host-stop-failed = 无法停止：{ $reason }
settings-host-failed-unknown = 未知错误
settings-host-on-while-open = 仅在 Anibeam 打开时托管
settings-host-running = 运行中，注销和重启后仍保持运行
settings-host-running-session = 仅在登录期间运行
settings-host-reach = 可观看的设备
settings-host-reach-none = 你的 tailnet 上还没有其他设备

## SettingsAboutTab: the questions people ask most

settings-about-help = 帮助
settings-help-folders = 文件夹应该怎么组织？
settings-help-more = 还有其他问题？
settings-help-report = 反馈问题

## SettingsPlaybackTab: subtitles

settings-subtitles-title = 字幕
settings-subtitles-reset-done = 字幕样式已恢复默认
settings-subtitles-size = 大小
settings-subtitles-position = 位置
settings-subtitles-top = 顶部
settings-subtitles-middle = 中部
settings-subtitles-bottom = 底部
settings-subtitles-styled = 特效字幕
settings-subtitles-styled-tip = 有些字幕自带字体、颜色和大小。选择保留多少原有样式。
settings-subtitles-as-made = 保持原样
settings-subtitles-as-made-tip = 完全按作者制作的样子显示。你上面的设置都不会生效。
settings-subtitles-size-only = 我的大小
settings-subtitles-size-only-tip = 保留作者的字体和颜色，但按你的大小和位置显示。
settings-subtitles-mine = 我的样式
settings-subtitles-mine-tip = 对话使用你的字体、颜色和大小。画面上的标牌和文字保持原样。
settings-subtitles-font = 字体
settings-subtitles-font-default = 默认
settings-subtitles-font-search = 搜索字体
settings-subtitles-bold = 粗体
settings-subtitles-text-colour = 文字颜色
settings-subtitles-outline = 描边
settings-subtitles-outline-colour = 描边颜色
settings-subtitles-shadow = 阴影
settings-subtitles-box = 背景框
settings-subtitles-start-over = 重置字幕样式
settings-subtitles-reset = 重置
privacy-hidden-name = 已隐藏

## SettingsAboutTab: storage and backup

settings-data-backed-up = 已备份到 { $path }
settings-data-restore-finished = 恢复完成
settings-data-images-removed = 已移除 { $count } 张图片
settings-data-summary = { $parts }。
settings-data-summary-folders = 添加了 { $count } 个文件夹
settings-data-summary-series = 创建了 { $count } 部番剧
settings-data-summary-matches = 应用了 { $count } 个匹配
settings-data-summary-views = 合并了 { $views } 次观看和 { $episodes } 集看完的剧集
settings-data-summary-resume-points = 合并了 { $count } 个续播位置
settings-data-summary-accounts = 导入了 { $count } 个列表账号
settings-data-summary-fixes = 已对 { $count } 个文件应用保存的修正。
settings-data-summary-unavailable = 有 { $count } 个文件夹在这台电脑上找不到。
settings-data-summary-left-out = 未包含：{ $fields }。
settings-data-backup = 备份
settings-data-back-up-library = 备份媒体库
settings-data-last-written = 上次写入 { $path }
settings-data-open-folder = 打开文件夹
settings-data-private = 包含登录信息，以明文保存
settings-data-restore-from = 从备份恢复
settings-data-image-cache = 图片缓存
settings-data-cache-unmeasured = 无法统计图片缓存
settings-data-cache-size = { $count } 张图片，共 { $size }
settings-data-cache-empty = 没有缓存图片
settings-data-remove-images = 移除 { $count } 张图片？
settings-data-files = Anibeam 的文件位置
settings-data-files-database = 媒体库数据库
settings-data-files-data = 数据
settings-data-files-settings = 设置
settings-data-files-cache = 缓存
settings-data-backup-filter = Anibeam 备份 (*.json)
settings-data-all-files-filter = 所有文件 (*)
settings-data-backing-up = 正在备份
settings-data-restoring = 正在恢复

## SettingsLibraryTab

settings-library-title = 媒体库
settings-library-not-scanned = 尚未扫描
settings-library-scan-nothing-changed = 没有变化
settings-library-scan-added = 新增 { $count }
settings-library-scan-changed = 变化 { $count }
settings-library-scan-removed = 移除 { $count }
settings-library-scan-in-folder = { $folder }：{ $what }
settings-library-tried-first = 第一个尝试
settings-library-tried-second = 第二个尝试
settings-library-tried-third = 第三个尝试
settings-library-tried-fourth = 第四个尝试
settings-library-tried-nth = 第 { $number } 个尝试
settings-library-folders = 文件夹
settings-library-rescan-started = 已开始重新扫描
settings-library-load-failed = 无法读取你的文件夹
settings-library-scanned = 扫描于{ $when }
settings-library-add-a-folder = 添加文件夹
settings-library-scan-all = 全部扫描
settings-library-scan-started = 已开始扫描
settings-library-matching = 匹配
settings-library-try-first = 优先
settings-library-check-matches = 检查匹配
settings-library-show-hidden = 显示隐藏的番剧
settings-library-hidden-from-airing = 从“正在播出”中隐藏
settings-library-hidden-from-airing-empty = 还没有
settings-library-show-again = 重新显示
settings-hidden-airing-filter = 筛选标题
settings-hidden-airing-ended = 已从列表中移除 { $count } 部已停播的番剧
settings-library-calendar-feed = 日历中的播出时间
settings-library-calendar-file = 日历文件
settings-library-path-copied = 已复制路径
settings-library-open-folder = 打开文件夹
settings-library-notifications = 通知
settings-library-shows = 番剧
settings-library-notify-new = 有新剧集时通知我
settings-library-folder-added = 已添加文件夹，正在扫描

## SettingsAppearanceTab

settings-appearance-language = 语言
settings-appearance-title-language = 标题显示为
settings-appearance-series-logos = 用 Logo 代替标题
settings-appearance-logo-language = Logo 语言
settings-appearance-logo-language-titles = 跟随标题
settings-appearance-logo-language-english = 英语
settings-appearance-logo-language-japanese = 日语
settings-appearance-fanart-key = fanart.tv 密钥
settings-appearance-fanart-key-placeholder = 个人密钥
settings-appearance-fanart-key-saved = 密钥已保存
settings-appearance-fanart-key-removed = 密钥已移除
settings-appearance-title-language-english = 英语
settings-appearance-language-system = 跟随系统（{ $language }）
settings-appearance-text-smaller = 较小
settings-appearance-text-normal = 标准
settings-appearance-text-large = 大
settings-appearance-text-larger = 更大
settings-appearance-text-largest = 最大
settings-appearance-title = 外观
settings-appearance-mode = 模式
settings-appearance-mode-dark = 深色
settings-appearance-mode-light = 浅色
settings-appearance-mode-system = 跟随系统
settings-appearance-theme-desktop = 桌面
settings-appearance-theme = 主题
settings-theme-create = 创建自己的
settings-theme-edit = 编辑主题
settings-theme-name = 名称
settings-theme-default-name = 我的主题
settings-theme-background = 背景
settings-theme-accent = 强调色
settings-theme-more = 更多颜色
settings-theme-surface = 面板
settings-theme-raised = 上层面板
settings-theme-lines = 线条
settings-theme-text = 文字
settings-theme-text-dim = 弱化文字
settings-theme-red = 红色
settings-theme-orange = 橙色
settings-theme-yellow = 黄色
settings-theme-green = 绿色
settings-theme-teal = 蓝绿色
settings-theme-blue = 蓝色
settings-theme-purple = 紫色
settings-theme-hue = 色相
settings-theme-shade = 明暗与饱和度
settings-theme-hex = 颜色代码
settings-theme-delete-ask = 删除“{ $name }”？
settings-theme-taken-light = “{ $name }”已有浅色版本
settings-theme-taken-dark = “{ $name }”已有深色版本
settings-theme-save-failed = 无法保存主题
settings-appearance-app-icon = 应用图标
settings-appearance-icon-default = 默认
settings-appearance-icon-default-name = 默认应用图标
settings-appearance-icon-dark = 深色
settings-appearance-icon-dark-name = 深色应用图标
settings-appearance-size-motion = 大小和动效
settings-appearance-text-size = 文字大小
settings-appearance-density = 密度
settings-appearance-density-compact = 紧凑
settings-appearance-density-normal = 标准
settings-appearance-density-comfortable = 宽松
settings-appearance-poster-size = 海报大小
settings-appearance-poster-small = 小
settings-appearance-poster-medium = 中
settings-appearance-poster-large = 大
settings-appearance-grid-display = 标题
settings-appearance-grid-compact = 海报内
settings-appearance-grid-comfortable = 海报下方
settings-appearance-out-now = “正在播出”中“已播出”的样式
settings-appearance-out-now-cards = 卡片
settings-appearance-out-now-list = 列表
settings-appearance-out-now-grid = “已播出”网格大小
settings-appearance-grid = { $columns } × { $rows }
settings-appearance-motion = 动效
settings-appearance-motion-full = 完整
settings-appearance-motion-reduced = 减弱

## FeedPage

feed-title = 动态
feed-aired = { $episode }，{ $when }播出
feed-downloaded = 文件下载于{ $when }
feed-section-this-week = 本周
feed-section-earlier = 更早
feed-latest-out = 最新一集{ $when }播出
feed-section-coming-soon = 即将播出
feed-this-week-count = 本周 { $count } 集
feed-section-everything-else = 其他
feed-out-this-week = 本周播出 { $count } 集
feed-nothing-scheduled = 还没有排期。
feed-next = 下一集：《{ $title }》，{ $countdown }后
feed-nothing-new = 本周没有新内容。
feed-new-this-week = 本周有 { $count } 集新剧集。
feed-sort-recent = 最近发布
feed-sort-upcoming = 即将播出
feed-failed-title = 动态没有加载
feed-empty-title = 这里还没有内容
feed-add-folder = 添加文件夹
feed-airing-now = 正在播出

## RecommendedPage

recommended-title = 为你推荐
recommended-ranked-minutes = { $minutes } 分钟前排序
recommended-ranked-hours = { $hours } 小时前排序
recommended-ranked-days = { $days } 天前排序
recommended-scope-name = 推荐范围
recommended-scope-all = 全部
recommended-scope-library = 媒体库内
recommended-scope-list = 列表内
recommended-ranking = 正在排序
recommended-rank-again = 重新排序
recommended-no-scores-title = 先给几部番剧评分
recommended-no-list-title = 还没有可学习的内容
recommended-never-fitted-title = 正在为你的番剧排序
recommended-nothing-left-title = 这里没有更多了

## MoveListsSheet

move-lists-moving = 正在把 { $count } 部番剧移到 { $site }
move-lists-score = 评分 { $score }
move-lists-title = 把你的列表移到 { $site }
move-lists-head-show = 番剧
move-lists-head-here = 这台电脑上
move-lists-head-tracker = { $site } 当前
move-lists-nothing = 无
move-lists-not-on-list = 不在你的列表中
move-lists-not-now = 以后再说
move-lists-move = 移动 { $count } 部番剧

## StatsPage

stats-title = 统计
stats-month-jan = 1月
stats-month-feb = 2月
stats-month-mar = 3月
stats-month-apr = 4月
stats-month-may = 5月
stats-month-jun = 6月
stats-month-jul = 7月
stats-month-aug = 8月
stats-month-sep = 9月
stats-month-oct = 10月
stats-month-nov = 11月
stats-month-dec = 12月
stats-nothing-yet = 还没有
stats-ranked-episodes = { $count } 集
stats-empty-title = 还没有观看记录
stats-open-library = 媒体库
stats-hours-watched = 观看小时数
stats-episodes-label = 集
stats-series-finished = 部番剧看完
stats-none = 无
stats-busiest-month = 最忙的月份
stats-by-month = 按月
stats-month-hours = { $hours } 小时
stats-top-genres = 最常看的类型
stats-top-studios = 最常看的制作公司
stats-seasons-watched = 看过的季度
stats-most-watched = 看得最多
stats-recap-title = 我的年度动漫
stats-recap-hours = 小时
stats-recap-episodes = 集
stats-recap-top-genre = 最爱类型
stats-save-image = 保存为图片
stats-save-dialog-title = 保存年度回顾
stats-save-filter-png = PNG 图片 (*.png)
stats-recap-saved = 年度回顾已保存
stats-recap-save-failed = 无法保存年度回顾
stats-score-distribution = 评分分布
stats-average-score = 平均分 { $score }

## TrackerRow

tracker-row-connected = 已以 { $user } 连接，{ $when }同步
tracker-row-unknown-user = ?
tracker-row-never = 从未
tracker-row-waiting = 正在等待你在浏览器中批准
tracker-row-not-connected = 未连接
tracker-row-link = 连接
tracker-row-open-again = 重新打开
tracker-row-open-again-tip = 重新打开登录页面
tracker-row-disconnect = 断开连接
tracker-row-disconnect-question = 断开 { $name }？你的登录信息会被移除。
tracker-row-secret-saved = 已为此应用保存客户端密钥。
tracker-row-remove-secret = 移除
tracker-row-secret-removed = 已移除客户端密钥
tracker-row-add-secret = 添加客户端密钥
tracker-row-secret-placeholder = 客户端密钥
tracker-row-save-connect = 保存并连接

## RemoveSheet

remove-unsubscribe-delete = 取消订阅并删除
remove-unsubscribe-torrents = 取消订阅并移除种子
remove-unsubscribe = 取消订阅
remove-delete-files = 移除并删除文件
remove-torrents = 移除种子
remove-also-torrents = 同时移除它的 { $count } 个种子
remove-also-torrents-keep-files = 同时移除它的 { $count } 个种子并保留文件
remove-also-trash = 同时将{ $where }移到回收站
remove-files-default-where = 种子下载的内容

## NotesSheet

notes-title = 笔记
notes-placeholder = 看到哪里、谁推荐的、该下哪个资源
notes-over-limit = 超出限制 { $count } 个字符

## RecommendationCard

recommendation-card-available = 可获取
recommendation-card-open-library = 在媒体库中打开《{ $title }》
recommendation-card-open-anilist = 在 AniList 上打开《{ $title }》

## SearchField

search-field-placeholder = 搜索标题或文件夹
search-field-hint = / 或 Ctrl+K
search-field-clear = 清除搜索

## RecommendedHover

recommended-hover-anilist-score = AniList { $score }
recommended-hover-forecast = { $percent }%
recommended-hover-hidden-tags = 符合 { $count } 个你喜欢的隐藏标签
recommended-hover-because = 因为你看过

## PersonCard

person-card-unknown = 未知
person-card-role-main = 主角
person-card-role-supporting = 配角
person-card-role-background = 龙套
person-card-the-character = 该角色
person-card-open = 在 AniList 上打开 { $name }

## StatusDot

status-dot-on-list = 在你的列表中：{ $status }

## TrackerNudge

tracker-nudge-title = 观看时在你的动漫列表中标记剧集
tracker-nudge-connect-anilist = 连接 AniList
tracker-nudge-connect-mal = 连接 MyAnimeList
tracker-nudge-not-now = 以后再说

## RecommendedCard

recommended-card-spoken = 《{ $title }》，契合度百分之 { $percent }
recommended-card-forecast = { $percent }%
recommended-card-in-library = 已在库中

## InlineConfirm

inline-confirm-keep = 保留

## Tokens

tokens-cube-watched-tracked = 已看，已在线追踪
    .inline = 已看，已在线追踪
tokens-cube-watched-here = 在这里看过，尚未追踪
    .inline = 在这里看过，尚未追踪
tokens-cube-on-disk = 已在磁盘上
    .inline = 已在磁盘上
tokens-cube-downloading = 下载中
    .inline = 下载中
tokens-cube-missing = 缺失
    .inline = 缺失
tokens-cube-error = 错误
    .inline = 错误
tokens-cube-not-downloaded = 未下载
    .inline = 未下载
tokens-cube-not-aired = 尚未播出
    .inline = 尚未播出
tokens-cube-available = 可获取
    .inline = 可获取
tokens-cube-picked = 已选择获取
    .inline = 已选择获取
tokens-cube-already-on-disk = 已在磁盘上
    .inline = 已在磁盘上
tokens-cube-no-release = 没有资源
    .inline = 没有资源

## Card

card-not-interested = 不感兴趣
card-no-poster = 无海报
card-tag-new = 新
card-tag-downloading = 下载中
card-tag-hidden = 已隐藏
place-on-host = 在 { $device } 上
place-also-on-host = 也在 { $device } 上
place-on-hosts = 在 { $count } 台电脑上
place-also-on-hosts = 也在 { $count } 台电脑上
downloads-target = 下载到
downloads-target-here = 这台设备
frame-send-to-host = 发送到 { $device }
frame-sending-to-host = 正在发送到 { $device }
frame-sent-to-host = { $device } 已有你的进度
frame-sent-to-host-copied = { $device } 已有这一集和你的进度
send-to-host-title = 将 { $episode } 发送到 { $device }
send-to-host-progress = 你的进度
send-to-host-copy = 复制文件
send-to-host-send = 发送
card-watched-of = { $watched } / { $total }
card-watched-of-estimate = { $watched } / { $total }+
card-watched = 已看 { $watched } 集
card-files = { $count } 个文件
card-predicted = 预计 { $time }
card-countdown-days = { $days }天{ $hours }小时
card-countdown-hours = { $hours }小时{ $minutes }分
card-countdown-minutes = { $minutes }分钟
card-season-span = S{ $season } { $span }
card-episode-next = 下一集：第 { $number } 集

## PagePlaceholder

page-placeholder-coming-soon = 即将推出

## ErrorLine

error-line-hide-details = 隐藏详情
error-line-details = 详情
error-line-details-tip = 逐字显示出错内容，并可复制
error-line-copied = 已复制。

## Readouts (apps/desktop/src/format.rs): times, countdowns and lengths

fmt-just-now = 刚刚
fmt-now = 现在
fmt-ago = { $span }前
fmt-in = { $span }后
fmt-seconds-short = { $n }秒
fmt-minutes-short = { $n }分钟
fmt-hours-short = { $n }小时
fmt-days-short = { $n }天
fmt-months-short = { $n }个月
fmt-years-short = { $n }年
fmt-years-months-short = { $years }年{ $months }个月
fmt-countdown-days = { $d }天{ $h }小时{ $m }分
fmt-countdown-hours = { $h }小时{ $m }分
fmt-countdown-days-seconds = { $d }天{ $h }小时{ $m }分{ $s }秒
fmt-countdown-hours-seconds = { $h }小时{ $m }分{ $s }秒
fmt-countdown-minutes-seconds = { $m }分{ $s }秒
fmt-runtime-minutes = { $m } 分钟
fmt-runtime-hours = { $h } 小时
fmt-runtime-hours-minutes = { $h } 小时 { $m } 分钟
fmt-episode = 剧集
fmt-size-b = { $size } B
fmt-size-kb = { $size } KB
fmt-size-mb = { $size } MB
fmt-size-gb = { $size } GB
fmt-size-tb = { $size } TB
fmt-episode-span = 第 { $first } 至 { $through } 集

## apps/desktop/src/problem.rs: every call error in a person's words, what happened and what to do

problem-report = 请重试。如果一直出现，请从活动日志中反馈。
problem-try-later = 请稍后再试。
problem-torrent-unreachable = 种子客户端没有响应。
problem-torrent-unauthorized = 种子客户端拒绝了登录。
problem-torrent-not-running = 种子客户端没有运行。
problem-torrent-missing = 未安装种子客户端。
problem-torrent-failed = 种子客户端无法完成该操作。
problem-downloads-unreachable-next = 请确认它正在运行，并在设置的“下载”中检查地址是否正确。
problem-downloads-unauthorized-next = 请在设置的“下载”中检查用户名和密码。
problem-downloads-not-running-next = 请在设置的“下载”中启动它。
problem-downloads-missing-next = 打开设置的“下载”进行设置。
problem-trash = { -app-name } 无法把文件移到回收站。
problem-trash-next = 请确认这些文件属于你，且磁盘不是只读的。
problem-source-list = 该来源列表无法使用。
problem-source-list-next = 请在设置的“下载 > 来源列表”中检查它的地址。
problem-remote-unreachable = { $name } 没有响应。
problem-remote-unreachable-next = 该站点可能已宕机。请稍后再试，或换个来源搜索。
problem-remote-unauthorized = { $name } 拒绝了密钥。
problem-remote-unauthorized-next = 请在设置的“下载 > 来源列表”中更新它的密钥。
problem-remote-failed = { $name } 无法完成该操作。
problem-remote-failed-next = 请稍后再试，或换个来源搜索。
problem-provider-sign-in = { $name } 拒绝了 { -app-name } 的登录。
problem-provider-sign-in-next = 请在设置的“账号”中重新连接。
problem-provider-turned-away = { $name } 拒绝了 { -app-name } 的访问。
problem-provider-busy = { $name } 现在很忙。
problem-provider-busy-next = 请等一分钟后重试。
problem-provider-no-answer = { $name } 没有响应。
problem-provider-no-answer-next = 请检查网络连接后重试。
problem-provider-trouble = { $name } 现在出了点问题。
problem-provider-trouble-next = 请过几分钟再试。
problem-provider-rejected = { $name } 没有接受。
problem-not-found = { -app-name } 已找不到它。
problem-not-found-next = 它可能已被移除。请尝试重新加载页面。
problem-invalid-next = 请检查后重试。
problem-unavailable = 现在无法访问该文件夹。
problem-unavailable-next = 请接上它所在的磁盘，或在设置的“媒体库”中检查文件夹。
problem-not-connected = 未连接 { $tracker }。
problem-not-connected-next = 请在设置的“账号”中连接。
problem-io = { -app-name } 无法读写文件。
problem-io-next = 请确认磁盘有空间且文件夹属于你，然后重试。
problem-storage = { -app-name } 无法保存你的媒体库。
problem-storage-next = 请确认磁盘有空间，然后重试。
problem-keyring = 系统密码存储没有响应。
problem-keyring-next = 请解锁桌面的密钥环，然后重试。
problem-unsupported = { -app-name } 在这里暂时无法做到。
problem-version = 这份备份来自更新版本的 { -app-name }。
problem-version-next = 请在设置的“关于”中更新 { -app-name }，然后重新导入。
problem-internal = { -app-name } 内部出了问题。
problem-downloading-next = 下载完成后即可播放。
problem-refused-hidden = 这部番剧已隐藏。
problem-refused-hidden-next = 请先在它的页面上取消隐藏。
problem-refused-no-match = 这部番剧尚未匹配。
problem-refused-no-match-next = 请先在“番剧信息”中匹配。
problem-refused-not-newer = 你的列表进度已超过这一集。
problem-refused-extra = 这个文件是附加内容，不是剧集。
problem-refused-unmatched = 这个文件没有对应到任何剧集。
problem-refused-unmatched-next = 请在番剧页面的“修正”中处理。
problem-refused-on-disk = 这个文件只在这台电脑上。

## apps/desktop/src/library_view.rs: the library page's section titles and the one fact under each

library-view-airing = 播出中
library-view-no-date = 无日期
library-view-type-tv = TV
library-view-type-movies = 剧场版
library-view-type-extras = OVA、ONA 和特别篇
library-view-type-music = 音乐
library-view-type-unknown = 未知
library-view-no-genre = 未匹配
library-view-state-caught-up = 已追上
library-view-state-in-progress = 在看
library-view-state-not-started = 未开始
library-view-next-episode = 下一集 { $span }后
library-view-in-progress = { $count } 部在看
library-view-not-started = { $count } 部未开始
library-view-all-watched = 全部已看
library-view-on-disk = 磁盘上有 { $count } 集
library-view-dropped-on-disk = 磁盘上还有 { $count } 个文件

## apps/desktop/src/dbus/notify.rs: the desktop notification for a new episode

notify-episode-out = 《{ $title }》第 { $episode } 集已播出
notify-click-open = 点击在 { -app-name } 中打开
notify-click-get = 点击在 { -app-name } 中获取剧集
notify-get-episodes = 获取剧集

## apps/desktop/src/nowplaying.rs: the second line a media widget shows while an episode plays

now-playing-show-episode = { $show }，{ $episode }

## apps/desktop/src/dbus/inhibit.rs: why the screen stays on, as the desktop's power panel shows it

inhibit-reason = 正在播放剧集

## apps/desktop/src/bridge/door.rs: why a value a page sent cannot be used (an error's detail line)

door-not-a-choice = { $value } 不是有效的选项
door-tokens-op-empty = tokens 操作需要 tokens
door-not-a-refine-op = { $value } 不是有效的筛选操作
door-limit-too-low = 必须至少为 1，收到的是 { $limit }
door-not-a-torrent-action = { $value } 不是有效的种子操作

## apps/desktop/src/bridge/shell.rs: the first-run starter folder and the update notice

shell-starter-folder-failed = 无法创建 { $folder }：{ $error }
shell-update-gone = { -app-name } { $version } 已不再提供
privacy-show-content = 显示内容
privacy-blurred-content = 已隐藏内容，点击显示
settings-privacy-title = 隐私
settings-privacy-mode = 模糊个人信息
settings-find-privacy =
    .words = 隐私 主播模式 模糊 隐藏 个人信息 邮箱 姓名 tailscale 设备 ip mac 地址 路径 录屏
downloads-chip-client-private = 已连接
frame-about-episode = 关于剧集
frame-about-file = 关于文件
frame-about-film = 关于剧场版
about-episode-title = 标题
about-episode-file-name = 文件名
about-episode-folder = 文件夹
about-episode-size = 大小
about-episode-season = 季度
about-episode-no-season = 无
about-episode-episode = 剧集
about-episode-extra = 附加内容
about-episode-torrent = 种子
settings-privacy-off = 显示
settings-privacy-on = 模糊

## Watch together (#846)

onboarding-step-together = 一起看
onboarding-step-host = 主机
onboarding-title-together = 和朋友一起看
onboarding-title-host = 在其他设备上观看
onboarding-body-together = 在播放器中创建房间并分享房间代码。每个人播放自己的那份剧集，播放、暂停和跳转保持同步。
onboarding-ready-together = 一起看
onboarding-ready-host = 主机
onboarding-ready-host-on =
    { $count ->
        [0] 托管中，还没有其他设备
       *[other] { $count } 台设备可观看
    }
onboarding-ready-host-pill = 开启
tour-home-title = 首页
tour-home-body = 你的主界面。接着上次的位置继续观看，一眼看清你的媒体库。
tour-open-library-title = 打开媒体库
tour-open-library-body = 点击左侧栏的“媒体库”，浏览你文件夹中的所有内容。
tour-library-tools-title = 筛选与排序
tour-library-tools-body = 搜索媒体库，按观看状态筛选，或按标题、评分和最近动态排序。
tour-open-airing-title = 查看正在播出
tour-open-airing-body = 点击左侧栏的“播出”，查看本季的播出时间表。
tour-airing-title = 本季正在播出
tour-airing-body = 浏览正在播出的番剧和即将更新的剧集，选择要追更的番剧。
tour-open-downloads-title = 打开下载
tour-open-downloads-body = 点击左侧栏的“下载”，管理搜索与订阅。
tour-downloads-title = 下载
tour-downloads-body = 搜索你的来源，追更正在播出的番剧以自动下载，并查看当前传输任务。
tour-together-title = 一起看
tour-together-body = 随时和朋友创建或加入同步的“一起看”房间。
tour-open-settings-title = 打开设置
tour-open-settings-body = 点击左侧栏底部的“设置”，按你的习惯自定义 Anibeam。
tour-settings-appearance-title = 外观
tour-settings-appearance-body = 选择主题、深色或浅色模式、界面密度和语言。
tour-settings-library-title = 媒体库文件夹
tour-settings-library-body = 添加或移除动漫文件夹，管理媒体库的扫描方式。
tour-settings-tracking-title = 观看追踪
tour-settings-tracking-body = 连接 AniList 或 MyAnimeList，自动同步已看剧集。
tour-settings-plugins-title = 插件
tour-settings-plugins-body = 随时用可选插件扩展 Anibeam。现在你可以开始探索了。
tour-click-hint = 点击高亮按钮（或按“下一步”）
tour-skip = 跳过导览
tour-next = 下一步
tour-done = 知道了
settings-about-tour = 功能导览
settings-about-run-tour = 开始导览
onboarding-together-you = 你
onboarding-together-code = 房间代码
onboarding-together-episode = 你的番剧，第 3 集
onboarding-together-friend-1 = Sam
onboarding-together-friend-2 = Robin
onboarding-together-name = 你在房间中的名字
onboarding-together-in-sync = 已同步
onboarding-host-this-computer = 这台电脑
onboarding-host-sharing = 正通过 Tailscale 共享
onboarding-host-sample-phone = 手机
onboarding-host-sample-laptop = 笔记本电脑
onboarding-host-get-tailscale = 获取 Tailscale
rail-room = 一起看（Ctrl+J）
rail-room-in = 正在一起看房间中（Ctrl+J）
rail-join-room = 加入房间
rail-in-room = 在房间中
rail-support = 支持 Anibeam
rail-support-github-sponsors = GitHub Sponsors
rail-support-kofi = Ko-fi
rail-support-patreon = Patreon
player-chrome-watch-together = 一起看
player-chrome-room = 房间，{ $count ->
   *[other] { $count } 人
}
player-chrome-back = 返回
player-chrome-previous = 上一集
player-chrome-no-previous = 没有上一集
player-chrome-no-next = 没有下一集
player-chrome-play = 播放
player-chrome-pause = 暂停
player-chrome-next = 下一集
player-chrome-mute = 静音
player-chrome-unmute = 取消静音
player-chrome-more = 更多
room-name-empty = 输入房间里其他人会看到的名字。
room-name-bad = 这个名字不可用。请使用 1 到 32 个字符。
room-error-not-found = 没有使用该代码的房间。请向发送者核对，房间可能已关闭。
room-error-full = 该房间已满。每个房间最多 10 人。
room-error-unreachable = 无法连接房间服务器。请检查网络连接后重试。
room-error-refused = 房间服务器拒绝了请求。请过一分钟再试。
room-error-proto = 该房间使用更新版本的一起看。请更新 { -app-name } 后再加入。
room-error-not-in-room = 你已不在该房间中。请重新创建或加入房间。
room-error-bad-code = 房间代码是 6 位字母和数字，例如 K7QM2X。
room-error-bad-relay = 设置的“播放”中的房间服务器不是有效的网址。请在那里修改后重试。
room-error-cannot-fetch = 房主现在无法分享这一集。等房主回到房间后再试。
room-error-needs-episode = 该房间服务器需要一集才能创建房间。请在播放器里创建。
room-error-not-host = 只有房主能更改谁来控制播放。
room-panel-title = 一起看
room-panel-close = 关闭
room-panel-reconnecting = 正在重新连接
room-panel-name-label = 你在房间中的名字
room-panel-name-placeholder = 你的名字
room-panel-name-start = 创建房间
room-panel-name-join = 加入房间
room-panel-start = 创建房间
room-panel-join-label = 房间代码
room-panel-join = 加入
room-panel-code-label = 房间代码
room-panel-show-code = 显示房间代码
room-panel-hide-code = 隐藏房间代码
room-panel-copy = 复制链接
room-panel-copy-code = 复制房间代码
room-panel-qr-plain = 显示普通二维码
room-panel-qr-soft = 显示圆点二维码
room-panel-link-copied = 已复制房间链接
room-panel-code-copied = 已复制房间代码
room-panel-watching = { $series }，{ $episode }
room-panel-open-episode = 打开这一集
room-panel-people = { $count ->
   *[other] { $count } 人
}
room-panel-host = 房主
room-panel-you = 你
room-panel-ready = 就绪
room-panel-opening = 正在打开
room-panel-missing = 没有这一集
room-panel-offset = 你的偏移
room-panel-offset-earlier = 提前 0.5 秒
room-panel-offset-later = 延后 0.5 秒
room-panel-seconds = { $value } 秒
room-panel-suggested = 根据片头建议 { $offset }
room-panel-use-suggested = 使用
room-panel-leave = 离开房间
room-panel-paste = 粘贴并加入
room-panel-paste-none = 没有房间代码或链接
room-panel-edit-name = 更改你的名字
room-panel-leave-question = 离开后再回来，你就不再是房主
room-panel-leave-confirm = 离开
room-panel-leave-stay = 留下
room-panel-remove = 移出房间
room-panel-remove-question = 移除 { $name }？
room-panel-get-media = 获取这一集
room-panel-downloading = 下载中
room-panel-asking = 正在询问房主
room-panel-searching = 搜索中
room-panel-failed = 未能获取
room-panel-percent = { $percent }%
room-panel-left = 剩余 { $time }
room-panel-route-swarm = 房主的种子
room-panel-route-sources = 自己的来源
room-panel-route-seed = 房主做种
room-panel-speed = { $speed }/s
room-panel-speed-left = { $speed }，{ $left }
room-panel-peers =
    { $count ->
       *[other] { $count } 个节点，{ $seeds } 个做种
    }
room-panel-nothing-picked = 还没有选择
room-panel-this-episode = 这一集
room-panel-whole-show = 整部剧
room-panel-next-one = 和下一集
room-panel-next-three = 和后三集
room-panel-after-this = 和之后全部
room-panel-more-episodes = 更多剧集
room-panel-next-one-later = 下一集
room-panel-next-three-later = 后三集
room-panel-after-this-later = 之后全部
# The host's ready gate (#922): how many in the room have the episode open
room-gate-ready = { $total } 人中 { $ready } 人就绪，{ $percent }%
room-gate-start = 仍然开始
room-gate-wait = 等所有人
room-gate-waiting = 正在等所有人
player-room-speed = 速度跟随房间
player-room-detach = 取消跟随房间
player-room-resync = 重新同步
player-room-host-controls = 只有房主能控制播放。你现在自己播放，直到重新同步。
settings-find-room-name =
    .words = 一起看 房间 名字 朋友
settings-find-room-relay =
    .words = 一起看 房间 中继 服务器
key-help-key-ctrl-j = Ctrl+J
key-help-room = 一起看
settings-playback-together = 一起看
settings-playback-room-name = 你在一起看房间中的名字
settings-playback-room-name-placeholder = 你的名字
settings-playback-room-relay = 房间服务器

## Pairing (#557)
pair-ask-wants = { $name } 请求配对
pair-ask-trust = 信任
pair-ask-refuse = 拒绝
pair-ask-waiting = 等待 { $name } 确认。请在那边点“信任”。
pair-ask-paired = 已与 { $name } 配对
settings-paired-title = 已配对的设备
settings-paired-none = 还没有已配对的设备
settings-paired-since = 配对于 { $date }
settings-paired-unpair = 取消配对
onboarding-step-devices = 你的设备
onboarding-title-devices = 在手机上观看
onboarding-devices-payoff = 在手机上浏览整个媒体库，直接由这台电脑播放
onboarding-devices-paired = 已与 { $name } 配对
onboarding-devices-share = 与我的设备共享
onboarding-devices-step-open = 在手机上打开 Anibeam，进入“更多”，再打开“电脑”。
onboarding-devices-step-pair = 在那里输入这台电脑的地址，然后点“配对”。
onboarding-devices-step-trust = 核对两边显示的代码一致，然后在两边都点“信任”。
onboarding-devices-your-phone = 你的手机
onboarding-ready-devices = 你的设备
onboarding-ready-devices-as = 已与 { $name } 配对。
# Experimental section: profiles (#1785)
settings-section-experimental = 实验性
settings-about-experimental = 实验性功能
settings-experimental-profiles = 个人资料
settings-experimental-profile-devices =
    { $count ->
        [0] 无设备
       *[other] { $count } 台设备
    }
settings-experimental-profile-no-trackers = 无追踪服务
settings-experimental-owner = 这台电脑属于
settings-experimental-owner-nobody = 未选择
settings-find-experimental =
    .words = 实验 个人资料

usage-bar-legend = { $label } { $value }
