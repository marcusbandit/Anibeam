# ko translation of en/desktop.ftl. An ID missing here is shown in English.

## Nav

nav-home = 홈
nav-library = 라이브러리
nav-airing = 방영 중
nav-feed = 피드
nav-watching = 시청 중
nav-stats = 통계
nav-metadata = 작품 정보
nav-downloads = 다운로드
nav-settings = 설정
nav-series = 작품
nav-player = 플레이어
# The control panel of a linked TV (#1977)
nav-cast = 캐스트
nav-show = 작품
nav-recommended = 추천

## StatusStrip

status-strip-errors = { $count ->
   *[other] 오류 { $count }개
}

## ScanSummary

scan-summary-nothing = 아직 보여 줄 것이 없어요
scan-summary-found = 작품 { $count }개 발견, { $recognised }개 인식됨
scan-summary-found-need = 작품 { $count }개 발견, { $recognised }개 인식됨, { $need }개 매칭 필요
scan-summary-episodes = 디스크에 에피소드 { $count }개.
scan-summary-episodes-watched = 디스크에 에피소드 { $count }개, { $tracker }에서 { $watched }개 시청함.
scan-summary-title = 폴더 추가됨
scan-summary-count-found = 발견
scan-summary-count-recognised = 인식됨
scan-summary-count-need = 매칭 필요
scan-summary-later = 나중에
scan-summary-match = { $count }개 매칭
scan-summary-open-library = 라이브러리 열기

## UpdateNotice

update-notice-check-failed = Anibeam이 업데이트를 확인하지 못했어요. 인터넷 연결을 확인하고 다시 시도하세요.
update-notice-up-to-date = Anibeam이 최신 버전이에요
update-notice-downloading = Anibeam { $version } 다운로드 중
update-notice-ready = Anibeam { $version } 준비 완료
update-notice-failed = 업데이트 실패
update-notice-on-aur = Anibeam { $version }이(가) AUR에 올라왔어요
update-notice-in-repo = Anibeam { $version }이(가) { $manager } 저장소에 올라왔어요
update-notice-out = Anibeam { $version } 출시
update-notice-out-titled = Anibeam { $version } “{ $title }” 출시
update-notice-progress = { $percent }%, { $total } MB 중 { $got } MB
update-notice-from-source = 소스로 빌드한 사본이에요: pull 후 다시 빌드하세요
update-notice-no-download = 이 컴퓨터용 다운로드가 없어요
update-notice-retry = 다시 시도
update-notice-update = 업데이트
update-notice-restart = 다시 시작
update-notice-copied = 복사됨
update-notice-copy = 복사
update-notice-release-page = 릴리스 페이지
update-notice-later = 나중에

## WhatsNew

whats-new-title = 새로운 기능
whats-new-got-it = 확인
whats-new-github = GitHub에서 전체 변경 내역 보기

## ActivityDrawer

activity-drawer-time-format = HH:mm:ss
activity-drawer-stamp-format = M월 d일 HH:mm
activity-drawer-stage-library = 라이브러리
activity-drawer-stage-metadata = 메타데이터
activity-drawer-stage-trackers = 트래커
activity-drawer-stage-franchise = 프랜차이즈
activity-drawer-stage-playback = 재생
activity-drawer-stage-store = 저장소
activity-drawer-stage-system = 시스템
activity-drawer-stage-downloads = 다운로드
activity-drawer-level-info = 정보
activity-drawer-level-warn = 경고
activity-drawer-level-error = 오류
activity-drawer-copied-line = 줄을 복사했어요
activity-drawer-title = 활동
activity-drawer-copied = 복사됨
activity-drawer-copy = 복사
activity-drawer-clear-every = 모두 지우기
activity-drawer-copy-tip = 클릭해서 줄 복사
activity-drawer-fold = 접기
activity-drawer-empty-technical = 아직 기록된 내용이 없어요.
activity-drawer-empty = 아직 보고할 내용이 없어요. Anibeam의 활동이 여기에 표시돼요.
activity-drawer-watched-one = { $episode }화 시청함
activity-drawer-watched-run = { $first }~{ $last }화 시청함
activity-drawer-watched-list = { $list }화 시청함
activity-drawer-reached = { $episode }화까지 시청함
activity-drawer-moved = 이동 완료: { $list }
activity-drawer-out = { $episode }화 공개됨
activity-drawer-yesterday = 어제
activity-drawer-log = 로그

## ActivityColumn

activity-column-episode-run = { $first }~{ $last }화
activity-column-episode-list = { $list }화
activity-column-downloads = { $count ->
   *[other] 다운로드 { $count }개
}
activity-column-batch = 일괄 다운로드
activity-column-download = 다운로드
activity-column-name-batch = { $title }, 일괄
activity-column-name-episode = { $title }, { $number }화
activity-column-title = 활동
activity-column-down = 다운
activity-column-up = 업
activity-column-not-connected = { $client }이(가) 연결되지 않아서 Anibeam이 다운로드를 표시할 수 없어요.
activity-column-connect-again = 다시 연결
activity-column-downloading = 다운로드 중
activity-column-fewer = 접기
activity-column-more = { $count }개 더 보기
activity-column-nothing-downloading = 다운로드 중인 항목이 없어요.
activity-column-finished-today = 오늘 완료
activity-column-today = 오늘
activity-column-today-empty = 검색, 다운로드, 새 구독이 생길 때마다 여기에 표시돼요.
activity-column-stopping = 중지 중
activity-column-starting = 시작 중
activity-column-start-tip = 다운로드 시작
activity-column-stop-tip = 다운로드 중지. 받은 데이터는 남아요
activity-column-cancelling = 취소 중
activity-column-cancel-all-tip = 이 다운로드들 취소
activity-column-cancel-tip = 이 다운로드 취소
activity-column-size-of = { $total } 중 { $got }
activity-column-time-format = HH:mm
activity-column-left = { $time } 남음
activity-column-waiting-peers = 피어 기다리는 중
activity-column-episodes-done = { $count ->
   *[other] 에피소드 { $count }개 중 { $done }개 완료
}
activity-column-cube-skipped = { $number }화: 건너뜀
activity-column-cube-done = { $number }화: 완료
activity-column-cube-progress = { $number }화: { $percent }%

## Frame

frame-window-title = { $page } - Anibeam
frame-strip-ready = 준비됨
frame-strip-progress = { $doing }, { $total }개 중 { $done }개
frame-strip-idle = 실행 중인 작업 없음
frame-strip-time-format = HH:mm
frame-finish-sign-in = 먼저 { $tracker } 로그인을 마치세요
frame-did-not-work = 실패했어요.
frame-could-not-open = Anibeam이 열지 못했어요. 복사해서 직접 여세요.
frame-copy = 복사
frame-copied = 복사됨
frame-status-refused = { $tracker }이(가) 업데이트를 거부했어요
frame-status-refused-why = { $tracker }이(가) 업데이트를 거부했어요: { $why }
frame-lists-refused = 작품 { $count }개를 { $tracker }(으)로 옮기지 못했어요. 활동 로그를 확인하세요
frame-lists-moved = 작품 { $count }개를 { $tracker }(으)로 옮겼어요
frame-notes-refused = { $tracker }에 메모를 저장하지 못했어요
frame-notes-refused-why = { $tracker }에 메모를 저장하지 못했어요: { $why }
frame-notes-saved = 메모 저장됨
frame-connected = { $tracker }에 { $user } 계정으로 연결됨
frame-sign-in-stopped = { $tracker } 로그인이 끝나기 전에 멈췄어요.
frame-toast-hide-details = 세부 정보 숨기기
frame-toast-details = 세부 정보
frame-toast-details-tip = 무엇이 잘못됐는지 그대로 보여 주고 복사해요
frame-forward = 앞으로
frame-copy-magnet = 마그넷 복사
frame-copy-link = 토렌트 링크 복사
frame-magnet-copied = 마그넷 복사됨
frame-link-copied = 링크 복사됨
frame-open-release-page = 릴리스 페이지 열기
frame-open-folder = 폴더 열기
frame-copy-path = 경로 복사
frame-path-copied = 경로 복사됨
frame-mark-unwatched = 여기부터 시청 안 함으로 표시
frame-mark-watched = 여기까지 시청함으로 표시
frame-copy-title = 제목 복사
frame-open-on-anilist = AniList에서 열기
frame-list-home-online = 연결된 각 목록에서 바꿀 수 있어요
frame-list-home-unmatched = 이 기기에 보관돼요: 이 작품을 다루는 트래커가 없어요
frame-list-home-not-carried = 이 기기에 보관돼요: 내 트래커에 이 작품이 없어요
frame-list-home-offline = AniList나 MyAnimeList를 연결할 때까지 이 기기에 보관돼요
frame-moving-to = 이동 중: { $list }
frame-moved-to = 이동 완료: { $list }
frame-plan-added = { $title }을(를) 시청 예정 목록에 추가하는 중이에요
frame-plan-listed = { $title }은(는) 이미 목록에 있어요
frame-delete-watched = { $kind ->
    [film] 시청한 영화 삭제
   *[episode] 시청한 에피소드 삭제
    }
frame-delete-all = { $count ->
    [1] { $kind ->
        [film] 영화 삭제
       *[episode] 에피소드 삭제
    }
   *[other] { $kind ->
        [film] 영화 { $count }개 모두 삭제
       *[episode] 에피소드 { $count }개 모두 삭제
    }
    }
frame-delete-all-unfollow =
    { $count ->
       *[other] 삭제하고 구독 해지
    }
frame-series-gone = 그 작품이 없어졌어요
frame-delete-none-watched = 디스크에 { $title }의 시청한 에피소드가 없어요
frame-delete-none = 디스크에 { $title } 파일이 없어요
frame-delete-files = { $watched ->
    [yes] { $kind ->
        [film] 시청한 영화 { $count }개
       *[episode] 시청한 에피소드 { $count }개
    }
   *[no] { $kind ->
        [film] 영화 { $count }개
       *[episode] 에피소드 { $count }개
    }
    }
frame-delete-extras = { $count ->
   *[other] 번외 { $count }개
}
frame-delete-and = { $first }, { $second }
frame-join-comma = { $first }, { $second }
frame-delete-heading = { $title }의 { $what }을(를) 삭제할까요?
frame-delete-base = 파일과 자막은 휴지통으로 옮겨지니 거기서 되살릴 수 있어요. 토렌트는 토렌트 클라이언트에서 제거되므로 다시 다운로드할 수 있어요.
frame-delete-confirm = 휴지통으로 이동
frame-delete-unfollow-base =
    { $count ->
       *[other] 구독({ $names })도 함께 제거되어 새 에피소드가 더 이상 다운로드되지 않아요.
    }
frame-delete-unfollow-confirm = 삭제하고 구독 해지
frame-delete-downloading =
    { $kind ->
        [film] 영화가 아직 다운로드 중이에요. 다운로드를 멈추고 덜 받은 파일을 삭제해요.
       *[episode] { $count ->
               *[other] { $episodes }화가 아직 다운로드 중이에요. 다운로드를 멈추고 덜 받은 파일을 삭제해요.
            }
    }
frame-delete-done = { $title }의 { $what }을(를) 휴지통으로 옮겼어요
frame-delete-watched-done = { $count ->
   *[other] 에피소드 { $count }개
}, { $size }, 휴지통으로 옮겼어요
frame-delete-nothing = 삭제할 항목이 없어요
frame-fix-not-drafted = 수정했지만 이슈 초안은 만들지 못했어요
frame-fix-agent = 수정했어요. { $agent }이(가) 살펴보는 중이고, 끝나면 이슈가 열려요
frame-fix-opening = 수정했어요. 이슈를 여는 중
frame-fix-not-saved = 수정 사항을 저장하지 못했어요: { $error }
frame-fix-undone = { $count ->
   *[other] 파일 { $count }개
}를 다시 이름으로 읽어요
frame-fix-done = 파일 { $count }개를 읽는 방식을 수정했어요
frame-report-failed = 이슈 초안을 만들지 못했어요: { $error }
frame-report-untriaged = 분류 없이 브라우저에서 이슈를 열었어요. { $error }
frame-report-open = 브라우저에서 이슈를 열었어요. 바로 보낼 수 있어요
frame-downloads-not-read = 읽지 않음.

## Main.qml
start-failed-title = 라이브러리를 열지 못했어요
start-failed-locked = Anibeam이 데이터 폴더에 쓸 권한이 없어요. 권한을 준 뒤 다시 시도하세요.
start-failed-full = 디스크가 가득 찼어요. 공간을 조금 비운 뒤 다시 시도하세요.
start-failed-unreadable = { -app-name }이 라이브러리를 읽지 못했어요. 다시 시도하거나 아래 줄을 신고해 주세요.
start-failed-retry = 다시 시도
start-failed-quit = 종료
start-failed-copy = 복사

## HomePage

home-title = 홈
home-ago-minutes = { $count }분 전
home-ago-hours = { $count }시간 전
home-ago-days = { $count }일 전
home-today = 오늘
home-weekday-format = dddd
home-weekday-short-format = ddd
home-date-format = M월 d일
home-day-date-format = M월 d일 (ddd)
home-time-format = HH:mm
home-day-time-format = (ddd) HH:mm
home-no-date-yet = 날짜 미정
home-unit-hours = 시간
home-unit-minutes = 분
home-tile-season-span = S{ $season } { $span }
home-coming-up-title = 방영 예정
home-coming-feed = 피드
home-coming-airing = 방영 중
home-recently-aired = 최근 방영
home-recently-aired-when = { $ago }, { $when }
home-recently-aired-meta = { $episode }, 볼 에피소드 { $count }개
home-next-up-at = 다음 에피소드, { $time }
home-unit-days-short = 일
home-tile-estimated = 추정
home-tile-not-out = 아직 공개 안 됨
home-tile-downloading = 다운로드 중
home-out-not-downloaded = 아직 다운로드 안 됨
home-continue = 이어 보기
home-continue-fact = 보는 중인 작품 { $count }개
home-on-hold = 보류
home-on-hold-fact = 다시 볼 작품 { $count }개
home-hero-open = { $title } 열기
home-hero-min-left = { $count }분 남음
home-hero-previous = 이전 작품
home-hero-next = 다음 작품
home-card-episode = { $number }화
home-card-episode-season = 시즌{ $season } { $number }화
home-card-episode-titled = { $episode }, { $title }
home-added = 최근 추가됨
home-added-fact = 최근 2주 동안 추가된 작품 { $count }개
home-recommended = 추천 작품
home-recommended-scope = 추천 범위
home-recommended-all = 전체
home-recommended-in-library = 라이브러리
home-recommended-on-list = 내 목록
home-fresh = 새 작품 시작하기
home-fresh-fact = 시작 안 한 작품 { $count }개
home-failed-title = 홈을 불러오지 못했어요

## Onboarding

onboarding-language = 언어
onboarding-step-welcome = 시작
onboarding-step-library = 라이브러리
onboarding-step-lists = 내 목록
onboarding-step-downloads = 다운로드
onboarding-step-ready = 준비 완료
onboarding-group-setup = 설정 안내
onboarding-scan-reading = 폴더 읽는 중
onboarding-scan-found = 작품 { $count }개를 찾았어요
onboarding-scan-starter-empty = 새 폴더는 아직 비어 있어요
onboarding-scan-no-video = 동영상 파일을 찾지 못했어요. 올바른 폴더를 골랐는지 확인하세요.
onboarding-scan-your-shows = 내 작품
onboarding-scan-looking-up = { $what } 조회 중
onboarding-scan-looking-up-tally = 백그라운드에서 { $what } 조회 중, { $count }개 중 { $posters }개 찾음
onboarding-scan-posters = 포스터 가져오는 중
onboarding-scan-posters-tally = 백그라운드에서 포스터 가져오는 중, { $count }개 중 { $posters }개 찾음
onboarding-scan-seasons = 관련 시즌 찾는 중
onboarding-scan-seasons-tally = 백그라운드에서 관련 시즌 찾는 중, { $count }개 중 { $posters }개 찾음
onboarding-choose-folder = 애니 폴더 선택
onboarding-step-later = 나중에
onboarding-skip-setup = 설정 건너뛰기
onboarding-title-welcome = Anibeam에 오신 걸 환영해요
onboarding-title-library = 애니는 어디에 있나요?
onboarding-title-lists = 애니 목록 연결
onboarding-title-downloads = 다운로드 방식
onboarding-title-ready = 모두 준비됐어요
onboarding-title-later = { $count ->
    [1] 준비 완료, 나중에 할 일 하나
    [2] 준비 완료, 나중에 할 일 둘
    [3] 준비 완료, 나중에 할 일 셋
   *[other] 준비 완료, 나중에 할 일 { $count }개
    }
onboarding-body-welcome = Anibeam은 애니를 한곳에 모아 줘요. 디스크에 있는 작품을 찾아 바로 여기서 재생하고, 보는 대로 AniList나 MyAnimeList를 업데이트해요.
onboarding-body-library = 작품을 보관하는 폴더를 고르세요. 하위 폴더 하나하나가 포스터, 에피소드, 시청 진행 상황을 가진 작품이 돼요. Anibeam은 폴더를 읽기만 하고, 파일을 옮기거나 이름을 바꾸지 않아요.
onboarding-body-lists = 한 번 로그인하면 다 본 에피소드가 목록에 자동으로 기록돼요. 로그인은 브라우저에서 하므로 Anibeam은 비밀번호를 보지 않아요.
onboarding-body-downloads = 다운로드 페이지에서 작품을 구독하면 새 에피소드가 방영되는 대로 라이브러리로 다운로드돼요. 이를 위해 두 가지가 필요해요: 검색할 소스와 다운로드할 토렌트 클라이언트.
onboarding-skip-step = 지금은 건너뛰기
onboarding-get-started = 시작하기
onboarding-open-app = Anibeam 열기
onboarding-continue = 계속
onboarding-payoff-library = 내 라이브러리
onboarding-payoff-plays = 내장 플레이어
onboarding-payoff-list = 목록 자동 동기화
onboarding-payoff-episodes = 자동 다운로드
onboarding-films-too = 영화 폴더도 돼요: 이름을 Movies로 하세요.
onboarding-choose-folder-button = 폴더 선택
onboarding-no-folder = 아직 폴더가 없어요
onboarding-starter-where = { $dir }에 Anime 폴더를 만들어 추가해요.
onboarding-add-another = 다른 폴더 추가
onboarding-shelf-more = 더 보기
onboarding-preview-show = 내 작품
onboarding-preview-finished = 여기서 3화 시청 완료
onboarding-preview-on-list = 내 목록: 3화 시청
onboarding-search-title = 다운로드 소스
onboarding-search-tab-rss = RSS 검색 피드
onboarding-search-tab-list = 소스 목록
onboarding-search-rss-added = { $name }을(를) 검색 피드로 추가했어요.
onboarding-search-terms-note = 약관: Anibeam에는 소스가 포함되지 않아요
onboarding-search-ready = { $count ->
   *[other] 검색 가능한 소스 { $count }개.
}
onboarding-pipe-source = 소스 피드
onboarding-pipe-client-auto = 내장 클라이언트
onboarding-pipe-client-existing = 사용 중인 qBittorrent
onboarding-pipe-client-none = 로컬 라이브러리만
onboarding-pipe-library = 내 라이브러리
onboarding-fetch-title = 토렌트 클라이언트
onboarding-fetch-auto = Anibeam에 맡기기
onboarding-fetch-recommended = 추천
onboarding-fetch-existing = 이미 qBittorrent를 쓰고 있어요
onboarding-fetch-none = 내 파일을 직접 사용해요
onboarding-ready-library = 라이브러리
onboarding-ready-library-series = { $count ->
   *[other] 폴더 { $count }개
}, 지금까지 작품 { $series }개
onboarding-ready-library-empty = { $count ->
   *[other] 폴더 { $count }개
}, 아직 비어 있음
onboarding-ready-library-scanning = { $count ->
   *[other] 폴더 { $count }개
}, 스캔 중
onboarding-ready-lists = 내 목록
onboarding-ready-lists-as = { $tracker }, { $user }
onboarding-ready-downloads = 다운로드
onboarding-ready-downloads-sources = { $sources ->
    [0] 아직 소스가 없어요
   *[other] 소스 { $sources }개
}
onboarding-ready-downloads-opens = 다음에 다운로드 설정이 열려요
onboarding-ready-set-up = 지금 설정

## Rail.qml

rail-home = 홈
rail-library = 라이브러리
rail-airing = 방영 중
rail-downloads = 다운로드
rail-settings = 설정
rail-downloads-complete =
    { $count ->
       *[other] 다운로드: 구독 { $count }개 완료
    }
rail-settings-note = 설정: { $note }

## FixSheet.qml

fix-kind-episode = 에피소드
fix-kind-opening = 오프닝
fix-kind-ending = 엔딩
fix-kind-preview = 예고
fix-kind-special = 스페셜
fix-kind-other = 기타
fix-reads-season-episode = 시즌 { $season } { $number }화
fix-reads-extra = { $kind } { $index }
fix-apply-not-started = { -app-name }이(가) 수정을 시작하지 못했어요. 적용을 눌러 다시 시도하세요.
fix-title = 파일 읽는 방식 수정
fix-rescan = 폴더 다시 스캔
fix-rescan-started = 폴더를 다시 읽는 중
fix-filled-in = 채워짐
fix-fill-in = 채우기
fix-column-file = 파일
fix-column-reads-as = 읽힌 값
fix-column-should-be = 올바른 값
fix-fixed = 수정됨
fix-number-placeholder = 번호
fix-index-placeholder = 없음
fix-keep = 수정 유지
fix-leave-as-read = 읽힌 그대로 두기
fix-read-by-name = 이 파일을 다시 이름으로 읽기
fix-report = GitHub에 공개 이슈 등록
fix-close-unapplied =
    { $count ->
       *[other] 수정 사항 { $count }개를 적용하지 않고 닫을까요?
    }
fix-number-invalid = 빨간색 숫자를 먼저 고쳐야 해요
fix-close-anyway = 그래도 닫기
fix-keep-editing = 계속 편집
fix-apply-count =
    { $count ->
       *[other] 수정 사항 { $count }개 적용
    }

## MatchPanel.qml

match-matched-to = 매칭됨: { $title }
match-applied = 매칭 적용됨
match-found-tvmaze = TVmaze에서 작품을 찾았어요
match-found-tmdb = TMDB에서 찾았어요
match-found-anilist = AniList에서 찾았어요
match-found-anilist-season = AniList에서 찾았어요, 시즌 { $season }
match-found-mal = MyAnimeList에서 찾았어요
match-sites-and = { $first }, { $next }
match-matched-on = { $sites }에서 매칭됨
match-provider-silent = { $provider }이(가) 응답하지 않았어요
match-title-walk = 매칭, { $walk }
match-title = 매칭
match-skip = 건너뛰기
match-refresh-info = 정보 새로고침
match-refreshing = { $title } 새로고침 중
match-clear-confirm = 해제하면 연결과 설정한 에피소드 수가 사라져요
match-clear = 매칭 해제
match-cleared = 매칭 해제됨
match-search-placeholder = { $provider } 검색
match-link-tvmaze = TVmaze 또는 IMDb 링크 붙여넣기
match-link-tmdb = TMDB 또는 IMDb 링크 붙여넣기
match-link-anilist = AniList 또는 MyAnimeList 링크 붙여넣기
match-look-up = 조회
match-searching = { $provider } 검색 중
match-type-more = 두 글자 이상 입력하면 { $provider }에서 검색해요.
match-no-results = { $provider }에서 찾은 제목이 없어요.
watching-on-disk = 디스크에 있음
watching-on-anilist = AniList에 있음
watching-not-in-library = 라이브러리에 없음
watching-anilist-updated = AniList 업데이트: { $when }
watching-airing = 방영 중
watching-next-in = 다음: { $wait } 후 { $title }
watching-episodes-waiting = 볼 에피소드 있음
watching-up-to-date = 최신 상태
watching-anilist-only = AniList에만 있음
watching-summary-waiting =
    { $count ->
       *[other] 볼 에피소드가 있는 작품 { $count }개.
    }
watching-caught-up = 모두 따라잡았어요.
watching-start-watching = 보기 시작
watching-play-next = 다음 화 재생
watching-open-on-anilist = AniList에서 열기
watching-refreshing = 새로고침 중
watching-connect-title = AniList가 연결되지 않았어요
watching-connect-waiting = 브라우저를 기다리는 중
watching-connect-anilist = AniList 연결
watching-load-failed-title = 시청 중 목록을 불러오지 못했어요
watching-planning-failed-title = 시청 예정 목록을 불러오지 못했어요
watching-empty-title = 시청 중 목록이 비어 있어요
watching-open-anilist = AniList 열기
watching-planning-on-disk = 디스크에 { $count }개

## LibraryPage.qml

library-hidden =
    { $count ->
       *[other] 작품 { $count }개 숨김
    }
library-hidden-sync-stops =
    { $count ->
       *[other] 작품 { $count }개 숨김, 트래커 동기화가 일시 중지돼요
    }
library-unhidden =
    { $count ->
       *[other] 작품 { $count }개 다시 표시, 동기화도 재개돼요
    }
library-undo = 되돌리기
library-clearing-score =
    { $count ->
       *[other] 작품 { $count }개의 점수 지우는 중
    }
library-rating =
    { $count ->
       *[other] 작품 { $count }개에 { $score }점 주는 중
    }
library-moving =
    { $count ->
       *[other] 작품 { $count }개를 { $list }(으)로 옮기는 중
    }
library-rescanning =
    { $count ->
       *[other] 작품 { $count }개 다시 스캔 중
    }
library-finding-matches =
    { $count ->
       *[other] 작품 { $count }개의 매칭 찾는 중
    }
library-sort-last-viewed = 최근 시청
library-sort-downloaded = 최근 다운로드
library-sort-title = 제목
library-sort-progress = 진행도
library-sort-average-score = 평균 점수
library-sort-my-score = 내 점수
library-dir-a-to-z = 가나다순
library-dir-z-to-a = 가나다 역순
library-dir-oldest = 오래된 순
library-dir-newest = 최신순
library-dir-least-watched = 적게 본 순
library-dir-most-watched = 많이 본 순
library-dir-lowest = 낮은 순
library-dir-highest = 높은 순
library-group-none = 없음
library-group-season = 시즌
library-group-type = 유형
library-group-genre = 장르
library-group-watch-state = 시청 상태
library-empty-none = 라이브러리가 비어 있어요
library-empty-scanning = { $count ->
   *[other] 폴더에서 동영상을 찾고 있어요
}
library-empty-nothing = { $count ->
   *[other] 폴더에 아직 동영상이 없어요
}
library-empty-missing = { $count ->
   *[other] 폴더를 찾을 수 없어요
}
library-empty-guide = 시작 가이드
library-empty-add-folder = 폴더 추가
library-empty-get = 볼 거리 찾기
library-empty-airing = 방영 중 둘러보기
library-empty-scan-again = 다시 스캔
library-empty-settings = 라이브러리 설정
library-empty-pick-folder = 라이브러리 폴더 선택
library-tab-all = 전체
library-tab-series = 시리즈
library-tab-movies = 영화
library-tab-watched = 시청함
library-tab-hidden = 숨김
library-tab-on-my-list = 내 목록
library-tab-health = 라이브러리 상태
library-tab-stats = 통계
library-tab-fix-matches = 매칭 수정
library-count-movies =
    { $count ->
       *[other] 영화 { $count }개
    }
library-count-watched = 시청함 { $count }개
library-count-hidden = 숨김 { $count }개
library-count-series =
    { $count ->
       *[other] 시리즈 { $count }개
    }
library-title = 라이브러리
library-all-genres = 모든 장르
library-all-library = 전체 라이브러리
library-search-placeholder = 제목 또는 폴더 검색
library-sort = 정렬
library-group = 그룹
library-display = 표시
library-grid-style = 그리드 스타일
library-grid-compact = 촘촘
library-grid-comfortable = 여유
library-franchises-together = 프랜차이즈끼리 묶기
library-watched-shows = 시청한 작품
library-franchise-releases =
    { $count ->
       *[other] 작품 { $count }개
    }
library-franchise-meta = 프랜차이즈
library-load-failed-title = 라이브러리를 불러오지 못했어요
library-no-matches = "{ $query }"와(과) 일치하는 항목 없음
library-none-in-genre =
    { $what ->
        [series] 여기에 { $genre } 시리즈가 없어요
        [films] 여기에 { $genre } 영화가 없어요
        [watched] 여기에 시청한 { $genre } 작품이 없어요
        [hidden] 여기에 숨긴 { $genre } 작품이 없어요
       *[shows] 여기에 { $genre } 작품이 없어요
    }
library-none-here =
    { $what ->
        [series] 여기에 시리즈가 없어요
        [films] 여기에 영화가 없어요
        [watched] 여기에 시청한 작품이 없어요
        [hidden] 여기에 숨긴 작품이 없어요
       *[shows] 여기에 작품이 없어요
    }
library-clear-search = 검색 지우기
library-show-all = 모두 보기
library-picked = { $count }개 선택됨
library-pick-all = 전체
library-pick-all-tip = 보이는 카드 모두 선택(Ctrl+A)
library-unhide = 숨김 해제
library-hide = 숨기기
library-rate = 평가
library-rate-tip = 선택한 모든 작품에 연결된 모든 트래커에서 같은 점수를 줘요
library-needs-tracker = 연결된 트래커와 매칭된 작품이 필요해요
library-move-to-list = 목록으로 이동
library-rescan = 다시 스캔
library-find-match = 매칭 찾기
library-find-match-tip = 선택한 작품 중 매칭이 없는 것마다 매칭을 검색해요
library-all-matched = 선택한 작품이 모두 매칭돼 있어요

## MetadataPage.qml

metadata-title = 작품 정보
metadata-filter-all = 전체 { $count }
metadata-filter-series = 시리즈 { $count }
metadata-filter-films = 영화 { $count }
metadata-filter-missing = 이전에 기록됨 { $count }
metadata-scan-started = 스캔 시작됨
metadata-sort-added = 추가순
metadata-sort-season = 시즌
metadata-sort-a-to-z = 가나다순
metadata-section-unmatched = 인식 안 됨
metadata-section-missing = 이전에 기록됨
metadata-section-incomplete = 누락된 에피소드
metadata-section-empty = 다운로드 안 됨
metadata-section-airing = 방영 중
metadata-section-complete = 완비
metadata-no-info = 아직 작품 정보 없음
metadata-state-aired = { $aired }화 방영 중 { $have }화
metadata-state-of = { $expected }화 중 { $have }화
metadata-state-of-extra = { $expected }화 중 { $have }화 +{ $extra }
metadata-detail-none-aired = 방영된 { $aired }화 중 디스크에 있는 게 없어요
metadata-detail-aired = 방영된 { $aired }화 중 { $have }화가 디스크에 있음
metadata-detail-aired-missing = 방영된 { $aired }화 중 { $have }화가 디스크에 있음, { $missing }화 누락
metadata-detail-none = { $expected }화 중 디스크에 있는 게 없어요
metadata-detail-missing = { $expected }화 중 { $have }화가 디스크에 있음, { $missing }화 누락
metadata-walk-position = { $total }개 중 { $at }번째
metadata-walk-done = 마지막 작품이었어요
metadata-walk-left =
    { $count ->
       *[other] 인식 안 됨에 { $count }개 남음
    }
metadata-next-in = 다음: { $wait } 후
metadata-files-of = { $expected }개 중 { $have }개
metadata-files-on-disk = 디스크의 파일
metadata-forgot = { $title }을(를) 제거했어요
metadata-refreshed-failed = { $refreshed }개 새로고침, { $failed }개는 새로고침하지 못했어요
metadata-refreshed =
    { $count ->
       *[other] 작품 { $count }개 새로고침함
    }
metadata-found =
    { $count ->
       *[other] 작품 { $count }개 찾음
    }
metadata-found-some-left =
    { $count ->
       *[other] 작품 { $count }개 찾음, { $unmatched }개는 아직 인식 안 됨
    }
metadata-found-nothing = 새로 찾은 게 없어요, { $unmatched }개는 아직 인식 안 됨
metadata-all-recognised = 모든 작품이 인식됐어요
metadata-count =
    { $count ->
       *[other] 작품 { $count }개
    }
metadata-search-placeholder = 제목 필터
metadata-find-rest = 나머지 찾기
metadata-find-rest-started = Anibeam이 아직 모르는 폴더를 조회하는 중
metadata-find-rest-tip = 매칭되지 않은 모든 폴더를 설정에 지정된 순서대로 작품 정보 사이트에서 조회해요
metadata-refresh-all = 모두 새로고침
metadata-refresh-all-started = 모든 작품의 정보 업데이트 중
metadata-refresh-all-tip = 인식된 모든 작품의 정보를 다시 가져와요
metadata-crawling = 프랜차이즈 연결 찾는 중
metadata-crawl-progress = { $total }개 중 { $done }개
metadata-load-failed-title = 작품 정보를 불러오지 못했어요
metadata-empty-scanned-title = 폴더에서 아직 찾은 게 없어요
metadata-no-matches = "{ $query }"와(과) 일치하는 항목 없음
metadata-nothing-under =
    { $filter ->
        [Series] 시리즈에 해당하는 항목 없음
        [Movies] 영화에 해당하는 항목 없음
        [MissingFiles] 누락에 해당하는 항목 없음
       *[other] { $filter }에 해당하는 항목 없음
    }
metadata-scan-all = 모두 스캔
metadata-add-folder = 폴더 추가
metadata-clear-search = 검색 지우기
metadata-show-all = 모두 보기
metadata-refreshing = { $title } 새로고침 중
metadata-refresh-tip = 이 작품의 정보를 다시 가져오기
metadata-forget-armed = 제거
metadata-forget-confirm-tip = 한 번 더 클릭하면 이 작품과 시청 기록을 Anibeam에서 제거해요
metadata-forget-tip = 폴더가 더 이상 디스크에 없어요: 이 작품과 기록을 Anibeam에서 제거해요

## AiringPage.qml

airing-title = 방영 중
airing-sort-popular = 인기
airing-sort-score = 점수
airing-sort-trending = 트렌드
airing-sort-favourites = 즐겨찾기
airing-sort-soonest = 다음 에피소드
airing-sort-aired = 방영된 화수
airing-sort-episodes = 에피소드 수
airing-sort-start = 시작일
airing-sort-duration = 에피소드 길이
airing-sort-title = 제목
airing-dir-most-popular = 인기 높은 순
airing-dir-least-popular = 인기 낮은 순
airing-dir-lowest = 낮은 순
airing-dir-highest = 높은 순
airing-dir-least-trending = 트렌드 낮은 순
airing-dir-most-trending = 트렌드 높은 순
airing-dir-fewest = 적은 순
airing-dir-most = 많은 순
airing-dir-soonest = 빠른 순
airing-dir-latest = 늦은 순
airing-dir-oldest = 오래된 순
airing-dir-newest = 최신순
airing-dir-shortest = 짧은 순
airing-dir-longest = 긴 순
airing-dir-a-to-z = 가나다순
airing-dir-z-to-a = 가나다 역순
airing-season =
    { $season ->
        [Winter] { $year }년 겨울
        [Spring] { $year }년 봄
        [Summer] { $year }년 여름
        [Fall] { $year }년 가을
       *[other] { $year }년 { $season }
    }
airing-ago-minutes = { $minutes }분 전
airing-ago-hours = { $hours }시간 전
airing-ago-days = { $days }일 전
airing-episode-out = { $episode } { $ago } 공개
airing-no-date = 날짜 미정
airing-in-library = 라이브러리에 있음
airing-out-today =
    { $count ->
       *[other] 오늘 공개된 에피소드 { $count }개
    }
airing-dismissed-one = { $title }은(는) 여기에 다시 표시되지 않아요
airing-dismissed =
    { $count ->
       *[other] 작품 { $count }개는 여기에 다시 표시되지 않아요
    }
airing-planned-already-one = { $title }은(는) 이미 목록에 있어요
airing-planned-already-all = 모두 이미 목록에 있어요
airing-planned =
    { $count ->
       *[other] 작품 { $count }개를 시청 예정 목록에 추가하는 중이에요
    }
airing-planned-some-already =
    { $count ->
       *[other] 작품 { $count }개를 시청 예정 목록에 추가하는 중이에요({ $already }개는 이미 있어요)
    }
airing-play-next = 다음 화 재생
airing-plan-to-watch = 시청 예정
airing-get-more-episodes = 에피소드 더 받기
airing-get-episodes = 에피소드 받기
airing-open-on-anilist = AniList에서 열기
airing-not-interested = 관심 없음
airing-not-interested-count = 관심 없음 { $count }개
airing-not-interested-tip = 관심 없음으로 표시한 작품은 설정에 있어요
airing-refreshing = 새로고침 중
airing-pick-season = 다른 시즌 선택
airing-filter-all = 전체
airing-filter-lists = 내 목록
airing-filter-library = 내 라이브러리
airing-hide-lists = 내 목록 숨기기
airing-hide-lists-tip = AniList나 MAL 목록에 있는 작품 빼기
airing-hide-library = 내 라이브러리 숨기기
airing-hide-library-tip = 에피소드를 가진 작품 빼기
airing-out-now = 지금 공개
airing-out-last-day =
    { $count ->
       *[other] 최근 24시간 동안 에피소드 { $count }개
    }
airing-out-fewer = 접기
airing-out-all = 전체 { $count }
airing-sort = 정렬
airing-load-failed-title = AniList에 연결할 수 없어요
airing-reading-title = 방영 중인 작품 불러오는 중
airing-nothing-now = 지금 방영 중인 작품이 없어요
airing-nothing-for = { $season }에 방영하는 작품이 없어요
airing-nothing-read = 아직 불러온 게 없어요
airing-hides-empty-title = 필터 때문에 모두 숨겨졌어요
airing-lists-empty-title = 여기 있는 작품 중 목록에 있는 게 없어요
airing-library-empty-title = 여기 있는 작품 중 라이브러리에 있는 게 없어요
airing-show-everything = 모두 보기
airing-picked = { $count }개 선택됨
airing-undo = 되돌리기
airing-season-name =
    { $season ->
        [Winter] 겨울
        [Spring] 봄
        [Summer] 여름
        [Fall] 가을
       *[other] { $season }
    }

## EpisodeRow.qml

episode-row-date-time-format = M월 d일 (ddd), HH:mm
episode-row-date-upcoming-format = M월 d일 (ddd)
episode-row-date-format = yyyy년 M월 d일
episode-row-mark-unwatched-tip = { $state }. 클릭하면 여기부터 시청 안 함으로 표시
episode-row-mark-watched-tip = { $state }. 클릭하면 여기까지 시청함으로 표시
episode-row-next-up = 다음 순서
episode-row-versions =
    { $count ->
       *[other] 버전 { $count }개
    }
episode-row-versions-tip =
    { $count ->
       *[other] 같은 에피소드의 릴리스 { $count }개. 클릭해서 재생할 것을 고르세요
    }
episode-row-downloading = 다운로드 중 { $percent }%
episode-row-get = 에피소드 받기
episode-row-predicted = 예상
episode-row-extra = 번외
episode-row-resume = { $time }부터 이어 보기

## EpisodeCubes.qml

episode-cubes-one = 에피소드 1개
episode-cubes-range =
    { $count ->
       *[other] 에피소드 { $count }개, { $first }~{ $last }화
    }
episode-cubes-tip = { $number }화: { $state }

## EpisodesPane.qml

episodes-pane-extras =
    { $count ->
       *[other] 번외 { $count }개
    }
episodes-pane-unmatched =
    { $count ->
       *[other] 매칭 안 된 파일 { $count }개
    }
episodes-pane-on-disk = 디스크에 있음
episodes-pane-not-on-disk = 디스크에 없음
episodes-pane-season = S{ $season }
episodes-pane-get-tip = { $number }화 받기
episodes-pane-none-on-disk = 디스크에 에피소드가 없어요
episodes-pane-get-episodes = 에피소드 받기
episodes-pane-change-match = 매칭 변경
episodes-pane-refreshing = { $title } 새로고침 중

## ShowDetail.qml

show-detail-not-in-library = 이 폴더는 아직 라이브러리에 없어요. 스캔에서 찾으면 포스터와 에피소드가 여기에 표시돼요.
show-detail-film-on-disk = 영화가 디스크에 있어요.
show-detail-film-not-on-disk = 영화가 아직 디스크에 없어요.
show-detail-complete-line = 방영이 끝났고 { $total }화가 모두 있어요. 더 나올 게 없으니 구독이 할 일도 없어요.
show-detail-finished = 방영 종료.
show-detail-airing = 방영 중.
show-detail-have-of-total = { $total }화 중 { $have }화 있음.
show-detail-have =
    { $count ->
       *[other] 에피소드 { $count }개 있음.
    }
show-detail-next-predicted =
    { $count ->
       *[other] { $span } 예상: { $wait } 후.
    }
show-detail-next-airs =
    { $count ->
       *[other] { $span } 방영: { $wait } 후.
    }
show-detail-missing =
    { $count ->
       *[other] { $list }화가 없어요.
    }
show-detail-missing-more = { $list }화와 { $more }개가 더 없어요.
show-detail-downloaded = 다운로드됨
show-detail-downloading = 다운로드 중 { $percent }%
show-detail-taken-adding = 규칙에 해당, 추가 중
show-detail-taken = 규칙에 해당
show-detail-left-out = 규칙에서 제외
show-detail-subscribed-reading = 구독했어요. qBittorrent가 피드를 읽는 중이에요.
show-detail-taken-moving = 규칙이 피드의 릴리스 { $releases }개 중 { $taken }개를 가져와요. { $moving }개는 아래에서 다운로드 중이에요.
show-detail-taken-held = 규칙이 피드의 릴리스 { $releases }개 중 { $taken }개를 가져와요. 토렌트 { $torrents }개가 클라이언트에 있어요.
show-detail-taken-adding-line = 규칙이 피드의 릴리스 { $releases }개 중 { $taken }개를 가져와요. qBittorrent가 추가하는 중이에요.
show-detail-feed-holds-nothing = 피드에 아직 릴리스가 없어요. 맞는 릴리스가 올라오면 자동으로 다운로드돼요.
show-detail-nothing-fits = 피드에 규칙과 맞는 항목이 아직 없어요. 맞는 릴리스가 올라오면 자동으로 다운로드돼요.
show-detail-complete = 완비
show-detail-open-in-library = 라이브러리에서 열기
show-detail-feed-finds-nothing = 이 피드에서 찾은 게 없어요
show-detail-feed-empty-query = { $source }에서 “{ $query }”를 검색하지만 결과가 없어서, 새 항목이 규칙과 맞을 수 없어요. 보통 검색어를 줄이면 결과가 나와요. 뺀 단어는 대신 규칙에 남겨 둘 수 있어요.
show-detail-feed-empty = { $source }에서 검색하지만 결과가 없어서, 새 항목이 규칙과 맞을 수 없어요. 보통 검색어를 줄이면 결과가 나와요. 뺀 단어는 대신 규칙에 남겨 둘 수 있어요.
show-detail-feed-empty-earlier = qBittorrent에는 이 피드의 이전 버전이 찾은 항목이 아직 보여요.
show-detail-repairing = 복구 중
show-detail-repair = 복구
show-detail-unsubscribe = 구독 해지
show-detail-remove-torrents =
    { $count ->
       *[other] 토렌트 { $count }개 제거
    }
show-detail-searches = 검색어
show-detail-quoted = “{ $words }”
show-detail-whole-feed = 피드 전체
show-detail-from = 소스
show-detail-rule = 규칙
show-detail-rule-unfollowable = 새 에피소드를 받을 수 없어요: 소스가 검색에는 응답하지만 피드가 없어요
show-detail-rule-active = 활성
show-detail-keeps = 포함
show-detail-keeps-value = “{ $words }”가 들어간 릴리스
show-detail-drops = 제외
show-detail-drops-value = { $words }가 들어간 릴리스
show-detail-or = { $first } 또는 { $second }
show-detail-last-took = 마지막으로 받은 항목
show-detail-saves-to = 저장 위치
show-detail-folder = 폴더
show-detail-in-the-feed = 피드 내용
show-detail-feed-reading = 피드 읽는 중.
show-detail-feed-is-empty = 피드가 비어 있어요.
show-detail-read-again = 다시 읽기
show-detail-seeders =
    { $count ->
       *[other] 시더 { $count }
    }
show-detail-download = 다운로드
show-detail-torrents = 토렌트
show-detail-torrents-waiting = 규칙이 가져온 항목을 qBittorrent가 추가하기를 기다리는 중이에요.
show-detail-torrents-none = 클라이언트에 이 폴더의 토렌트가 없어요.
show-detail-episode-code = S{ $season }E{ $number }
show-detail-source-host = { $source } ({ $host })

## SeriesPage.qml

series-trackers-both = { $first }와(과) { $second }
series-count-cleared = 에피소드 수를 지웠어요
series-count-set = 에피소드 { $count }개로 설정
series-held-one-undated = { $first }화 날짜 미정
series-held-range-undated = { $first }~{ $last }화 날짜 미정
series-held-one-due = { $first }화 { $when } 공개 예정
series-held-range-due = { $first }~{ $last }화 { $when } 공개 예정
series-held-month-format = yyyy년 M월
series-fix-schedule = 에피소드와 날짜
series-fix-files = 파일
series-fix-rescan-folder = 폴더 다시 스캔
series-fix-match = 매칭
series-find-match = 매칭 찾기
series-rescan-show = 작품 다시 스캔
series-open-in-show-info = 작품 정보에서 열기
series-delete-done =
    { $kind ->
        [film] 영화 { $count }개를 휴지통으로 옮겼어요
        [episode] 에피소드 { $count }개를 휴지통으로 옮겼어요
       *[file] 파일 { $count }개를 휴지통으로 옮겼어요
    }
# $device is the other computer's name
series-delete-done-on =
    { $kind ->
        [film] { $device }에서 영화 { $count }개를 휴지통으로 옮겼어요
        [episode] { $device }에서 에피소드 { $count }개를 휴지통으로 옮겼어요
       *[file] { $device }에서 파일 { $count }개를 휴지통으로 옮겼어요
    }
series-delete-picked =
    { $kind ->
        [film] 영화 { $count }개 선택됨.
        [episode] 에피소드 { $count }개 선택됨.
       *[file] 파일 { $count }개 선택됨.
    }
series-delete-move-picked =
    { $kind ->
        [film] 영화 { $count }개를 휴지통으로 이동
        [episode] 에피소드 { $count }개를 휴지통으로 이동
       *[file] 파일 { $count }개를 휴지통으로 이동
    }
series-delete-move-picked-on =
    { $kind ->
        [film] { $device }에서 영화 { $count }개를 휴지통으로 이동
        [episode] { $device }에서 에피소드 { $count }개를 휴지통으로 이동
       *[file] { $device }에서 파일 { $count }개를 휴지통으로 이동
    }
series-delete-click = 삭제할 파일을 클릭하세요.
series-delete-move = 휴지통으로 이동
series-delete-move-on = { $device }에서 휴지통으로 이동
series-pick-none = 선택 해제
series-pick-all = 모두 선택
series-rescan-started = 다시 스캔 시작됨
series-rated = { $score }점 평가함
series-rated-cleared = 평가를 지웠어요
series-score-not-saved = 점수를 저장하지 못했어요.
series-still-downloading-plays = { $episode }은(는) 아직 다운로드 중이에요. 다운로드가 끝나면 재생돼요.
series-open-downloads = 다운로드 열기
series-format-series = 시리즈
series-tracker-refused = { $tracker }이(가) 업데이트를 거부했어요
series-tracker-refused-why = { $tracker }이(가) 업데이트를 거부했어요: { $why }
series-tracker-check-accounts = { $list }. 설정의 계정에서 연결을 확인하세요.
series-watched-up-to = { $episode }까지 시청함
series-unwatched-from = { $episode }부터 시청 안 함
series-undo = 되돌리기
series-play-downloading = { $number }화 다운로드 중
series-play-downloading-unnumbered = 에피소드 다운로드 중
series-play-continue = 이어 보기
series-play-again = 다시 보기
series-play-continue-episode = { $number }화 이어 보기
series-play-next-season = 다음 시즌 이어 보기
series-play-again-from = { $number }화부터 다시 보기
series-play-episode = { $number }화 재생
series-stop-rewatching = 재시청 중지
series-page-not-tracked = 추적 안 함
series-not-tracked-on-disk =
    { $count ->
       *[other] 추적 안 함, 디스크에 에피소드 { $count }개
    }
series-watched = { $count }화 시청
series-watched-of = { $total }화 중 { $watched }화 시청
series-watched-of-estimate = { $total }+화 중 { $watched }화 시청
series-facts-episodes-estimate =
    { $count ->
       *[other] 에피소드 { $count }개 이상
    }
series-facts-each = 화당 { $runtime }
series-facts-on-disk = 디스크에 { $count }개
series-facts-details = 세부 정보
series-facts-hide-details = 세부 정보 숨기기
series-next = 다음: { $episode }
series-episodes-downloading =
    { $count ->
       *[other] 에피소드 { $count }개 다운로드 중
    }
series-all-watched = 모두 시청함
series-no-poster = 포스터 없음
series-next-season-span = S{ $season } { $span }
series-next-predicted = { $span } { $date } 예상, { $wait } 후
series-next-date-format = M월 d일 (ddd)
series-next-airs =
    { $count ->
       *[other] { $span } 방영: { $wait } 후
    }
series-downloading-episodes =
    { $count ->
       *[other] 에피소드 { $count }개 다운로드 중
    }
series-downloading-film = 다운로드 중
series-count-season-ends = 시즌 { $season }은(는) { $number }화에서 완결
series-count-ends = { $number }화에서 완결
series-count-gave-way = 에피소드 수를 { $count }개로 설정했지만 더 이상 적용되지 않아요
series-count-set-by-you = { $line }, 직접 설정
series-change = 변경
series-get-episodes = 에피소드 받기
series-your-score = 내 점수 { $score }
series-rate = 평가
series-page-average-score = 평균 점수 { $score }
series-page-imdb = IMDb { $score }
series-page-imdb-votes = 투표 { $votes }건
series-page-mal = MyAnimeList { $score }
series-add-to-list = 목록에 추가
series-page-rewatched =
    { $count ->
       *[other] { $count }회 다시 봄
    }
series-your-notes = 내 메모
series-studio = 스튜디오
series-open-anilist = AniList에서 열기
series-open-mal = MyAnimeList에서 열기
series-add-notes = 메모 추가
series-unhide = 숨김 해제
series-show-title-text = 제목을 텍스트로 표시
series-show-logo = 로고 표시
series-hide = 숨기기
series-hidden-toast = { $title }을(를) 여기서 숨겼고, Anibeam이 AniList와 MyAnimeList 동기화를 멈춰요
series-unhidden-toast = { $title }이(가) 다시 보이고, 동기화도 재개돼요
series-quick-fix = 빠른 수정
series-film = 영화
series-film-watched = 시청함
series-film-not-started = 아직 안 봄
series-film-mark-watched = 시청함으로 표시
series-film-mark-unwatched = 안 봄으로 표시
series-episodes = 에피소드
series-extras = 오프닝, 엔딩 외
series-extras-openings = 오프닝
series-extras-endings = 엔딩
series-extras-previews = 예고편
series-extras-specials = 스페셜
series-extras-other = 기타
series-extras-group = { $kind }, { $count }
series-extra-files = 남는 파일
series-synopsis = 줄거리
series-other-titles = 다른 제목
series-less = 접기
series-more = 더 보기
series-match = 매칭
series-naming-title = 매칭되는 이름
series-fix-how-files-read = 파일 읽는 방식 수정
series-characters = 캐릭터
series-related-filling = AniList에서 아직 채우는 중이에요.
series-stills-hide = 썸네일 숨기기
series-stills-show = 썸네일 표시
series-tab-seasons = 시즌 및 관련 작품
series-seasons = 시즌
series-relations = 관련 작품
series-seasons-here = 현재 위치
series-relations-joins = { $title }에 연결됨
series-seasons-none = AniList에 시즌이나 관련 작품이 없습니다
series-tags = 태그
series-hide-spoilers = 스포일러 숨기기
series-spoilers = 스포일러
series-all-tags = 모든 태그
series-tag = { $name }, { $rank }%
series-recommendations = 추천
series-relation-owned = 내 라이브러리
series-relation-unreleased = 미공개
series-relation-on-anilist = AniList에 있음
series-score-saved = 점수 저장됨
series-score-cleared = 점수를 지웠어요

## GetShow.qml

get-show-the-client = 토렌트 클라이언트
get-show-group-batch = { $group } 일괄
get-show-run = { $first }~{ $last }
get-show-episodes =
    { $count ->
       *[other] { $list }화
    }
get-show-episodes-inline =
    { $count ->
       *[other] { $list }화
    }
get-show-sending-to = { $client }에 전송 중
get-show-go =
    { $count ->
       *[other] 에피소드 { $count }개 받기
    }
get-show-go-replace =
    { $count ->
       *[other] 에피소드 { $count }개 받고 교체
    }
get-show-go-subscribe =
    { $count ->
       *[other] 에피소드 { $count }개 받고 구독
    }
get-show-go-replace-subscribe =
    { $count ->
       *[other] 에피소드 { $count }개 받고 교체, 구독
    }
get-show-subscribe = 새 에피소드 구독
get-show-nothing-new = 새로 받을 항목 없음
get-show-pick-episode = 에피소드 선택
get-show-replace-off = 꺼짐. { $episodes }의 선택한 파일은 이미 라이브러리에 있어서 건너뛰어요. 켜면 교체해요.
get-show-replace-on = 새 다운로드가 끝나면 { $episodes }의 기존 파일은 휴지통으로 옮겨져요.
get-show-replace-on-the-way =
    { $count ->
       *[other] { $episodes }을(를) 지금 다운로드 중이에요: 그 다운로드는 취소되고 받은 부분 파일은 휴지통으로 옮겨져요.
    }
get-show-kind-on-demand = 검색할 때 시작
get-show-kind-rss-search = RSS 검색
get-show-kind-rss-feed = RSS 피드
get-show-kind-json-search = JSON 검색
get-show-kind-indexer-search = 인덱서 검색
get-show-ready = 준비됨
get-show-running = 실행 중
get-show-not-running = 실행 안 됨
get-show-switched-off = 꺼짐
get-show-show-releases = 릴리스 보기
get-show-show-releases-on = { $name } 릴리스 보기
get-show-try-again = 다시 시도
get-show-searching = 검색 중
get-show-searching-source = { $name } 검색 중
get-show-searching-elapsed = { $label }, { $seconds }초
get-show-releases =
    { $count ->
       *[other] 릴리스 { $count }개
    }
get-show-releases-covered =
    { $count ->
       *[other] 릴리스 { $count }개, 에피소드 { $total }개 중 { $cover }개 포함
    }
get-show-on-your-list = 내 목록에 있음
get-show-plan-to-watch = 시청 예정
get-show-on-your-list-tip = 목록에 있는 작품이에요
get-show-plan-to-watch-tip = 시청 예정 목록에 추가
get-show-open-series-tip = 작품 페이지: 상세 정보, 에피소드, 재생
get-show-about = 작품 정보
get-show-about-tip = 작품 페이지: 줄거리, 관련 작품, 예고편
get-show-next-in = { $number }화: { $wait } 후
get-show-airing = 방영 중
get-show-finished = 방영 종료
get-show-total-episodes = 에피소드 { $count }개
get-show-downloading-episodes =
    { $count ->
       *[other] 에피소드 { $count }개 다운로드 중
    }
get-show-downloading-torrents =
    { $count ->
       *[other] 토렌트 { $count }개 다운로드 중
    }
get-show-in-library = 라이브러리에 있음
get-show-not-in-library = 라이브러리에 없음
get-show-downloading = 다운로드 중
get-show-stop-all = 모두 중지
get-show-start-all = 모두 시작
get-show-stop-all-tip = 이 작품의 모든 다운로드 중지. 받은 부분은 남아요
get-show-start-all-tip = 이 작품의 모든 다운로드 다시 시작
get-show-cancel-all = 모두 취소
get-show-cancel-all-tip = 이 작품의 모든 다운로드를 취소하고 받은 부분은 휴지통으로 옮겨요
get-show-sources = 사용 가능한 소스
get-show-check-again = 다시 확인
get-show-check-again-tip = 필요할 때 시작하는 각 제공처가 실행 중인지 물어봐요. 아무것도 시작하지 않아요.
get-show-search-source = { $name } 검색
get-show-release-list = 모든 릴리스를 목록으로
get-show-your-library = 내 라이브러리
get-show-library-on-disk = 디스크에 { $total }개 중 { $have }개
get-show-library-downloading = { $count }개 다운로드 중
get-show-library-nothing = 아직 없음
get-show-row-batch = { $group }, 일괄
get-show-batch-unlisted = 에피소드 목록 없음, 제목 기준 작품 전체, 토렌트 1개
get-show-nothing-new-picked = 새로 선택한 항목 없음
get-show-nothing-picked = 선택한 항목 없음
get-show-pick-provider = 제공처 선택
get-show-plan-line = { $source }의 { $groups }에서 { $episodes }.
get-show-and = { $first }, { $second }
get-show-not-on-host = { $device }에 없음
get-show-host-has =
    { $count ->
       *[other] { $device }에 이미 { $episodes }이(가) 있어요.
    }
get-show-library-has =
    { $count ->
       *[other] 라이브러리에 이미 { $episodes }이(가) 있어요.
    }
get-show-together = 합계
get-show-torrents-unit =
    { $count ->
       *[other] 토렌트
    }
get-show-replace = 이미 있는 에피소드 교체
get-show-sequential = 순서대로 다운로드
get-show-sequential-on = 켜짐: 새 토렌트마다 조각을 처음부터 받아서 앞 에피소드가 먼저 끝나고, 나머지를 받는 동안 볼 수 있어요. 전체적으로는 조금 느려요.
get-show-sequential-off = 꺼짐: 클라이언트가 스웜이 주는 순서대로 조각을 받아요.
get-show-rolling = 미리 받기
get-show-rolling-on = 켜짐: 지금 { $count }화를 다운로드하고, 한 화를 다 보면 다음 화를 시작해요.
get-show-rolling-on-delete = 켜짐: 지금 { $count }화를 다운로드하고, 한 화를 다 보면 다음 화를 시작해요. 본 에피소드는 자동으로 삭제돼요.
get-show-rolling-off = 꺼짐: 선택한 에피소드를 한꺼번에 다운로드해요.
get-show-follow-off = 꺼짐: 새 에피소드는 여기에 빈칸으로 표시되고, 자동으로 다운로드되지 않아요.
get-show-follow-no-feed = { $source }에는 구독할 피드가 없어서 새 에피소드가 자동으로 다운로드되지 않아요.
get-show-follow-pick-group = 먼저 그룹을 고르세요: 구독은 그룹 하나와 화질 하나를 따라가요.
get-show-follow-batch-only = 여기서 { $group }에는 일괄 릴리스만 있어서 구독할 개별 에피소드 피드가 없어요.
get-show-follow-on = 켜짐: { $source }의 { $feed } 피드. 새 에피소드가 올라오는 대로 자동으로 다운로드돼요.
get-show-confirm =
    { $count ->
       *[other] { $episodes }을(를) 지금 다운로드 중이에요. 교체하면 그 다운로드가 취소되고 받은 부분 파일은 휴지통으로 옮겨져요.
    }
get-show-confirm-go = 취소하고 교체
get-show-state-error = 오류
get-show-state-files-missing = 파일 없음
get-show-state-stopped = 중지됨
get-show-state-waiting-peers = 피어 기다리는 중
get-show-state-metadata = 메타데이터 가져오는 중
get-show-state-queued = 대기열
get-show-state-checking = 파일 확인 중
get-show-state-allocating = 공간 할당 중
get-show-state-moving = 파일 이동 중
get-show-state-waiting = 대기 중
get-show-a-batch = 일괄
get-show-no-group = 이름에 그룹 없음
get-show-likely = { $source }(으)로 추정
get-show-tracker = 트래커 { $tracker }
get-show-not-known = 아직 모름
get-show-bytes-of = { $size } 중 { $done }
get-show-speed-down = 다운 { $speed }/s
get-show-time-left = { $wait } 남음
get-show-stopping = 중지 중
get-show-starting = 시작 중
get-show-stop = 중지
get-show-start-tip = 다운로드 다시 시작
get-show-stop-tip = 다운로드 중지. 받은 데이터는 남아요
get-show-cancelling = 취소 중
get-show-cancel-tip = 이 다운로드를 취소하고 받은 부분은 휴지통으로 옮겨요
get-show-episode-order = 에피소드 순서대로 다운로드
get-show-episode-order-on = 켜짐: 각 파일의 처음부터 조각을 받아서 앞 에피소드가 먼저 끝나요.
get-show-cube-skipped = { $number }화: 건너뜀
get-show-cube-done = { $number }화: 완료
get-show-cube-percent = { $number }화: { $percent }%
get-show-fact-torrent = 토렌트
get-show-fact-release = 릴리스
get-show-fact-from = 소스
get-show-fact-saving-to = 저장 위치
get-show-span-counting = 세는 중
get-show-span-unknown = { $runs }?
get-show-span-episodes = { $runs }화
get-show-cube-no-release = { $number }화: { $group } 릴리스 없음
get-show-seeders = 시더 { $count }
get-show-cube-on-disk = 이미 디스크에 있음, 클릭하면 교체
get-show-cube-downloading = 다운로드 중, 클릭하면 교체
get-show-extra-complete-series = 전편 합본
get-show-extra-multi-season = 다중 시즌
get-show-extra-ova = OVA
get-show-extra-ovas = OVA
get-show-extra-specials = 스페셜
get-show-extra-movie = 영화
get-show-extra-movies = 영화
get-show-extra-extras = 번외
get-show-extra-ep = { $runs }화
get-show-extra-badge-count = +{ $count }
get-show-extra-badge-more = +더 있음
get-show-other-zero = { $title } 0
get-show-span-note-plus = + { $items }
get-show-extra-count =
    { $count ->
       *[other] + 번외 { $count }개
    }
get-show-extra-videos =
    { $count ->
       *[other] 영상 { $count }개
    }
get-show-extra-episodes-more = { $episodes } + 더 있음
get-show-batch-counting-short = 집계 중…
get-show-plan-also = 이 토렌트에 함께 포함됨
get-show-plan-different-show = 다른 작품
get-show-plan-whole-torrent = 전체 토렌트
get-show-plan-videos-unit =
    { $count ->
       *[other] 영상
    }
get-show-plan-other-summary = 이 토렌트는 { $show }이(가) 아니라 { $other }용이에요.
get-show-plan-other-fallback = 이 작품
get-show-plan-complete-with = 전편 합본({ $items } 포함).
get-show-plan-complete-only = 전편 합본 팩.
get-show-plan-includes = { $items } 포함.
get-show-plan-items = { $items }.
get-show-plan-extra-beyond =
    { $count ->
       *[other] 이 에피소드 외에 번외 영상 { $count }개가 있어요.
    }
get-show-go-other = { $title } 받기
get-show-go-other-batch = { $title } 일괄 받기
get-show-go-more-count = { $base } + { $count }개 더
get-show-go-more = { $base } + 더 있음

## TorrentRow

torrent-row-state-downloading = 다운로드 중
torrent-row-state-stalled = 정체됨
torrent-row-state-metadata = 메타데이터 가져오는 중
torrent-row-state-queued = 대기열
torrent-row-state-stopped = 중지됨
torrent-row-state-done = 완료
torrent-row-state-seeding = 시딩 중
torrent-row-state-checking = 확인 중
torrent-row-state-moving = 이동 중
torrent-row-state-error = 오류
torrent-row-state-files-missing = 파일 없음
torrent-row-state-making-room = 공간 확보 중
torrent-row-state-finding-peers = 피어 찾는 중
torrent-row-state-waiting = 대기 중
torrent-row-done-of-size = { $size } 중 { $done }
torrent-row-speed-down = 다운 { $speed }/s
torrent-row-speed-up = 업 { $speed }/s
torrent-row-time-left = { $time } 남음
torrent-row-seeders =
    { $count ->
       *[other] 시더 { $count }
    }
torrent-row-rolling = 미리 받기, { $total }화 중 { $next }~{ $through }화
torrent-row-stop = 중지
torrent-row-seed = 시딩

## SourceRow

source-row-counts = 작품 { $count }개
source-row-counts-movies =
    { $movies ->
       *[other] 작품 { $count }개, 영화 폴더 { $movies }개
    }
source-row-unavailable = 사용할 수 없음
    .tip = Anibeam이 이 폴더에 접근할 수 없어요. 연결되지 않았거나 마운트되지 않은 드라이브에 있다면 연결하세요. Anibeam이 다시 찾아요. 옮겼다면 여기서 제거하고 새 위치를 추가하세요.
source-row-rescan = 다시 스캔
source-row-remove-question = { $name }과(와) 작품 { $count }개, 그 기록을 제거할까요?

## StartSourceSheet

start-source-title = { $name }용 { $service }을(를) 시작할까요?
start-source-busy = { $service } 시작 중. 응답하면 { $name }이(가) 켜져요. 최대 1분 걸릴 수 있어요.
start-source-body = { $service }은(는) Anibeam 대신 { $name }을(를) 검색하는 서비스예요. 시작하면 이 컴퓨터의 백그라운드에서 실행되고, Anibeam을 닫아도 계속 실행돼요.
start-source-starting = 시작 중

## SearchProgress

search-progress-why-slow = 지금 { $endpoint }의 응답이 느려요.
search-progress-searching = 검색 중
search-progress-seconds = { $seconds }초
search-progress-try = { $endpoint } 시도

## ReleaseTable

release-table-col-release = 릴리스
release-table-col-group = 그룹
release-table-col-res = 해상도
release-table-col-rip = 소스
release-table-col-ep = 화
release-table-col-size = 크기
release-table-col-seeders = 시더
release-table-col-leechers = 리처
release-table-col-downloads = 다운로드
release-table-col-released = 공개일
release-table-tick-all = 모든 릴리스 선택
release-table-untick-all = 모든 릴리스 선택 해제
release-table-on-disk = 디스크에 있음
release-table-other-on-disk = 다른 릴리스 있음
release-table-season-batch = 시즌 { $season } 일괄
release-table-batch = 일괄
release-table-via = { $source }에서
release-table-season-episode = S{ $season } { $episode }
release-table-episode-range = { $first }-{ $last }
release-table-date-format = yyyy년 M월 d일 HH:mm
release-table-download = 다운로드
release-table-more = 외 { $count }개. 다른 항목을 먼저 보려면 목록을 좁히거나 정렬하세요.
release-table-pick = 이 릴리스 선택

## DownloadsPage

downloads-title = 다운로드
downloads-builtin-client = 내장 클라이언트
downloads-start-done = { $name }이(가) 실행 중이고 켜져 있어요
downloads-disk-film = 영화
downloads-disk-watched = { $size } 시청함
downloads-disk-all-watched = 모두 시청함
downloads-delete-watched-menu =
    { $count ->
       *[other] 시청한 모든 에피소드: { $count }개, { $size }
    }
downloads-delete-finished-menu =
    { $count ->
       *[other] 다 본 모든 완결 작품: { $count }개, { $size }
    }
downloads-titles-and = { $list }, { $last }
downloads-titles-more = { $list } 외 { $count }개
downloads-delete-finished-none = 끝까지 본 완결 작품이 없어요
downloads-delete-watched-none = 디스크에 시청한 항목이 없어요
downloads-delete-finished-heading =
    { $count ->
       *[other] 완결 작품 { $count }개를 삭제할까요? ({ $size })
    }
downloads-delete-finished-base = { $titles }. 완결로 표시됐고 모든 에피소드를 시청한 작품만 해당돼요. 방영 중이거나 확인되지 않은 작품은 남아요. 번외를 포함해 모든 파일이 휴지통으로 옮겨지고, 토렌트는 { $client }에서 제거되므로 다시 다운로드할 수 있어요.
downloads-delete-watched-heading =
    { $count ->
       *[other] 시청한 에피소드 { $count }개를 삭제할까요? ({ $size })
    }
downloads-delete-watched-base = 모든 작품에서 시청한 모든 에피소드예요. 안 본 에피소드와 번외는 남아요. 파일과 자막은 휴지통으로 옮겨지니 되살릴 수 있어요. 토렌트는 { $client }에서 제거되므로 다시 다운로드할 수 있어요.
downloads-move-to-trash = 휴지통으로 이동
downloads-remove-group-torrents =
    { $count ->
       *[other] 토렌트 { $count }개 제거
    }
downloads-run-span = { $from }~{ $to }
downloads-run-pair = { $first }, { $second }
downloads-gap-missing =
    { $count ->
       *[other] { $runs }화 누락
    }
downloads-gap-not-downloaded =
    { $count ->
       *[other] { $runs }화 다운로드 안 됨
    }
downloads-gap-then-not-downloaded = { $runs }화 다운로드 안 됨
downloads-trying-query = { $query } 시도 중
downloads-client-settings = 토렌트 클라이언트 설정
downloads-error-unknown = 문제가 생겼어요. 다시 시도하세요.
downloads-search-all-off = 모든 소스가 꺼져 있어요. 검색하려면 하나를 켜세요.
downloads-turn-on = { $name } 켜기
downloads-search-no-sources = 아직 검색할 소스가 없어요. 설정의 다운로드에서 소스 목록을 추가하세요.
downloads-no-sources = 아직 검색할 소스가 없어요
downloads-search-none-started = 검색을 시작할 수 있는 소스가 없어요. 잠시 후 다시 시도하세요.
downloads-auto-resolution = 가장 높은 화질인 { $resolution }(으)로 좁혔어요
downloads-search-one-failed = { $name } 검색이 실패했어요. 다시 시도하거나 다른 소스를 검색하세요.
downloads-search-all-failed = 검색할 수 있는 소스가 없었어요. 잠시 후 다시 시도하세요.
downloads-narrowing-on = { $name }에서 좁히는 중
downloads-refine-zero = 남는 게 없어지므로 목록을 그대로 둬요.
downloads-refine-no-match = 그 단어와 일치하는 릴리스가 없어요.
downloads-refine-empty = 좁힐 단어를 입력하세요.
downloads-refine-no-change = 바뀌는 게 없어요.
downloads-movie-tick-one = 릴리스 하나를 선택한 뒤 영화로 다운로드를 누르세요.
downloads-group-downloading = 다운로드 중
downloads-group-seeding = 시딩 중
downloads-group-done = 완료
downloads-group-stopped = 중지됨
downloads-group-broken = 파일 없음
downloads-sub-nofeed = 구독 불가
downloads-sub-complete = 완비
downloads-sub-airing = 방영 중
downloads-sub-incomplete = 불완전
downloads-sub-missing = 라이브러리에 없음
downloads-torrents =
    { $count ->
       *[other] 토렌트 { $count }개
    }
downloads-rule-film-on-disk = 영화, 디스크에 있음
downloads-rule-all-here = { $total }화 모두 있음
downloads-rule-next =
    { $predicted ->
        [yes] { $episode }화 { $time } 후 예상
       *[no] { $episode }화 { $time } 후
    }
downloads-rule-next-span =
    { $predicted ->
        [yes] { $episode }~{ $through }화 { $time } 후 예상
       *[no] { $episode }~{ $through }화 { $time } 후
    }
downloads-rule-have-of = { $total }화 중 { $have }화 있음
downloads-rule-have =
    { $count ->
       *[other] 에피소드 { $count }개 있음
    }
downloads-tag-not-downloaded = 다운로드 안 됨
downloads-tag-missing = { $count }개 누락
downloads-tag-n-not-downloaded = { $count }개 다운로드 안 됨
downloads-tag-unknown = 알 수 없음
downloads-speed-down = 다운 { $speed }/s
downloads-time-left = { $time } 남음
downloads-repair-trying = 더 짧은 검색어로 시도 중
downloads-sent-to-client = { $title }을(를) { $client }에 보냈어요
downloads-sent-to-client-adding = { $title }을(를) { $client }에 보냈어요. 아직 추가하는 중이에요.
downloads-files-torrents = 토렌트가 받은 파일
downloads-files-torrents-remote = 토렌트가 받은 파일, { $client }이(가) 삭제
downloads-files-folder-and = { $folder }와(과) { $torrents }
downloads-unsubscribe-heading = { $title } 구독을 해지할까요?
downloads-followed-times = { $count }번 구독 중
downloads-keep-one = 하나만 유지
downloads-keep-heading = { $title } 구독 하나만 유지
downloads-keep-confirm =
    { $count ->
       *[other] 나머지 { $count }개 제거
    }
downloads-unsubscribe-base = 피드와 다운로드 규칙이 { $client }에서 제거되므로 새 에피소드가 다운로드되지 않아요.
downloads-unsubscribe-complete-heading = 완비된 작품 { $count }개의 구독을 모두 해지할까요?
downloads-unsubscribe-complete-base = 피드와 다운로드 규칙이 { $client }에서 제거돼요. 모든 에피소드가 이미 라이브러리에 있어요.
downloads-files-folders-and-torrents = 폴더와 토렌트가 받은 파일
downloads-subscription-stays = { $base } 구독은 유지돼요.
downloads-cancel-heading = { $title }을(를) 취소할까요?
downloads-cancel-group-base =
    { $count ->
       *[other] 다운로드 { $count }개가 멈추고 { $client }에서 제거돼요.
    }
downloads-files-so-far-it = 지금까지 받은 파일
downloads-files-so-far-they = 지금까지 받은 파일
downloads-cancel-download = 다운로드 취소
downloads-keep-downloading = 계속 다운로드
downloads-remove-heading = { $title }을(를) 제거할까요?
downloads-remove-group-base =
    { $count ->
       *[other] 토렌트 { $count }개가 { $client }에서 제거돼요. 아래를 선택하지 않으면 파일은 남아요.
    }
downloads-remove-detail-base =
    { $count ->
       *[other] 토렌트 { $count }개가 { $client }에서 제거돼요. 아래를 선택하지 않으면 파일은 남아요.
    }
downloads-remove-broken-heading = 파일이 없는 작품 { $count }개의 토렌트를 모두 제거할까요?
downloads-remove-broken-base = 토렌트 { $count }개가 { $client }에서 제거돼요. 폴더가 없으므로 파일은 건드리지 않고, 구독은 유지돼요.
downloads-remove-torrent-heading = 이 토렌트를 제거할까요?
downloads-files-it-downloaded = 받은 파일
downloads-cancel-torrent-heading = 이 다운로드를 취소할까요?
downloads-cancel-many-heading =
    { $count ->
       *[other] 다운로드 { $count }개를 취소할까요?
    }
downloads-cancel-many-base = 이 작품의 모든 다운로드가 멈추고 { $client }에서 제거돼요.
downloads-cancel-many-finished = { $base } 완료된 항목({ $count }개)도 { $client }에서 제거되지만 파일은 남아요.
downloads-cancel-all = 모두 취소
downloads-summary-connecting = 연결 중.
downloads-summary-client-on = { $client } { $version } 연결됨.
downloads-summary-client-off = { $client }이(가) 연결되지 않았어요. 설정의 다운로드에서 주소와 비밀번호를 확인하세요.
downloads-summary-native = Anibeam이 소스를 직접 검색해요.
downloads-summary-native-with = Anibeam이 소스를 직접 검색해요. { $client }
downloads-subscribed-as = { $name }(으)로 구독했어요.
downloads-asked-to-subscribe = { $client }에 { $name } 구독을 요청했어요. 아직 설정하는 중이에요.
downloads-repaired =
    { $count ->
       *[other] { $name } 복구: 피드에서 릴리스 { $count }개를 찾았어요
    }
downloads-repaired-keeps =
    { $count ->
       *[other] { $name } 복구: 피드에서 릴리스 { $count }개를 찾았고 규칙은 “{ $term }”을(를) 유지해요
    }
downloads-sent-torrents =
    { $count ->
       *[other] 토렌트 { $count }개를 { $client }에 보냈어요.
    }
downloads-sent-torrents-adding =
    { $count ->
       *[other] 토렌트 { $count }개를 { $client }에 보냈어요. 아직 추가하는 중이에요.
    }
downloads-added-torrents =
    { $count ->
       *[other] 토렌트 { $count }개를 추가했어요.
    }
downloads-trashed-paths =
    { $count ->
       *[other] { $title }의 경로 { $count }개를 휴지통으로 옮겼어요
    }
downloads-show-gone = 그 작품은 더 이상 라이브러리에 없어요
downloads-activity-hide = 활동 숨기기
downloads-activity = 활동
downloads-moving =
    { $count ->
       *[other] 진행 중인 다운로드 { $count }개
    }
downloads-back = 다운로드로 돌아가기
downloads-chip-search-ready = 검색 준비됨
downloads-chip-search-starting = 검색 시작 중
downloads-chip-search-off = 검색 꺼짐
downloads-chip-client-on = { $client } { $version }
downloads-chip-client-off = { $client } 꺼짐
downloads-chip-client-not-connected = { $client }이(가) 연결되지 않았어요. 다시 연결하거나 설정에서 주소를 확인하세요
downloads-chip-client-switch = 클릭해서 클라이언트 전환
downloads-connecting = 연결 중
downloads-reconnect = 다시 연결
downloads-search-placeholder = 작품 또는 릴리스 이름 검색
downloads-search-go-tip = { $names }에서 릴리스 이름 검색
downloads-search-go-off = 모든 소스가 꺼져 있어요.
downloads-suggest-airing =
    { $predicted ->
        [yes] 방영 중, { $episode }화 { $time } 후 예상
       *[no] 방영 중, { $episode }화 { $time } 후
    }
downloads-suggest-airing-span =
    { $predicted ->
        [yes] 방영 중, { $episode }~{ $through }화 { $time } 후 예상
       *[no] 방영 중, { $episode }~{ $through }화 { $time } 후
    }
downloads-suggest-finished = 방영 종료
downloads-suggest-in-library = 내 라이브러리에 있음
downloads-suggest-on-anilist = AniList에 있음, 라이브러리에는 없음
downloads-plan-to-watch = 시청 예정
downloads-suggest-release-search = 대신 { $names }에서 “{ $query }” 릴리스 이름 검색
downloads-key-return = Enter
downloads-magnet-invalid = 이 마그넷 링크는 토렌트를 가리키지 않아요
downloads-magnet-film = 영화로 다운로드
downloads-sources = 소스
downloads-source-hint-starting = 시작 중
downloads-source-hint-down = 실행 안 됨
downloads-source-with-state = { $name }: { $state }
downloads-source-tip-down = { $name }에 필요한 도우미 서비스가 실행 중이 아니에요. 클릭해서 시작하세요.
downloads-source-tip-on = { $name }에서 검색해요. 클릭해서 끄기.
downloads-source-tip-off = 꺼짐. 클릭해서 { $name } 다시 사용.
downloads-source-tip-url = { $tip } { $url }
downloads-check = 확인
    .tip = 필요할 때 시작하는 각 소스가 실행 중인지 물어봐요. 아무것도 시작하지 않아요.
downloads-check-busy = 확인 중
downloads-back-to-grid = 격자로 돌아가기
    .tip = { $title }와(과) 각 제공처가 찾은 항목으로 돌아가요. Esc로도 돌아가요.
downloads-releases-on =
    { $count ->
       *[other] { $name }의 릴리스 { $count }개
    }
downloads-found-searching = 검색 중
downloads-found-failed = 실패
downloads-found-cancelled = 취소됨
downloads-found-retry-tip =
    { $why }
    클릭해서 다시 시도
downloads-facet-groups = 릴리스 그룹
downloads-facet-quality = 화질
downloads-facet-words = 단어
downloads-filters-fewer = 필터 접기
downloads-filters-more = 필터 더 보기({ $count })
downloads-narrow-placeholder = 단어로 좁히기, 제외는 -단어
downloads-best-match = 최적
    .tip = 가장 좋아 보이는 릴리스와 비슷한 것만 남겨요: { $query }
downloads-best-match-none = 여기서 눈에 띄는 릴리스가 없어요
downloads-strip-have-of = 디스크에 에피소드 { $total }개 중 { $have }개
downloads-strip-have =
    { $count ->
       *[other] 디스크에 에피소드 { $count }개
    }
downloads-strip-next =
    { $predicted ->
        [yes] { $episode }화 { $time } 후 예상
       *[no] { $episode }화 { $time } 후
    }
downloads-strip-next-span =
    { $predicted ->
        [yes] { $episode }~{ $through }화 { $time } 후 예상
       *[no] { $episode }~{ $through }화 { $time } 후
    }
downloads-strip-complete = 완비
downloads-strip-line-more = { $disk }, { $more }.
downloads-sentence = { $text }.
downloads-strip-none-on-disk = 이미 가진 에피소드의 릴리스는 없어요.
downloads-strip-on-disk =
    { $count ->
       *[other] 릴리스 { $count }개는 가진 파일 그대로라 디스크에 있음으로 표시했어요
    }
downloads-strip-other-on-disk =
    { $count ->
       *[other] 릴리스 { $count }개는 다른 릴리스로 이미 가진 에피소드예요
    }
downloads-strip-both = { $first }. { $second }.
downloads-tick-missing =
    { $count ->
       *[other] 누락된 에피소드 { $count }개 선택
    }
    .tip = 누락된 에피소드마다 시더가 가장 많은 릴리스를 선택해요
downloads-open-in-library = 라이브러리에서 열기
downloads-not-this-show = 이 작품이 아님
downloads-no-releases = 릴리스 없음
downloads-try-source = { $name } 시도
downloads-ticked =
    { $count ->
       *[other] 릴리스 { $count }개 선택됨
    }
downloads-nothing-ticked = 선택한 항목 없음
downloads-ticked-size = 합계 { $size }.
downloads-tick-all = 모두 선택
downloads-working = 처리 중
downloads-download-ticked =
    { $count ->
       *[other] 릴리스 { $count }개 다운로드
    }
downloads-download-shown = 표시된 { $count }개 다운로드
downloads-download-all = { $count }개 모두 다운로드
downloads-download-movie = 영화로 다운로드
    .tip = 선택한 릴리스 하나를 바로 영화 폴더에 저장해요
downloads-subscribe = 구독
downloads-name-placeholder = 첫 릴리스에서 가져옴
downloads-subscribe-search = 이 검색 구독
downloads-subscribe-no-feed = 여기에는 구독할 피드가 없어요
downloads-preview-again = 규칙 다시 보기
downloads-preview-show = 만들어질 규칙 보기
downloads-preview-from = 소스: { $host }
downloads-preview-from-named = 소스: { $host } ({ $name })
downloads-preview-must = 포함해야 함: { $terms }
downloads-preview-must-not = 포함하면 안 됨: { $terms }
downloads-lens-gaps-count = 라이브러리 누락  { $count }
downloads-lens-airing-count = 방영 중  { $count }
downloads-lens-following-count = 구독 중  { $count }
downloads-lens-downloaded-count = 받은 항목  { $count }
downloads-nothing-missing = 빠진 파일이 없어요
downloads-need-files =
    { $count ->
       *[other] 다운로드 { $count }개의 파일이 없어요
    }
downloads-need-errors =
    { $count ->
       *[other] 다운로드 { $count }개가 오류로 중지되었습니다
    }
downloads-need-show = 보기
downloads-lens-airing-none = 라이브러리에 방영 중인 작품이 없어요
downloads-airing-now = 방영 중
downloads-lens-following = 구독 중
downloads-card-next =
    { $predicted ->
        [yes] { $episode }화 { $time } 후 예상
       *[no] { $episode }화 { $time } 후
    }
downloads-card-next-span =
    { $predicted ->
        [yes] { $episode }~{ $through }화 { $time } 후 예상
       *[no] { $episode }~{ $through }화 { $time } 후
    }
downloads-rules-error = Anibeam이 구독을 읽지 못했어요. 잠시 후 다시 시도하세요.
downloads-removing-to-go = 제거 중, { $count }개 남음
downloads-unsubscribe-all = { $count }개 모두 구독 해지
downloads-unsubscribe = 구독 해지
downloads-no-rules = 구독 없음
downloads-search = 검색
downloads-usage-watched = 시청함
downloads-usage-not-watched = 미시청
downloads-deleting = 삭제 중
downloads-delete-watched = 시청한 항목 삭제
downloads-delete-watched-frees = 시청한 { $size } 삭제
downloads-remove-all = { $count }개 모두 제거
downloads-on-disk = 디스크
downloads-nothing-downloaded = 받은 항목 없음
downloads-client-off-title = { $client }이(가) 연결되지 않았어요
downloads-connect-again = 다시 연결
downloads-view-grid = 격자
downloads-view-list = 목록
downloads-chip-subscribed = 구독 중
downloads-speed-up = 업 { $speed }/s
downloads-broken-some = 파일 없음 { $count }개
downloads-tag-watched = 시청함

## PlayerDelays.qml

player-delays-title = 지연
player-delays-subtitles = 자막
player-delays-audio = 오디오
player-delays-subtitles-earlier = 자막 0.1초 빠르게
player-delays-subtitles-later = 자막 0.1초 느리게
player-delays-audio-earlier = 오디오 0.1초 빠르게
player-delays-audio-later = 오디오 0.1초 느리게
player-delays-reset = 다음 파일까지 0으로 초기화
player-delays-none = 지연 없음

## TrackPicker.qml

track-picker-off = 끔

## RollControls.qml

roll-controls-window = { $ahead }화 미리 받기: { $total }화 중 { $next }~{ $through }화
roll-controls-window-watched = { $ahead }화 미리 받기: { $total }화 중 { $next }~{ $through }화, { $watched }화 시청
roll-controls-more = { $count }화 더 받기
roll-controls-more-tip = 다음 에피소드를 지금 다운로드해요. 따라잡으면 미리 받기가 다시 시작돼요.
roll-controls-fewer-tip = 미리 받을 화수 하나 줄이기
roll-controls-ahead = { $count }화 앞
roll-controls-further-tip = 미리 받을 화수 하나 늘리기
roll-controls-all = 모두 받기
roll-controls-all-tip = 미리 받기를 멈추고 남은 에피소드를 모두 다운로드
roll-controls-all-question = 남은 에피소드 { $count }개를 모두 다운로드할까요?

## PlayerChrome.qml

player-chrome-delays = 자막 및 오디오 지연
player-chrome-audio = 오디오 트랙
player-chrome-subtitles = 자막
player-chrome-subtitles-off = 자막 끔
player-chrome-casting-to = { $device }(으)로 캐스트 중
player-chrome-cast = TV로 캐스트
player-chrome-mark-watched = 시청함으로 표시
player-chrome-shortcuts = 키보드 단축키
player-chrome-fullscreen = 전체 화면
player-chrome-exit-fullscreen = 전체 화면 종료
player-chrome-stay = 유지
player-chrome-skip-intro = 오프닝 스킵
player-chrome-skip-outro = 엔딩 스킵
player-chrome-playing-on = { $device }에서 재생 중
player-chrome-replay = 다시 재생

## CastPage.qml

# Tip of the control panel's button that goes back 10 seconds on the TV
cast-back-10 = 10초 뒤로
# Tip of the control panel's button that goes forward 10 seconds on the TV
cast-forward-10 = 10초 앞으로
# Once casting stopped: goes on in this window from where the TV was
cast-play-here = 여기서 재생

## PlayerPage.qml

player-title = 플레이어
player-next = 다음
player-next-season = 다음 시즌
player-extra-no-next = 번외에는 다음 에피소드가 없어요
player-last-episode = 마지막 에피소드예요
player-extra-no-previous = 번외에는 이전 에피소드가 없어요
player-first-episode = 첫 에피소드예요
player-resumed-at = { $time }부터 이어 재생
player-start-over = 처음부터
player-audio-track = 오디오: { $track }
player-subtitles-track = 자막: { $track }
player-subtitles-on = 자막: 켬
player-subtitles-off = 자막 끔
player-no-subtitles = 이 파일에는 자막이 없어요
player-delay-seconds = { $value }초
player-audio-delay = 오디오 지연 { $value }
player-subtitle-delay = 자막 지연 { $value }
player-volume = 볼륨 { $volume }
player-speed = 속도 { $speed }×
player-hold-fast = 누르는 동안 2배속
player-no-chapters = 이 파일에는 챕터가 없어요
player-last-chapter = 마지막 챕터예요
player-chapter = 챕터 { $number }
player-chapter-titled = 챕터 { $number }: { $title }
player-screenshot-saved = Pictures/Anibeam에 저장했어요
player-skipped-intro = 오프닝 건너뜀
player-skipped-outro = 엔딩 건너뜀
player-undo = 되돌리기
player-not-tracked-because = 기록 안 됨: { $reason }.
player-outcome-said = { $tracker }: { $words }
player-outcome-failed = { $tracker } 업데이트 실패
player-outcome-ok = { $tracker } 정상
player-outcome-at = { $tracker } { $progress }화
player-outcome-tracked = 기록됨
player-outcome-not-tracked = 기록 안 됨
player-outcome-could-not-update = 목록을 업데이트하지 못했어요
player-outcome-tracked-list = 기록됨: { $list }
player-outcome-not-tracked-list = 기록 안 됨: { $list }
player-outcome-failed-list = 목록을 업데이트하지 못했어요: { $list }
player-rated = { $score }점 평가함
player-score-failed = 점수를 저장하지 못했어요
player-would-not-play = 이 에피소드를 재생하지 못했어요. 파일이 손상되었거나 없어졌을 수 있어요.
player-get-it-again = 다시 받기
player-frame = { $time }의 프레임 { $number }
player-audio-title = 오디오
player-subtitles-title = 자막
player-cast-to = 캐스트 대상
player-cast-looking = Chromecast와 TV 찾는 중
player-cast-unreachable = TV에 연결하지 못했어요
player-cast-tv = TV
player-cast-stop = { $device } 캐스트 중지
player-cast-connecting = 연결 중
player-cast-loading = 로드 중
player-cast-playing = 재생 중
player-cast-paused = 일시정지
player-cast-finished = 종료
player-cast-stopped = 중지됨
player-cast-device = { $device }, { $kind }
player-rate-prompt = 마지막 에피소드를 기록했어요. 이 작품을 평가할까요?
player-rate = 평가
player-not-now = 나중에
player-rewatching = 재시청 중인가요?

## EndpointReposPanel.qml

endpoint-repos-panel-title = 소스 목록
endpoint-repos-panel-could-not-start = Anibeam이 시작하지 못했어요. 잠시 후 다시 시도하세요.
endpoint-repos-panel-needs-value = { $name }에 값이 필요해요
endpoint-repos-panel-values-of = { $name }의 값
endpoint-repos-panel-asks-again = { $name } 버전 { $version }이(가) 다시 물어봐요
endpoint-repos-panel-needs-fields = 검색하려면 { $fields }이(가) 필요해요.
endpoint-repos-panel-no-longer-offered = 소스 목록에서 더 이상 제공하지 않아요.
endpoint-repos-panel-update-requests-to = 업데이트하면 { $host }에 요청을 보내요.
endpoint-repos-panel-unreadable = 이 소스 목록을 읽지 못했어요. 목록 새로고침을 눌러 다시 시도하세요.
endpoint-repos-panel-checking = 확인 중
endpoint-repos-panel-add = 추가
endpoint-repos-panel-fingerprint = 키 지문  { $fingerprint }
endpoint-repos-panel-saving = 저장 중
endpoint-repos-panel-install = 설치
endpoint-repos-panel-update = 업데이트
endpoint-repos-panel-added-by-you = 직접 추가함
endpoint-repos-panel-version = v{ $version }
endpoint-repos-panel-update-to = v{ $version } 업데이트
endpoint-repos-panel-add-value = 값 추가
endpoint-repos-panel-change = { $fields } 변경
endpoint-repos-panel-asks-for = { $fields }이(가) 필요해요.
endpoint-repos-panel-by-hand = 직접 추가
endpoint-repos-panel-name = 이름
endpoint-repos-panel-refreshing = 새로고침 중
endpoint-repos-panel-refresh = 목록 새로고침
# A source list link (anibeam://add-repo) asks before adding, or says why it adds nothing
endpoint-repos-panel-link-ask = 링크에서 이 소스 목록을 추가할까요?
endpoint-repos-panel-link-no-url = 이 링크에는 소스 목록 주소가 없어요.
endpoint-repos-panel-link-not-a-url = 이 링크의 소스 목록 주소를 읽지 못했어요.
endpoint-repos-panel-link-not-https = 이 링크의 소스 목록 주소는 https를 사용하지 않아 아무것도 추가하지 않았어요.
endpoint-repos-panel-adult-name = { $name } (18+)

## SourceAttach.qml

source-attach-placeholder = 소스 목록 주소 붙여 넣기
source-attach-what = 소스 목록이란?
source-attach-recent = 이전에 사용함
source-attach-added = { $count ->
    [one] { $name } 추가됨: 소스 { $count }개 켜짐.
   *[other] { $name } 추가됨: 소스 { $count }개 켜짐.
}
source-attach-added-none = { $name } 추가됨. 새로 켤 소스가 없어요.
source-attach-waiting = { $count ->
    [one] { $names }에는 먼저 값이 필요해요.
   *[other] { $names }에는 먼저 값이 필요해요.
}
source-attach-fill-in = 입력

## ScheduleSheet.qml

schedule-episodes-range = { $first }~{ $last }화
schedule-day-format = yyyy년 M월 d일 (ddd)
schedule-month-format = yyyy년 M월
schedule-tile-day-format = M월 d일
schedule-tile-month-format = yyyy년 M월
schedule-some-time-in = { $year }년 중
schedule-no-date-yet = 날짜 미정
schedule-tile-guess = ≈ { $date }
schedule-tile-no-date = 날짜 없음
schedule-tile-last = 마지막
schedule-tile-out = 공개
schedule-ends-at = { $number }화에서 완결
schedule-dated-by-site = { $count }화는 { $site } 날짜
schedule-dated-by-record = { $count }화는 작품 정보 날짜
schedule-set-by-you = { $count }화는 직접 지정
schedule-guessed-weekly = { $count }화는 매주로 추정
schedule-nothing-set = 지정한 것 없음
schedule-saved = 저장됨
schedule-cleared = 방영 일정 메모를 지웠어요
schedule-title = 에피소드와 날짜
schedule-season = 시즌 { $number }
schedule-ask-agent = { $agent }에게 묻기
schedule-done-pasting = 붙여넣기 끝
schedule-paste-list = 목록 붙여넣기
schedule-agent-looking = { $agent }이(가) 날짜를 찾고 있어요. 저장을 누르기 전에는 아무것도 저장되지 않아요.
schedule-agent-stopped = { $agent }이(가) 멈췄어요: { $error }
schedule-stop = 중지
schedule-paste-placeholder = 방영 목록, 표, 게시글 붙여넣기
schedule-show-more = 에피소드 더 보기
schedule-picked-one = { $number }화:
schedule-picked = { $count ->
   *[other] 에피소드 { $count }개:
}
schedule-date-placeholder = 1월 7일, 2027년 3월, 2027년
schedule-set-date = 날짜 지정
schedule-weekly = 매주
schedule-not-last = 마지막 아님
schedule-last-episode = 마지막 화
schedule-clear-date = 날짜 지우기

## ShowPage.qml

show-title = 작품
show-runtime-each = 화당 { $runtime }
show-add-to-list = 목록에 추가
show-moving-to = 이동 중: { $list }
show-moved-to = 이동 완료: { $list }
show-relation-related = 관련
show-relation-format = { $relation }, { $format }
show-no-poster = 포스터 없음
show-reading-anilist = AniList 읽는 중
show-not-in-library = 라이브러리에 없음
show-get-episodes = 에피소드 받기
show-trailer = 예고편
show-forecast = 나와 { $percent }% 일치
show-because-you-watched = 이 작품을 봤기 때문에
show-hidden-loved = 좋아하는 편인 숨은 태그 { $count }개와 맞아요
show-you-gave-it = 내가 준 점수 { $score }
show-story = 줄거리
show-related = 관련 작품
show-recommendations = 추천
show-from-anilist = AniList 제공
show-reading-rest = AniList에서 나머지 읽는 중

## ConnectSheet.qml

connect-connected-to = { $name } 연결됨
connect-connect-to = { $name } 연결
connect-did-not-finish = 로그인을 마치지 못했어요
connect-finish-in-browser = 브라우저에서 마무리하세요
connect-signed-in-anilist = { $account } 계정으로 로그인했어요. 목록은 시청 중 페이지에 있어요.
connect-signed-in-mal = { $account } 계정으로 로그인했어요. 보는 대로 에피소드가 거기에 기록돼요.
connect-page-open = 브라우저에 { $name } 로그인 페이지가 열렸어요. 거기서 Anibeam을 승인하면 이 창은 자동으로 닫혀요.
connect-page-opening = 브라우저에서 { $name } 로그인 페이지를 여는 중이에요.
connect-open-watching = 시청 중 열기
connect-done = 완료
connect-open-again = 로그인 페이지 다시 열기
connect-client-secret = 클라이언트 시크릿
connect-save-try-again = 저장하고 다시 시도
connect-change-client-id = 클라이언트 ID 변경
connect-step-create-anilist = AniList에서 클라이언트 만들기
connect-step-create-mal = MyAnimeList에서 앱 만들기
connect-step-create-anilist-body = AniList 개발자 설정을 열고 새 클라이언트를 만든 뒤, Redirect URL 칸에 이 주소를 그대로 붙여넣으세요.
connect-step-create-mal-body = MyAnimeList API 페이지를 열고 App Type을 "other"로 해서 ID를 만든 뒤, App Redirect URL 칸에 이 주소를 그대로 붙여넣으세요.
connect-open-developer-page = 개발자 페이지 열기
connect-copy-address = 주소 복사
connect-step-paste-id = 앱 ID 붙여넣기
connect-step-paste-id-anilist = AniList에서는 Client ID라고 해요: 새 클라이언트 페이지에 있는 숫자예요.
connect-step-paste-id-mal = MyAnimeList에서는 Client ID라고 해요: 새 앱 페이지에 있는 긴 문자열이에요.
connect-client-id = 클라이언트 ID
connect-client-secret-web = 클라이언트 시크릿(웹 앱만)
connect-step-connect-body = 브라우저가 열리면 { $name }에 로그인하고 Anibeam을 승인하세요.

## SettingsPage

settings-title = 설정
settings-search-placeholder = 설정 검색
settings-needs-attention = 확인 필요
settings-section-library = 라이브러리
settings-section-player = 플레이어
settings-section-accounts = 계정
settings-section-appearance = 모양
settings-section-playback = 재생
settings-section-keys = 키보드
settings-section-downloads = 다운로드
settings-section-tracking = 시청 기록
settings-section-connections = 연결
settings-section-plugins = 플러그인
settings-section-browse = 탐색
settings-section-storage = 데이터 및 저장 공간
settings-section-security = 보안 및 개인정보
settings-section-advanced = 고급
settings-section-about = 정보
settings-section-supporters = 후원자
settings-section-developer = 개발자
settings-results =
    { $count ->
       *[other] 일치하는 설정 { $count }개
    }
settings-results-none = 일치하는 항목 없음

settings-find-folders =
    .words = 폴더 추가 스캔 다시 스캔 제거 소스 경로 컬렉션
settings-find-matching =
    .words = 메타데이터 작품 정보 제공처 anilist tvmaze 순서 매칭
settings-find-hidden-shows =
    .words = 숨김 숨긴 다시 보이기
settings-find-hidden-airing =
    .words = 관심 없음 방영 다시 보이기
settings-find-calendar =
    .words = 캘린더 달력 ics ical 방영 일정 구독
settings-find-anime-lists =
    .words = anilist myanimelist mal 로그인 연결 계정 연결 해제 트래커
settings-find-main-list =
    .words = 진행 카드 기본 트래커
settings-find-sync-now =
    .words = 새로고침 진행 목록 트래커 동기화
settings-find-on-hold =
    .words = 보류 일시정지 비활성 방치 일수
settings-find-language =
    .words = 언어 번역 로케일 영어 한국어
settings-find-title-language =
    .words = 제목 로마자 영어 일본어 이름
settings-find-mode =
    .words = 다크 라이트 시스템 테마 야간 모드
settings-find-theme =
    .words = 색상 색 컬러 터미널 데스크톱 시스템 테마 소스 kitty colour color 구성표 base16 다크 라이트 강조색 하이라이트
settings-find-text-size =
    .words = 글꼴 글자 크게 작게 확대 배율 읽기 접근성
settings-find-density =
    .words = 촘촘 여유 간격 크기 밀도
settings-find-poster-size =
    .words = 카드 작게 중간 크게 포스터 크기
settings-find-grid-display =
    .words = 촘촘 여유 격자 카드 포스터 제목 아래 표시 레이아웃
settings-find-out-now =
    .words = 방영 지금 공개 카드 목록 행 스타일 배너 포스터
settings-find-out-now-cards =
    .words = 방영 지금 공개 격자 열 행 레이아웃
settings-find-reduce-motion =
    .words = 애니메이션 움직임 줄이기 접근성
settings-find-app-icon =
    .words = 로고 아이콘 런처 독 작업 표시줄 창 다크
settings-find-skip-intros =
    .words = 오프닝 op 자동 스킵 건너뛰기 aniskip 챕터
settings-find-skip-outros =
    .words = 엔딩 ed 크레딧 자동 스킵 건너뛰기 aniskip
settings-find-mpv-settings =
    .words = mpv.conf 설정 고급 mpv
settings-find-discord =
    .words = discord 디스코드 rich presence 상태 프로필
settings-find-next-episode =
    .words = 다음 버튼 제목 자동 재생 끝
settings-find-subtitle-languages =
    .words = 언어 트랙 자막
settings-find-audio-languages =
    .words = 언어 트랙 더빙 일본어 오디오
settings-find-start-over =
    .words = 초기화 기본값 자막 스타일
settings-find-size =
    .words = 크기 배율 자막
settings-find-position =
    .words = 높이 여백 위치 자막
settings-find-styled =
    .words = ass 덮어쓰기 강제 스타일
settings-find-font =
    .words = 글꼴 폰트 서체
settings-find-text-colour =
    .words = 색상 글자 색 컬러 colour color
settings-find-outline =
    .words = 윤곽선 테두리 외곽선
settings-find-background =
    .words = 상자 배경 불투명도
settings-find-bold =
    .words = 굵게 두께
settings-find-keys-player =
    .words = 키보드 단축키 키
settings-find-keys-player-around =
    .words = 키보드 단축키 전체 화면 다음 이전 에피소드 뒤로
settings-find-keys-around =
    .words = 키보드 단축키 뒤로 앞으로 오른쪽 클릭 메뉴 전체 화면
settings-find-keys-anywhere =
    .words = 키보드 단축키 키 설정 종료
settings-find-torrent-client =
    .words = qbittorrent 비밀번호 사용자 이름 주소 webui 시드박스 토렌트 클라이언트
settings-find-next-few =
    .words = 미리 받기 롤링 에피소드 앞 삭제 시청 보관 디스크 공간
settings-find-seeding =
    .words = 시드 시딩 업로드 비율 토렌트 방 seed
settings-find-unsubscribe =
    .words = 정리 피드 완결 구독 해지
settings-find-delete-watched =
    .words = 삭제 시청 완료 작품 용량 디스크 공간 정리 휴지통
settings-find-last-search =
    .words = 다운로드 검색어 기억
settings-find-search-sources =
    .words = 엔드포인트 피드 설정 검색 소스
settings-find-source-lists =
    .words = 저장소 repo 엔드포인트 서명 jackett prowlarr 소스 목록
settings-find-share-tailscale =
    .words = 휴대전화 android tailnet 원격 호스트 tailscale 공유
settings-find-stream =
    .words = 스트리밍 재생 캐스트 에피소드 휴대전화 파일
settings-find-devices =
    .words = 신뢰 신뢰함 끄기 차단 기기 tailscale
settings-find-paired =
    .words = 페어링 페어링됨 페어링된 해제 휴대전화 기기 제거 코드
settings-find-back-up =
    .words = 내보내기 백업 파일 json
settings-find-restore =
    .words = 가져오기 복원 파일 json
settings-find-image-cache =
    .words = 포스터 지우기 이미지 디스크 캐시
settings-find-files =
    .words = 데이터베이스 데이터 설정 캐시 폴더 경로 파일
settings-find-help-folders =
    .words = 도움말 폴더 구조 이름 규칙 에피소드 시즌 영화 파일
settings-find-help-else =
    .words = 도움말 설정 온보딩 안내 신고 버그 문제 이슈
settings-find-version =
    .words = 빌드 새로운 기능 변경 내역 버전
settings-find-setup =
    .words = 첫 실행 안내 온보딩 다시 설정
settings-find-updates =
    .words = 안정 버전 nightly 채널 확인 업데이트
settings-find-developer-options =
    .words = 디버그 시간 측정 개발자
settings-find-ratings =
    .words = imdb 크레딧 평점
settings-find-tmdb =
    .words = tmdb themoviedb 크레딧 영화 극장판
settings-find-usage =
    .words = 사용 기록 텔레메트리 분석 통계 전송 내보내기
settings-find-licenses =
    .words = 오픈소스 라이선스 gpl 법적
settings-find-privacy-policy =
    .words = 개인정보 처리방침 법적
settings-find-supporters =
    .words = 후원 기부 patreon ko-fi kofi 스폰서 discord 디스코드
settings-find-time-format =
    .words = 시계 시간 12시간 24시간 형식 am pm
settings-find-date-format =
    .words = 날짜 달력 yyyy mm dd 형식
settings-find-update-after-watching =
    .words = 자동 표시 진행률 업데이트 트래커 시청
settings-find-open-menu-on-add =
    .words = 기록 메뉴 추가 라이브러리 묻기
settings-find-show-airing-time =
    .words = 다음 에피소드 방영 카운트다운 일정 시간
settings-find-show-recommended =
    .words = 추천 작품 탐색 홈 숨기기 표시

## SettingsDownloadsTab

settings-downloads-title = 다운로드
settings-downloads-torrent-trying = { $client } 시도 중.
settings-downloads-torrent-answered = { $client } { $version }에 연결됨.
settings-downloads-torrent-failed = { $client }에 연결되지 않았어요. 위의 주소와 비밀번호를 확인하고 다시 테스트하세요.
settings-downloads-torrent-untried = 아직 시도하지 않았어요.
settings-downloads-password-saved = 이 클라이언트의 비밀번호가 여기에 저장돼 있어요.
settings-downloads-password-anirss = 검색 도우미가 저장한 비밀번호를 쓰고 있어요. 여기에 저장하면 더 이상 의존하지 않아요.
settings-downloads-password-none = 저장된 비밀번호가 없어요. 이 기기에 대해 로그인을 생략하는 클라이언트라면 필요 없어요.
settings-downloads-torrent-title = 토렌트 클라이언트
settings-downloads-which-client = 클라이언트
settings-downloads-pick-for-me = 자동
settings-downloads-my-own = 내 클라이언트
settings-downloads-built-in = 내장
settings-downloads-add-client = 추가
settings-downloads-name = 이름
settings-downloads-name-placeholder = 주소를 따라 이름 지정
settings-downloads-address = 주소
settings-downloads-username = 사용자 이름
settings-downloads-password = 비밀번호
settings-downloads-secret-saved = 저장됨
settings-downloads-secret-unset = 설정 안 됨
settings-downloads-save-to = 저장 위치
settings-downloads-save-to-client = qBittorrent 자체 폴더
settings-downloads-save-to-reset = 초기화
settings-downloads-save-to-pick = 다운로드 저장 위치
settings-downloads-connection = 연결
settings-downloads-details = 세부 정보
settings-downloads-details-torrent = { $client }이(가) 반환한 오류예요.
settings-downloads-test-trying = 시도 중
settings-downloads-test-save = 저장하고 테스트
settings-downloads-test = 테스트
settings-downloads-roll-title = 미리 받기
settings-downloads-roll-big = 긴 작품은 자동으로 미리 받기
settings-downloads-roll-ahead = 미리 받을 화수
settings-downloads-unit-episodes = 화
settings-downloads-roll-over = 이보다 긴 작품 미리 받기
settings-downloads-roll-watched = 시청한 에피소드
settings-downloads-roll-delete = 시청한 에피소드 삭제
settings-downloads-keep-behind = 남겨 둘 시청 에피소드
settings-downloads-seeding-title = 시딩
settings-downloads-seeding-rooms = 함께 보기 방
settings-downloads-disk-title = 디스크 공간
settings-downloads-watched-on-disk = 디스크의 시청한 에피소드
settings-downloads-watched-none = 없음
settings-downloads-subscriptions-title = 구독과 검색
settings-downloads-last-search = 마지막 검색 유지
settings-downloads-prune = 완결 작품 구독 해지
settings-downloads-magnet = 마그넷 링크
settings-downloads-magnet-anibeam = Anibeam이 열어요
settings-downloads-magnet-other = 다른 앱이 열어요
settings-downloads-magnet-none = 여는 앱이 없어요
settings-downloads-magnet-use = Anibeam에서 열기
settings-downloads-unsaved = 저장 안 된 변경 사항
settings-downloads-discard = 취소

## SettingsDeveloperTab

settings-developer-title = 개발자
settings-developer-ms = { $ms } ms
settings-developer-mb = { $mb } MB
settings-developer-seconds = { $seconds }초
settings-developer-switches = 스위치
settings-developer-load-images = 이미지 불러오기
settings-developer-overlay = 페이지 로드 오버레이
settings-developer-hitboxes = 히트박스 오버레이 (F3, G)
settings-developer-read-cache = 라이브러리 읽기 캐시
settings-developer-poster-pool = 백그라운드에서 포스터 미리 불러오기
settings-developer-options = 개발자 옵션
settings-developer-memory = 메모리
settings-developer-memory-unknown = 이 시스템은 앱의 메모리 사용량을 알려 주지 않아요.
settings-developer-in-use = 사용 중
settings-developer-peak = 최대
settings-developer-heap = 힙
settings-developer-files-mapped = 매핑된 파일
settings-developer-threads = 스레드
settings-developer-give-back = 메모리 해제
settings-developer-released = { $before } → { $after }
settings-developer-free-now = 지금 해제
settings-developer-images-total = 시작 이후 이미지
settings-developer-images-total-line = 디코딩 { $decodes }회, 디스크 { $disk }에서 픽셀 { $pixels }, { $ms } ms
settings-developer-loads = 페이지 로드
settings-developer-touring = 측정 중, { $steps }개 중 { $at }번째
settings-developer-tour = 모든 페이지 측정
settings-developer-copy-report = 보고서 복사
settings-developer-col-page = 페이지
settings-developer-col-built = 생성
settings-developer-col-painted = 그리기
settings-developer-col-settled = 안정
settings-developer-col-calls = 호출, 데이터
settings-developer-col-decodes = 디코딩, 시간, 픽셀
settings-developer-col-items = 항목
settings-developer-col-offscreen = 화면 밖 이미지
settings-developer-col-memory = 메모리
settings-developer-load-no-images = { $page }, 이미지 없음
settings-developer-offscreen-of = { $total }개 중 { $offscreen }개
settings-developer-loads-empty = 아무 페이지나 열면 여기에 표시돼요.
settings-developer-load-images-off = { $page }, 이미지 끔
settings-developer-load-frames = 로드하는 동안 프레임 { $frames }개를 그렸고, 가장 긴 프레임 간격은 { $gap }이었어요.
settings-developer-load-frames-timed-out = 로드하는 동안 프레임 { $frames }개를 그렸고, 가장 긴 프레임 간격은 { $gap }이었어요. 15초 동안 이미지를 기다리다 시간이 초과됐어요.
settings-developer-built = 생성
settings-developer-settled = 안정
settings-developer-core-data = 코어에서 받은 데이터
settings-developer-pixels = 디코딩한 픽셀
settings-developer-page-items = 페이지의 항목
settings-developer-cached-images = 이미 메모리에 있는 이미지
settings-developer-calls = 코어 호출, 느린 순
settings-developer-call-cached = { $name }  { $ms } ms  { $size }  캐시됨
settings-developer-call = { $name }  { $ms } ms  { $size }  코어 { $core }, QML까지 { $qml }
settings-developer-decodes = 가장 느린 디코딩
settings-developer-decodes-line = 이미지 스레드에서 연달아 디코딩 { $count }회, 처음부터 끝까지 { $span }. 요청 { $requests }, 이미 디코딩됨 { $cached }, 차단됨 { $blocked }
settings-developer-decode = { $ms } ms  { $srcW }x{ $srcH } → { $w }x{ $h }  { $size }
settings-developer-decodes-none = 디코딩한 것 없음: 모든 이미지가 이미 메모리에 있었어요.
settings-developer-images-were-off = 이미지가 꺼져 있었어요.
settings-developer-scene = 페이지 구성
settings-developer-scene-line = 항목 { $items }개, 창 밖 { $offscreen }개. 텍스트 { $texts }개, 도형 { $shapes }개, 아이콘 { $icons }개. 이미지 { $images }개, 그중 창 밖 { $imagesOffscreen }개가 { $size } 차지
settings-developer-copy-load = 이 로드 복사
settings-developer-tour-title = 모든 페이지, 이미지 켬과 끔
settings-developer-col-built-on = 생성, 이미지 켬
settings-developer-col-built-off = 생성, 이미지 끔
settings-developer-col-settled-on = 안정, 켬
settings-developer-col-settled-off = 안정, 끔
settings-developer-col-decodes-time = 디코딩, 시간
settings-developer-col-data = 데이터
settings-developer-tour-peak = 측정 중 최대 메모리 { $size }
settings-developer-events = 이벤트
settings-developer-event-rate = { $kind } 분당 { $count }회, { $size }
settings-developer-events-filter = 단어, 종류, 단계로 필터
settings-developer-event-plain = { $message }   (일반: { $plain })
settings-developer-copy-events = 이벤트 복사

## SettingsKeysTab

settings-keys-title = 키보드
settings-keys-player = 플레이어에서
settings-keys-player-around = 플레이어 이동
settings-keys-around = 이동
settings-keys-anywhere = 어디서나

## KeyHelp

key-help-title = 키보드 단축키
key-help-group-playback = 재생
key-help-group-navigation = 이동
key-help-group-library = 라이브러리
key-help-key-space = Space / K
key-help-key-left-right = ← / →
key-help-key-ctrl-right = Ctrl+→
key-help-key-backspace = Backspace
key-help-key-up-down = ↑ / ↓
key-help-key-hold = 영상 길게 누르기
key-help-key-page = Page Up / Page Down
key-help-key-home-end = Home / End
key-help-key-escape = Esc
key-help-key-alt-left = Alt+←
key-help-key-alt-right = Alt+→
key-help-key-shift-f10 = Shift+F10
key-help-key-ctrl-k = Ctrl+K
key-help-key-search = / 또는 Ctrl+F
key-help-key-ctrl-f = Ctrl+F
key-help-key-ctrl-space = Ctrl+Space
key-help-key-shift-space = Shift+Space
key-help-key-ctrl-a = Ctrl+A
key-help-key-ctrl-l = Ctrl+L
key-help-key-ctrl-comma = Ctrl+,
key-help-key-ctrl-q = Ctrl+Q
key-help-play-pause = 재생 또는 일시정지
key-help-seek-5 = 5초 이동
key-help-seek-10 = 10초 이동
key-help-skip = 오프닝이나 엔딩 스킵, 또는 90초 이동
key-help-frame-step = 한 프레임 뒤로 또는 앞으로
key-help-speed = 0.25씩 느리게 또는 빠르게
key-help-normal-speed = 보통 속도
key-help-volume = 볼륨 5씩 올리기 또는 내리기
key-help-mute = 음소거
key-help-subtitles-toggle = 자막 켜기/끄기
key-help-subtitle-delay = 자막 지연 100ms 빠르게 또는 느리게
key-help-audio-delay = 오디오 지연 100ms 빠르게 또는 느리게
key-help-hold-speed = 누르는 동안 2배속
key-help-screenshot = Pictures에 스크린샷 저장
key-help-episode = 다음 또는 이전 에피소드
key-help-chapter = 이전 또는 다음 챕터
key-help-start-end = 처음이나 엔딩으로 이동
key-help-fullscreen = 전체 화면
key-help-escape-player = 열린 것 닫기, 전체 화면 종료, 또는 플레이어 나가기
key-help-toggle-list = 이 목록 보기 또는 숨기기
key-help-library-search = 라이브러리와 검색
key-help-search-page = 이 페이지 검색
key-help-activity = 활동
key-help-settings = 설정
key-help-quit = 종료
key-help-forward = 앞으로
key-help-escape-app = 열린 것 닫기, 또는 뒤로
key-help-context-menu = 오른쪽 클릭 메뉴
key-help-pick-card = 카드를 선택해 여러 개에 한꺼번에 적용
key-help-pick-range = 여기까지 모든 카드 선택
key-help-pick-all = 보이는 모든 카드 선택

## SettingsAboutTab

settings-about-title = 정보
settings-about-update-failed = 업데이트를 마치지 못했어요. 다시 시도하거나 릴리스 페이지에서 받으세요.
settings-about-update-ready = { $version } 설치 준비 완료.
settings-about-update-command = { $version } 출시. 다음 명령으로 업데이트하세요: { $command }
settings-about-update-progress = { $headline }, { $detail }
settings-about-update-source = { $version } 출시. 소스로 빌드한 사본이에요: pull 후 다시 빌드하세요.
settings-about-update-elsewhere = { $version } 출시, 이 컴퓨터용 설치 파일은 없어요.
settings-about-version = 버전
settings-about-build = Anibeam { $build }
settings-about-whats-new = 새로운 기능
settings-about-install = { $version } 설치
settings-about-setup = 설정 안내
settings-about-run-setup = 설정 안내 다시 하기
settings-about-updates = 업데이트
settings-about-stable = 안정 버전
settings-about-nightly = Nightly
settings-about-check-now = 지금 확인
settings-about-developer = 개발자 옵션
settings-about-credits = 크레딧
settings-about-usage = 사용 기록
settings-usage-keep = 로컬 사용 기록 남기기
settings-usage-summary = { $days }일, { $events }건
settings-usage-empty = 아직 기록이 없어요
settings-usage-download = 다운로드
settings-usage-filter = 사용 기록 (*.json)
settings-usage-send = 다운로드하고 보내기
settings-usage-clear = 지우기
settings-usage-clear-confirm = 사용 기록을 지울까요?
settings-usage-preview-title = 전송될 내용
settings-usage-preview-send = 한 번 보내기
settings-usage-saved = { $path }에 저장했어요
settings-usage-sent = 사용 기록을 보냈어요. 고마워요.
settings-usage-send-failed = 사용 기록을 보내지 못했어요: { $error }
settings-usage-send-not-started = 보내기를 시작하지 못했어요. 파일은 { $path }에 저장되어 있어요
settings-usage-cleared = 사용 기록을 지웠어요
settings-about-ratings = 평점
settings-about-ratings-helper = 정보 제공: IMDb (https://www.imdb.com). 허가를 받아 사용해요.
settings-about-series-helper = AniList와 TVmaze. 에피소드 정보와 이미지는 AniDB와 TheTVDB 데이터를 사용하는 ani.zip 제공. 스킵 구간은 AniSkip 제공.
settings-about-logos-credit = 투명 로고 제공: fanart.tv
settings-about-tmdb-credit = 이 제품은 TMDB API를 사용하지만 TMDB의 보증이나 인증을 받지 않았어요.
settings-about-contribute = 기여
settings-about-help-contribute = 개발에 기여하기
settings-about-help-translate = 번역 돕기
settings-about-legal = 법적 고지 및 크레딧
settings-about-licenses = 오픈소스 라이선스
settings-about-privacy-policy = 개인정보 처리방침
settings-about-link-website = 웹사이트
settings-about-link-discord = Discord
settings-about-link-github = GitHub
settings-player-title = 플레이어
settings-tracking-title = 시청 기록
settings-tracking-behavior = 동작
settings-tracking-update-after-watching = 시청 후 진행 상황 업데이트
settings-tracking-open-menu-on-add = 라이브러리에 추가할 때 기록 메뉴 열기
settings-tracking-show-airing-time = 다음 에피소드 방영 시간 표시
settings-connections-title = 연결
settings-connections-tailnet-details = Tailnet 주소 및 기기
settings-connections-open-advanced = 고급에서 열기

## SettingsPluginsTab

settings-plugins-title = 플러그인
settings-plugins-empty = 설치된 플러그인 없음
settings-plugins-languages = 언어
settings-plugins-language-progress = { $total }개 중 { $done }개 번역됨
settings-plugins-language-changes =
    { $count ->
       *[other] 단어 { $count }개 변경됨
    }
settings-plugins-language-problems =
    { $count ->
       *[other] 파일에 오류 { $count }개
    }
settings-plugins-open-folder = 언어 폴더 열기
settings-browse-title = 탐색
settings-browse-discovery = 추천 및 탐색
settings-browse-show-recommended = 추천 작품 표시
settings-browse-airing = 방영 중
settings-appearance-datetime = 날짜 및 시간
settings-appearance-time-format = 시간 형식
settings-appearance-date-format = 날짜 형식
settings-appearance-format-system = 시스템
settings-appearance-time-24h = 24시간
settings-appearance-time-12h = 12시간
settings-storage-title = 데이터 및 저장 공간
settings-security-title = 보안 및 개인정보
settings-advanced-title = 고급
settings-advanced-tailnet = Tailnet
settings-supporters-title = 후원자
settings-supporters-ways = Anibeam 후원
settings-supporters-coming-soon = 준비 중
settings-supporters-contact = 커뮤니티
settings-supporters-join-discord = Discord 참여

## SettingsPlaybackTab

settings-playback-title = 재생
settings-playback-skip-intros = 오프닝 스킵
settings-playback-skip-intros-tip = 구간을 알면 오프닝을 저절로 건너뛰어요. 되돌리기 버튼으로 다시 돌아갈 수 있어요.
settings-playback-skip-outros = 엔딩 스킵
settings-playback-skip-outros-tip = 구간을 알면 엔딩곡과 크레딧을 저절로 건너뛰어요. 되돌리기 버튼으로 다시 돌아갈 수 있어요.
settings-playback-name-next = 다음 에피소드 제목 표시
settings-playback-name-next-tip = 끄면 끝부분에 뜨는 다음 에피소드 버튼에 번호만 나와서 스포일러를 피할 수 있어요.
settings-playback-crop-bars = 검은 여백 자르기
settings-playback-crop-bars-tip = 영상에 들어 있는 여백을 덜어 내 화면을 더 넓게 채워요. 실제 화면은 잘리지 않아요.
settings-playback-languages = 언어
settings-playback-subtitle-languages = 자막 언어
settings-playback-subtitle-languages-tip = 각 에피소드는 목록 순서대로 파일에 있는 첫 번째 자막으로 시작해요.
settings-playback-audio-languages = 오디오 언어
settings-playback-audio-languages-tip = 각 에피소드는 목록 순서대로 파일에 있는 첫 번째 음성으로 시작해요.
settings-playback-language-more = 더 보기
settings-playback-language-up = { $language } 위로
settings-playback-language-remove = { $language } 제거
settings-playback-language-files = 파일 { $count }개: { $spellings }
settings-playback-scan = 라이브러리 스캔
settings-playback-scan-tip = 동영상 파일에 어떤 자막과 오디오 언어가 있는지 읽어 와서 고를 수 있게 해요. 파일은 바꾸지 않아요.
settings-playback-scan-stop = 스캔 중지
settings-playback-discord = 보는 작품을 Discord에 표시
settings-playback-discord-check-failed = 지금은 Anibeam이 Discord를 확인하지 못했어요. 잠시 후 다시 시도하세요.
settings-playback-discord-unavailable = 이 빌드에는 Discord 애플리케이션이 없어요.
settings-playback-discord-connected = Discord에 연결됨
settings-playback-discord-not-connected = 연결 안 됨
settings-playback-discord-no-discord = Discord를 찾지 못했어요
settings-playback-discord-refused = Discord가 거부했어요: { $reason }
discord-ask-wants = { $name } 님이 함께하고 싶어 해요
discord-ask-start-room = 방 만들기
discord-ask-let-in = 들여보내기
discord-ask-no = 아니요
settings-playback-discord-blocked = Discord에서 차단됨
room-panel-discord = Discord에서
room-panel-discord-open = 공개
room-panel-discord-invite = 초대 전용
room-panel-control = 재생 제어
room-panel-control-everyone = 모두
room-panel-control-host = 호스트만
room-panel-control-about = 방 전체의 재생, 일시정지, 탐색을 제어할 사람을 정해요
room-panel-control-about-episode = 방에서 볼 에피소드는 언제나 호스트만 고를 수 있어요
settings-playback-advanced = 고급
settings-playback-my-mpv = 내 mpv 설정 사용
settings-playback-no-mpv-conf = mpv 설정 파일이 없어요. mpv.conf에 옵션을 넣은 뒤 켜세요.

## SliderRow

slider-row-spoken-unit = { $name }, 단위 { $unit }
slider-row-readout = { $value } { $unit }

## SettingsAccountsTab

settings-accounts-title = 계정
settings-accounts-syncing = 목록 동기화 중
settings-accounts-synced = 목록 동기화됨
settings-accounts-lists = 애니 목록
settings-accounts-progress = 진행 상황
settings-accounts-main-list = 기본 목록
settings-accounts-local-lists = 이 컴퓨터의 목록
settings-accounts-local-lists-helper = 작품 { $count }개의 상태나 점수가 여기에만 있어요.
settings-accounts-nothing-to-move = 옮길 항목 없음
settings-accounts-sync-now = 지금 동기화
settings-accounts-move-on-hold = 보류로 옮기기
settings-accounts-after-line = 에피소드를 재생하지 않은 일수
settings-accounts-days-unit = 일

## SettingsAccountsTab: the phone app

settings-phone-online = 온라인
settings-phone-offline = 오프라인
settings-phone-untrusted = 이 컴퓨터에 접근 권한 없음
settings-phone-stream = 에피소드 스트리밍
settings-phone-host-service = 호스트 서비스
settings-tailnet-home-network = 홈 네트워크에서 공유
settings-phone-not-running = 실행 안 됨
settings-phone-running = 실행 중
settings-phone-copy-command = 명령 복사
settings-phone-command-copied = 명령 복사됨
settings-phone-nobody = 접근 권한 없음: Tailscale이 이 기기의 사용자를 알려 주지 않았어요
settings-phone-people = 사람
settings-phone-own-profile = 이 컴퓨터의 프로필
settings-phone-person-own-devices =
    { $count ->
        [0] 이 컴퓨터
       *[other] 이 컴퓨터와 기기 { $count }대
    }
settings-phone-person-devices =
    { $count ->
       *[other] 기기 { $count }대
    }
settings-phone-devices = tailnet의 기기
settings-phone-address-copied = 주소 복사됨

## SettingsConnectionsTab: host

settings-host-title = 호스트
settings-computers-title = 컴퓨터
settings-computers-intro = 이 컴퓨터가 라이브러리를 읽는, Anibeam을 실행 중인 다른 컴퓨터입니다. 호스트 설정에 표시된 주소로 추가하세요.
settings-computers-address = 주소 (예: desk:8790)
settings-computers-add = 추가
settings-computers-none = 아직 추가된 컴퓨터가 없습니다.
settings-computers-test = 테스트
settings-computers-testing = 테스트 중…
settings-computers-pair = 페어링
settings-computers-forget = 삭제
settings-computers-forget-question = { $name } 읽기를 중단할까요?
settings-computers-state-unread = 아직 읽지 않음
settings-computers-state-online = 온라인 · 시리즈 { $series }개 · 에피소드 { $episodes }개
settings-computers-state-offline = 연결 안 됨
settings-computers-state-pair-first = 읽으려면 페어링하세요
settings-computers-paired = 페어링됨
settings-computers-unpaired = 보내기와 편집은 페어링 후 가능
settings-computers-test-serving = { $name }이(가) 이 컴퓨터와 시리즈 { $series }개, 에피소드 { $episodes }개를 공유합니다.
settings-computers-test-not-sharing = { $name }이(가) 응답했지만 라이브러리를 공유하지 않습니다: { $reason }
settings-computers-test-needs-pairing = 그 컴퓨터는 페어링 후에만 응답합니다. 먼저 페어링하세요.
settings-computers-test-refused = 그 컴퓨터가 거부했습니다: { $reason }
settings-computers-test-unreachable = 연결할 수 없습니다: { $reason }
settings-computers-test-not-anibeam = Anibeam이 아닙니다: { $reason }
settings-computers-pair-title = { $host }와(과) 페어링
settings-computers-pair-code = { $host }에 이 코드가 표시되는지 확인한 뒤 두 컴퓨터 모두에서 신뢰를 선택하세요.
settings-computers-pair-trust = 신뢰
settings-computers-pair-waiting = { $host }이(가) 이 컴퓨터를 신뢰하기를 기다리는 중…
settings-computers-pair-done = { $host }와(과) 페어링했습니다.
settings-computers-pair-declined = 다른 컴퓨터에서 페어링을 신뢰하지 않았습니다.
settings-computers-pair-failed = 그 컴퓨터와 페어링할 수 없습니다: { $reason }
settings-computers-default = 기본으로 표시
settings-computers-default-line = Anibeam을 열 때 라이브러리와 홈에 표시할 라이브러리입니다.
library-picker-button = 라이브러리 표시
library-picker-title = 표시 중인 라이브러리
library-picker-here = 이 컴퓨터
library-picker-away = 연결 안 됨, 마지막 내용을 표시 중
library-picker-fallback = 다른 라이브러리를 읽을 수 없어 표시 중
settings-host-switch = 다른 기기를 위해 라이브러리 호스트
settings-host-starting = 시작 중
settings-host-stopping = 중지 중
settings-host-failed = 시작하지 못했어요: { $reason }
settings-host-stop-failed = 중지하지 못했어요: { $reason }
settings-host-failed-unknown = 알 수 없는 오류
settings-host-on-while-open = Anibeam이 열려 있는 동안에만 호스트
settings-host-running = 실행 중, 로그아웃 및 재시작 후에도 유지
settings-host-running-session = 로그인한 동안에만 실행 중
settings-host-reach = 시청할 수 있는 기기
settings-host-reach-none = tailnet에 다른 기기가 아직 없어요

## SettingsAboutTab: the questions people ask most

settings-about-help = 도움말
settings-help-folders = 폴더는 어떻게 구성해야 하나요?
settings-help-more = 다른 문제가 있나요?
settings-help-report = 문제 신고

## SettingsPlaybackTab: subtitles

settings-subtitles-title = 자막
settings-subtitles-reset-done = 자막 스타일을 기본값으로 재설정했어요
settings-subtitles-size = 크기
settings-subtitles-position = 위치
settings-subtitles-top = 위
settings-subtitles-middle = 가운데
settings-subtitles-bottom = 아래
settings-subtitles-styled = 스타일 자막
settings-subtitles-styled-tip = 어떤 자막에는 자체 글꼴, 색, 크기가 들어 있어요. 그중 얼마나 그대로 볼지 정해요.
settings-subtitles-as-made = 만든 그대로
settings-subtitles-as-made-tip = 제작자가 만든 모습 그대로 보여 줘요. 위의 내 설정은 적용되지 않아요.
settings-subtitles-size-only = 내 크기
settings-subtitles-size-only-tip = 제작자의 글꼴과 색은 유지하고, 크기와 위치만 내 설정으로 보여 줘요.
settings-subtitles-mine = 내 스타일
settings-subtitles-mine-tip = 대사에는 내 글꼴, 색, 크기를 써요. 화면 속 표지판이나 글자는 만든 그대로 남아요.
settings-subtitles-font = 글꼴
settings-subtitles-font-default = 기본
settings-subtitles-font-search = 글꼴 검색
settings-subtitles-bold = 굵게
settings-subtitles-text-colour = 글자 색
settings-subtitles-outline = 윤곽선
settings-subtitles-outline-colour = 윤곽선 색
settings-subtitles-shadow = 그림자
settings-subtitles-box = 배경 상자
settings-subtitles-start-over = 자막 스타일 재설정
settings-subtitles-reset = 초기화
privacy-hidden-name = 숨김

## SettingsAboutTab: storage and backup

settings-data-backed-up = { $path }에 백업했어요
settings-data-restore-finished = 복원 완료
settings-data-images-removed =
    { $count ->
       *[other] 이미지 { $count }개 삭제됨
    }
settings-data-summary = { $parts }.
settings-data-summary-folders =
    { $count ->
       *[other] 폴더 { $count }개 추가
    }
settings-data-summary-series = 작품 { $count }개 생성
settings-data-summary-matches =
    { $count ->
       *[other] 매칭 { $count }개 적용
    }
settings-data-summary-views = 시청 기록 { $views }개와 완료한 에피소드 { $episodes }개 병합
settings-data-summary-resume-points =
    { $count ->
       *[other] 이어보기 지점 { $count }개 병합
    }
settings-data-summary-accounts =
    { $count ->
       *[other] 목록 계정 { $count }개 가져옴
    }
settings-data-summary-fixes =
    { $count ->
       *[other] 파일 { $count }개에 저장된 수정을 적용했어요.
    }
settings-data-summary-unavailable =
    { $count ->
       *[other] 폴더 { $count }개를 이 컴퓨터에서 찾지 못했어요.
    }
settings-data-summary-left-out = 제외됨: { $fields }.
settings-data-backup = 백업
settings-data-back-up-library = 라이브러리 백업
settings-data-last-written = 마지막 저장 위치: { $path }
settings-data-open-folder = 폴더 열기
settings-data-private = 로그인 정보 포함, 일반 텍스트로 저장
settings-data-restore-from = 백업에서 복원
settings-data-image-cache = 이미지 캐시
settings-data-cache-unmeasured = 이미지 캐시 크기를 측정하지 못했어요
settings-data-cache-size =
    { $count ->
       *[other] 이미지 { $count }개, { $size }
    }
settings-data-cache-empty = 캐시된 이미지 없음
settings-data-remove-images =
    { $count ->
       *[other] 이미지 { $count }개를 삭제할까요?
    }
settings-data-files = Anibeam 파일 위치
settings-data-files-database = 라이브러리 데이터베이스
settings-data-files-data = 데이터
settings-data-files-settings = 설정
settings-data-files-cache = 캐시
settings-data-backup-filter = Anibeam 백업 (*.json)
settings-data-all-files-filter = 모든 파일 (*)
settings-data-backing-up = 백업 중
settings-data-restoring = 복원 중

## SettingsLibraryTab

settings-library-title = 라이브러리
settings-library-not-scanned = 아직 스캔 안 됨
settings-library-scan-nothing-changed = 변경 없음
settings-library-scan-added = { $count }개 추가
settings-library-scan-changed = { $count }개 변경
settings-library-scan-removed = { $count }개 제거
settings-library-scan-in-folder = { $folder }: { $what }
settings-library-tried-first = 1순위
settings-library-tried-second = 2순위
settings-library-tried-third = 3순위
settings-library-tried-fourth = 4순위
settings-library-tried-nth = { $number }순위
settings-library-folders = 폴더
settings-library-rescan-started = 다시 스캔 시작됨
settings-library-load-failed = 폴더를 읽지 못했어요
settings-library-scanned = { $when } 스캔함
settings-library-add-a-folder = 폴더 추가
settings-library-scan-all = 모두 스캔
settings-library-scan-started = 스캔 시작됨
settings-library-matching = 매칭
settings-library-try-first = 먼저 시도
settings-library-check-matches = 매칭 확인
settings-library-show-hidden = 숨긴 작품 보기
settings-library-hidden-from-airing = 방영 중에서 숨긴 작품
settings-library-hidden-from-airing-empty = 아직 없어요
settings-library-show-again = 다시 보이기
settings-hidden-airing-filter = 제목 필터
settings-hidden-airing-ended = 방영이 끝난 작품 { $count }개를 목록에서 뺐어요
settings-library-calendar-feed = 캘린더 속 방영 시간
settings-library-calendar-file = 캘린더 파일
settings-library-path-copied = 경로 복사됨
settings-library-open-folder = 폴더 열기
settings-library-notifications = 알림
settings-library-shows = 작품
settings-library-notify-new = 새 에피소드 알림 받기
settings-library-folder-added = 폴더 추가됨, 스캔 중

## SettingsAppearanceTab

settings-appearance-language = 언어
settings-appearance-title-language = 제목 표시 언어
settings-appearance-series-logos = 제목 대신 로고 표시
settings-appearance-logo-language = 로고 언어
settings-appearance-logo-language-titles = 제목과 동일
settings-appearance-logo-language-english = 영어
settings-appearance-logo-language-japanese = 일본어
settings-appearance-fanart-key = fanart.tv 키
settings-appearance-fanart-key-placeholder = 개인 키
settings-appearance-fanart-key-saved = 키 저장됨
settings-appearance-fanart-key-removed = 키 삭제됨
settings-appearance-title-language-english = 영어
settings-appearance-language-system = 시스템과 동일({ $language })
settings-appearance-text-smaller = 작게
settings-appearance-text-normal = 보통
settings-appearance-text-large = 크게
settings-appearance-text-larger = 더 크게
settings-appearance-text-largest = 최대
settings-appearance-title = 모양
settings-appearance-mode = 모드
settings-appearance-mode-dark = 다크
settings-appearance-mode-light = 라이트
settings-appearance-mode-system = 시스템
settings-appearance-theme-desktop = 데스크톱
settings-appearance-theme = 테마
settings-theme-create = 직접 만들기
settings-theme-edit = 테마 편집
settings-theme-name = 이름
settings-theme-default-name = 내 테마
settings-theme-background = 배경
settings-theme-accent = 강조색
settings-theme-more = 색상 더 보기
settings-theme-surface = 패널
settings-theme-raised = 올라온 패널
settings-theme-lines = 선
settings-theme-text = 글자
settings-theme-text-dim = 흐린 글자
settings-theme-red = 빨강
settings-theme-orange = 주황
settings-theme-yellow = 노랑
settings-theme-green = 초록
settings-theme-teal = 청록
settings-theme-blue = 파랑
settings-theme-purple = 보라
settings-theme-hue = 색조
settings-theme-shade = 밝기와 채도
settings-theme-hex = 색상 코드
settings-theme-delete-ask = { $name }을(를) 삭제할까요?
settings-theme-taken-light = { $name }에는 이미 라이트 버전이 있어요
settings-theme-taken-dark = { $name }에는 이미 다크 버전이 있어요
settings-theme-save-failed = 테마를 저장하지 못했어요
settings-appearance-app-icon = 앱 아이콘
settings-appearance-icon-default = 기본
settings-appearance-icon-default-name = 기본 앱 아이콘
settings-appearance-icon-dark = 다크
settings-appearance-icon-dark-name = 다크 앱 아이콘
settings-appearance-size-motion = 크기와 움직임
settings-appearance-text-size = 글자 크기
settings-appearance-density = 밀도
settings-appearance-density-compact = 촘촘
settings-appearance-density-normal = 보통
settings-appearance-density-comfortable = 여유
settings-appearance-poster-size = 포스터 크기
settings-appearance-poster-small = 작게
settings-appearance-poster-medium = 중간
settings-appearance-poster-large = 크게
settings-appearance-grid-display = 제목
settings-appearance-grid-compact = 포스터 위
settings-appearance-grid-comfortable = 포스터 아래
settings-appearance-out-now = 방영 중 "지금 공개" 스타일
settings-appearance-out-now-cards = 카드
settings-appearance-out-now-list = 목록
settings-appearance-out-now-grid = "지금 공개" 격자 크기
settings-appearance-grid = { $columns } × { $rows }
settings-appearance-motion = 움직임
settings-appearance-motion-full = 전체
settings-appearance-motion-reduced = 줄임

## FeedPage

feed-title = 피드
feed-aired = { $episode } { $when } 방영
feed-downloaded = { $when } 파일 다운로드
feed-section-this-week = 이번 주
feed-section-earlier = 이전
feed-latest-out = 최근 공개 { $when }
feed-section-coming-soon = 공개 예정
feed-this-week-count = 이번 주 { $count }개
feed-section-everything-else = 그 외
feed-out-this-week = 이번 주 공개 { $count }개
feed-nothing-scheduled = 예정된 항목이 아직 없어요.
feed-next = 다음: { $title }, { $countdown } 후
feed-nothing-new = 이번 주에 새 항목이 없어요.
feed-new-this-week =
    { $count ->
       *[other] 이번 주 새 에피소드 { $count }개.
    }
feed-sort-recent = 최근 공개
feed-sort-upcoming = 공개 예정
feed-failed-title = 피드를 불러오지 못했어요
feed-empty-title = 아직 아무것도 없어요
feed-add-folder = 폴더 추가
feed-airing-now = 방영 중

## RecommendedPage

recommended-title = 추천 작품
recommended-ranked-minutes = { $minutes }분 전 순위
recommended-ranked-hours = { $hours }시간 전 순위
recommended-ranked-days = { $days }일 전 순위
recommended-scope-name = 추천 범위
recommended-scope-all = 전체
recommended-scope-library = 라이브러리
recommended-scope-list = 내 목록
recommended-ranking = 순위 매기는 중
recommended-rank-again = 다시 순위 매기기
recommended-no-scores-title = 먼저 작품 몇 개를 평가하세요
recommended-no-list-title = 아직 배울 데이터가 없어요
recommended-never-fitted-title = 작품 순위 매기는 중
recommended-nothing-left-title = 남은 게 없어요

## MoveListsSheet

move-lists-moving =
    { $count ->
       *[other] { $site }(으)로 작품 { $count }개 옮기는 중
    }
move-lists-score = 점수 { $score }
move-lists-title = 목록을 { $site }(으)로 옮기기
move-lists-head-show = 작품
move-lists-head-here = 이 컴퓨터
move-lists-head-tracker = 지금 { $site }
move-lists-nothing = 없음
move-lists-not-on-list = 내 목록에 없음
move-lists-not-now = 나중에
move-lists-move =
    { $count ->
       *[other] 작품 { $count }개 이동
    }

## StatsPage

stats-title = 통계
stats-month-jan = 1월
stats-month-feb = 2월
stats-month-mar = 3월
stats-month-apr = 4월
stats-month-may = 5월
stats-month-jun = 6월
stats-month-jul = 7월
stats-month-aug = 8월
stats-month-sep = 9월
stats-month-oct = 10월
stats-month-nov = 11월
stats-month-dec = 12월
stats-nothing-yet = 아직 없음
stats-ranked-episodes =
    { $count ->
       *[other] { $count }화
    }
stats-empty-title = 아직 본 작품이 없어요
stats-open-library = 라이브러리
stats-hours-watched = 시청 시간
stats-episodes-label =
    { $count ->
       *[other] 에피소드
    }
stats-series-finished = 완주한 작품
stats-none = 없음
stats-busiest-month = 가장 많이 본 달
stats-by-month = 월별
stats-month-hours = { $hours }시간
stats-top-genres = 상위 장르
stats-top-studios = 상위 스튜디오
stats-seasons-watched = 시청한 시즌
stats-most-watched = 가장 많이 본 작품
stats-recap-title = 나의 애니 한 해
stats-recap-hours = 시간
stats-recap-episodes = 에피소드
stats-recap-top-genre = 최다 장르
stats-save-image = 이미지로 저장
stats-save-dialog-title = 요약 저장
stats-save-filter-png = PNG 이미지 (*.png)
stats-recap-saved = 요약을 저장했어요
stats-recap-save-failed = 요약을 저장하지 못했어요
stats-score-distribution = 점수 분포
stats-average-score = 평균 { $score }

## TrackerRow

tracker-row-connected = { $user } 계정으로 연결됨, { $when } 동기화
tracker-row-unknown-user = ?
tracker-row-never = 없음
tracker-row-waiting = 브라우저에서 승인하기를 기다리는 중
tracker-row-not-connected = 연결 안 됨
tracker-row-link = 연결
tracker-row-open-again = 다시 열기
tracker-row-open-again-tip = 로그인 페이지 다시 열기
tracker-row-disconnect = 연결 해제
tracker-row-disconnect-question = { $name } 연결을 해제할까요? 로그인 정보가 삭제돼요.
tracker-row-secret-saved = 이 앱의 클라이언트 시크릿이 저장돼 있어요.
tracker-row-remove-secret = 삭제
tracker-row-secret-removed = 클라이언트 시크릿 삭제됨
tracker-row-add-secret = 클라이언트 시크릿 추가
tracker-row-secret-placeholder = 클라이언트 시크릿
tracker-row-save-connect = 저장하고 연결

## RemoveSheet

remove-unsubscribe-delete = 구독 해지하고 삭제
remove-unsubscribe-torrents = 구독 해지하고 토렌트 제거
remove-unsubscribe = 구독 해지
remove-delete-files = 제거하고 파일 삭제
remove-torrents =
    { $count ->
       *[other] 토렌트 제거
    }
remove-also-torrents =
    { $count ->
       *[other] 토렌트 { $count }개도 제거
    }
remove-also-torrents-keep-files =
    { $count ->
       *[other] 토렌트 { $count }개도 제거하고 파일은 유지
    }
remove-also-trash = { $where }도 휴지통으로 이동
remove-files-default-where = 토렌트가 받은 파일

## NotesSheet

notes-title = 메모
notes-placeholder = 어디까지 봤는지, 누가 추천했는지, 어떤 릴리스를 받을지
notes-over-limit = 한도를 { $count }자 초과

## RecommendationCard

recommendation-card-available = 보유
recommendation-card-open-library = 라이브러리에서 { $title } 열기
recommendation-card-open-anilist = AniList에서 { $title } 열기

## SearchField

search-field-placeholder = 제목 또는 폴더 검색
search-field-hint = / 또는 Ctrl+K
search-field-clear = 검색 지우기

## RecommendedHover

recommended-hover-anilist-score = AniList { $score }
recommended-hover-forecast = { $percent }%
recommended-hover-hidden-tags =
    { $count ->
       *[other] 좋아하는 숨은 태그 { $count }개와 맞아요
    }
recommended-hover-because = 이 작품을 봤기 때문에

## PersonCard

person-card-unknown = 알 수 없음
person-card-role-main = 주연
person-card-role-supporting = 조연
person-card-role-background = 단역
person-card-the-character = 캐릭터
person-card-open = AniList에서 { $name } 열기

## StatusDot

status-dot-on-list = 내 목록: { $status }

## TrackerNudge

tracker-nudge-title = 보는 대로 애니 목록에 에피소드 기록
tracker-nudge-connect-anilist = AniList 연결
tracker-nudge-connect-mal = MyAnimeList 연결
tracker-nudge-not-now = 나중에

## RecommendedCard

recommended-card-spoken = { $title }, 나와 { $percent }% 일치
recommended-card-forecast = { $percent }%
recommended-card-in-library = 라이브러리에 있음

## InlineConfirm

inline-confirm-keep = 유지

## Tokens

tokens-cube-watched-tracked = 시청함, 온라인에 기록됨
    .inline = 시청함, 온라인에 기록됨
tokens-cube-watched-here = 여기서 시청함, 아직 기록 안 됨
    .inline = 여기서 시청함, 아직 기록 안 됨
tokens-cube-on-disk = 디스크에 있음
    .inline = 디스크에 있음
tokens-cube-downloading = 다운로드 중
    .inline = 다운로드 중
tokens-cube-missing = 누락
    .inline = 누락
tokens-cube-error = 오류
    .inline = 오류
tokens-cube-not-downloaded = 다운로드 안 됨
    .inline = 다운로드 안 됨
tokens-cube-not-aired = 아직 방영 안 됨
    .inline = 아직 방영 안 됨
tokens-cube-available = 받을 수 있음
    .inline = 받을 수 있음
tokens-cube-picked = 받을 항목으로 선택됨
    .inline = 받을 항목으로 선택됨
tokens-cube-already-on-disk = 이미 디스크에 있음
    .inline = 이미 디스크에 있음
tokens-cube-no-release = 릴리스 없음
    .inline = 릴리스 없음

## Card

card-not-interested = 관심 없음
card-no-poster = 포스터 없음
card-tag-new = 신규
card-tag-downloading = 다운로드 중
card-tag-hidden = 숨김
place-on-host = { $device }에 있음
place-also-on-host = { $device }에도 있음
place-on-hosts = 컴퓨터 { $count }대에 있음
place-also-on-hosts = 컴퓨터 { $count }대에도 있음
downloads-target = 다운로드 위치
downloads-target-here = 이 기기
frame-send-to-host = { $device }(으)로 보내기
frame-sending-to-host = { $device }(으)로 보내는 중
frame-sent-to-host = { $device }에 진행 상황을 보냈어요
frame-sent-to-host-copied = { $device }에 에피소드와 진행 상황을 복사했어요
send-to-host-title = { $device }(으)로 { $episode } 보내기
send-to-host-progress = 내 진행 상황
send-to-host-copy = 파일 복사
send-to-host-send = 보내기
card-watched-of = { $watched } / { $total }
card-watched-of-estimate = { $watched } / { $total }+
card-watched = { $watched }화 시청
card-files = 파일 { $count }개
card-predicted = 예상 { $time }
card-countdown-days = { $days }일 { $hours }시간
card-countdown-hours = { $hours }시간 { $minutes }분
card-countdown-minutes = { $minutes }분
card-season-span = S{ $season } { $span }
card-episode-next = 다음: { $number }화

## PagePlaceholder

page-placeholder-coming-soon = 준비 중

## ErrorLine

error-line-hide-details = 세부 정보 숨기기
error-line-details = 세부 정보
error-line-details-tip = 무엇이 잘못됐는지 그대로 보여 주고 복사해요
error-line-copied = 복사했어요.

## Readouts (apps/desktop/src/format.rs): times, countdowns and lengths

fmt-just-now = 방금
fmt-now = 지금
fmt-ago = { $span } 전
fmt-in = { $span } 후
fmt-seconds-short = { $n }초
fmt-minutes-short = { $n }분
fmt-hours-short = { $n }시간
fmt-days-short = { $n }일
fmt-months-short = { $n }개월
fmt-years-short = { $n }년
fmt-years-months-short = { $years }년 { $months }개월
fmt-countdown-days = { $d }일 { $h }시간 { $m }분
fmt-countdown-hours = { $h }시간 { $m }분
fmt-countdown-days-seconds = { $d }일 { $h }시간 { $m }분 { $s }초
fmt-countdown-hours-seconds = { $h }시간 { $m }분 { $s }초
fmt-countdown-minutes-seconds = { $m }분 { $s }초
fmt-runtime-minutes = { $m }분
fmt-runtime-hours = { $h }시간
fmt-runtime-hours-minutes = { $h }시간 { $m }분
fmt-episode = 에피소드
fmt-size-b = { $size } B
fmt-size-kb = { $size } KB
fmt-size-mb = { $size } MB
fmt-size-gb = { $size } GB
fmt-size-tb = { $size } TB
fmt-episode-span = { $first }~{ $through }화

## apps/desktop/src/problem.rs: every call error in a person's words, what happened and what to do

problem-report = 다시 시도하세요. 계속 일어나면 활동 로그에서 신고하세요.
problem-try-later = 나중에 다시 시도하세요.
problem-torrent-unreachable = 토렌트 클라이언트가 응답하지 않았어요.
problem-torrent-unauthorized = 토렌트 클라이언트가 로그인을 거부했어요.
problem-torrent-not-running = 토렌트 클라이언트가 실행 중이 아니에요.
problem-torrent-missing = 토렌트 클라이언트가 설치되지 않았어요.
problem-torrent-failed = 토렌트 클라이언트가 그 작업을 하지 못했어요.
problem-downloads-unreachable-next = 실행 중인지, 설정의 다운로드에 있는 주소가 맞는지 확인하세요.
problem-downloads-unauthorized-next = 설정의 다운로드에서 사용자 이름과 비밀번호를 확인하세요.
problem-downloads-not-running-next = 설정의 다운로드에서 시작하세요.
problem-downloads-missing-next = 설정하려면 설정의 다운로드를 여세요.
problem-trash = { -app-name }이(가) 파일을 휴지통으로 옮기지 못했어요.
problem-trash-next = 내 파일인지, 디스크가 읽기 전용이 아닌지 확인하세요.
problem-source-list = 그 소스 목록이 동작하지 않았어요.
problem-source-list-next = 설정의 다운로드, 소스 목록에서 주소를 확인하세요.
problem-remote-unreachable = { $name }이(가) 응답하지 않았어요.
problem-remote-unreachable-next = 사이트가 다운됐을 수 있어요. 나중에 다시 시도하거나 다른 소스를 검색하세요.
problem-remote-unauthorized = { $name }이(가) 키를 거부했어요.
problem-remote-unauthorized-next = 설정의 다운로드, 소스 목록에서 키를 업데이트하세요.
problem-remote-failed = { $name }이(가) 그 작업을 하지 못했어요.
problem-remote-failed-next = 나중에 다시 시도하거나 다른 소스를 검색하세요.
problem-provider-sign-in = { $name }이(가) { -app-name } 로그인을 거부했어요.
problem-provider-sign-in-next = 설정의 계정에서 다시 연결하세요.
problem-provider-turned-away = { $name }이(가) { -app-name }의 접근을 거부했어요.
problem-provider-busy = 지금 { $name }이(가) 바빠요.
problem-provider-busy-next = 1분 기다린 뒤 다시 시도하세요.
problem-provider-no-answer = { $name }이(가) 응답하지 않았어요.
problem-provider-no-answer-next = 인터넷 연결을 확인하고 다시 시도하세요.
problem-provider-trouble = 지금 { $name }에 문제가 있어요.
problem-provider-trouble-next = 몇 분 뒤 다시 시도하세요.
problem-provider-rejected = { $name }이(가) 받아들이지 않았어요.
problem-not-found = { -app-name }이(가) 그 항목을 더 이상 찾을 수 없어요.
problem-not-found-next = 제거됐을 수 있어요. 페이지를 다시 불러와 보세요.
problem-invalid-next = 확인하고 다시 시도하세요.
problem-unavailable = 지금은 그 폴더에 접근할 수 없어요.
problem-unavailable-next = 드라이브를 연결하거나 설정의 라이브러리에서 폴더를 확인하세요.
problem-not-connected = { $tracker }이(가) 연결되지 않았어요.
problem-not-connected-next = 설정의 계정에서 연결하세요.
problem-io = { -app-name }이(가) 파일을 읽거나 쓰지 못했어요.
problem-io-next = 디스크에 공간이 있는지, 내 폴더인지 확인하고 다시 시도하세요.
problem-storage = { -app-name }이(가) 라이브러리를 저장하지 못했어요.
problem-storage-next = 디스크에 공간이 있는지 확인하고 다시 시도하세요.
problem-keyring = 시스템 비밀번호 저장소가 응답하지 않았어요.
problem-keyring-next = 데스크톱 키링의 잠금을 풀고 다시 시도하세요.
problem-unsupported = 여기서는 { -app-name }이(가) 아직 그 작업을 할 수 없어요.
problem-version = 더 새로운 { -app-name }에서 만든 백업이에요.
problem-version-next = 설정의 정보에서 { -app-name }을(를) 업데이트한 뒤 다시 가져오세요.
problem-internal = { -app-name } 내부에서 문제가 생겼어요.
problem-downloading-next = 다운로드가 끝나면 재생돼요.
problem-refused-hidden = 숨긴 작품이에요.
problem-refused-hidden-next = 먼저 작품 페이지에서 숨김을 해제하세요.
problem-refused-no-match = 아직 매칭되지 않은 작품이에요.
problem-refused-no-match-next = 먼저 작품 정보에서 매칭하세요.
problem-refused-not-newer = 목록이 이미 이 에피소드 이후까지 기록돼 있어요.
problem-refused-extra = 에피소드가 아니라 번외 파일이에요.
problem-refused-unmatched = 이 파일은 에피소드와 연결되지 않았어요.
problem-refused-unmatched-next = 작품 페이지의 수정에서 고치세요.
problem-refused-on-disk = 이 컴퓨터에만 있는 파일이에요.

## apps/desktop/src/library_view.rs: the library page's section titles and the one fact under each

library-view-airing = 방영 중
library-view-no-date = 날짜 없음
library-view-type-tv = TV
library-view-type-movies = 영화
library-view-type-extras = OVA, ONA, 스페셜
library-view-type-music = 뮤직
library-view-type-unknown = 알 수 없음
library-view-no-genre = 매칭 안 됨
library-view-state-caught-up = 모두 따라잡음
library-view-state-in-progress = 보는 중
library-view-state-not-started = 시작 안 함
library-view-next-episode = 다음 에피소드: { $span } 후
library-view-in-progress = 보는 중 { $count }개
library-view-not-started = 시작 안 함 { $count }개
library-view-all-watched = 모두 시청함
library-view-on-disk =
    디스크에 { $count ->
       *[other] 에피소드 { $count }개
    }
library-view-dropped-on-disk =
    디스크에 남은 { $count ->
       *[other] 파일 { $count }개
    }

## apps/desktop/src/dbus/notify.rs: the desktop notification for a new episode

notify-episode-out = { $title } { $episode }화가 공개됐어요
notify-click-open = 클릭하면 { -app-name }에서 열려요
notify-click-get = 클릭하면 { -app-name }에서 에피소드를 받아요
notify-get-episodes = 에피소드 받기

## apps/desktop/src/nowplaying.rs: the second line a media widget shows while an episode plays

now-playing-show-episode = { $show }, { $episode }

## apps/desktop/src/dbus/inhibit.rs: why the screen stays on, as the desktop's power panel shows it

inhibit-reason = 에피소드 재생 중

## apps/desktop/src/bridge/door.rs: why a value a page sent cannot be used (an error's detail line)

door-not-a-choice = { $value }은(는) 올바른 선택이 아니에요
door-tokens-op-empty = tokens op에는 tokens가 필요해요
door-not-a-refine-op = { $value }은(는) refine op가 아니에요
door-limit-too-low = 1 이상이어야 해요. 받은 값: { $limit }
door-not-a-torrent-action = { $value }은(는) 토렌트 동작이 아니에요

## apps/desktop/src/bridge/shell.rs: the first-run starter folder and the update notice

shell-starter-folder-failed = { $folder }을(를) 만들지 못했어요: { $error }
shell-update-gone = { -app-name } { $version }은(는) 더 이상 제공되지 않아요
privacy-show-content = 내용 보기
privacy-blurred-content = 숨겨진 내용, 클릭하여 보기
settings-privacy-title = 개인정보
settings-privacy-mode = 개인정보 흐리게 처리
settings-find-privacy =
    .words = 개인정보 프라이버시 스트리머 모드 흐리게 숨기기 이메일 이름 tailscale 기기 ip mac 주소 경로 녹화
downloads-chip-client-private = 연결됨
frame-about-episode = 에피소드 정보
frame-about-file = 파일 정보
frame-about-film = 영화 정보
about-episode-title = 제목
about-episode-file-name = 파일 이름
about-episode-folder = 폴더
about-episode-size = 크기
about-episode-season = 시즌
about-episode-no-season = 없음
about-episode-episode = 에피소드
about-episode-extra = 번외
about-episode-torrent = 토렌트
settings-privacy-off = 표시됨
settings-privacy-on = 흐리게

## Watch together (#846)

onboarding-step-together = 함께 보기
onboarding-step-host = 호스트
onboarding-title-together = 친구와 함께 보기
onboarding-title-host = 다른 기기에서도 보기
onboarding-body-together = 플레이어에서 방을 만들고 코드를 공유하세요. 각자 자기 파일로 에피소드를 재생하고, 재생, 일시정지, 탐색은 모두에게 맞춰져요.
onboarding-ready-together = 함께 보기
onboarding-ready-host = 호스트
onboarding-ready-host-on =
    { $count ->
        [0] 호스트 중, 다른 기기가 아직 없어요
       *[other] 기기 { $count }대에서 시청 가능
    }
onboarding-ready-host-pill = 켜짐
tour-home-title = 홈
tour-home-body = 기본 시작 화면이에요. 보던 작품을 이어 보고 라이브러리를 한눈에 확인하세요.
tour-open-library-title = 라이브러리 열기
tour-open-library-body = 왼쪽 사이드바에서 라이브러리를 클릭해 폴더 안의 작품을 모두 둘러보세요.
tour-library-tools-title = 필터 및 정렬
tour-library-tools-body = 라이브러리를 검색하고, 시청 상태로 걸러내거나 제목, 평점, 최근 활동순으로 정렬하세요.
tour-open-airing-title = 방영 중 확인
tour-open-airing-body = 왼쪽 사이드바에서 방영 중을 클릭해 이번 시즌 일정을 확인하세요.
tour-airing-title = 이번 시즌 방영 중
tour-airing-body = 방영 중인 작품과 예정된 에피소드를 둘러보고 구독할 작품을 고르세요.
tour-open-downloads-title = 다운로드 열기
tour-open-downloads-body = 왼쪽 사이드바에서 다운로드를 클릭해 검색과 구독을 관리하세요.
tour-downloads-title = 다운로드
tour-downloads-body = 소스를 검색하고, 방영 중인 작품을 구독해 자동 다운로드하고, 진행 중인 전송을 확인하세요.
tour-together-title = 함께 보기
tour-together-body = 언제든 친구들과 동기화된 함께 보기 방을 만들거나 참여하세요.
tour-open-settings-title = 설정 열기
tour-open-settings-body = 사이드바 아래의 설정을 클릭해 Anibeam을 원하는 대로 맞추세요.
tour-settings-appearance-title = 모양
tour-settings-appearance-body = 테마, 다크 또는 라이트 모드, 화면 밀도, 언어를 고르세요.
tour-settings-library-title = 라이브러리 폴더
tour-settings-library-body = 애니메이션 폴더를 추가하거나 제거하고 라이브러리 스캔 방식을 관리하세요.
tour-settings-tracking-title = 시청 기록
tour-settings-tracking-body = AniList나 MyAnimeList를 연결하면 시청한 에피소드가 자동으로 동기화돼요.
tour-settings-plugins-title = 플러그인
tour-settings-plugins-body = 언제든 원하는 플러그인으로 Anibeam을 확장하세요. 이제 둘러볼 준비가 됐어요.
tour-click-hint = 강조된 버튼을 클릭하세요 (또는 다음 누르기)
tour-skip = 둘러보기 건너뛰기
tour-next = 다음
tour-done = 확인
settings-about-tour = 둘러보기
settings-about-run-tour = 둘러보기 시작
onboarding-together-you = 나
onboarding-together-code = 방 코드
onboarding-together-episode = 내 작품, 3화
onboarding-together-friend-1 = Sam
onboarding-together-friend-2 = Robin
onboarding-together-name = 방에서 쓸 이름
onboarding-together-in-sync = 동기화됨
onboarding-host-this-computer = 이 컴퓨터
onboarding-host-sharing = Tailscale로 공유 중
onboarding-host-sample-phone = 휴대전화
onboarding-host-sample-laptop = 노트북
onboarding-host-get-tailscale = Tailscale 받기
rail-room = 함께 보기(Ctrl+J)
rail-room-in = 함께 보기 방에 있음(Ctrl+J)
rail-join-room = 방 참여
rail-in-room = 방에 있음
rail-support = Anibeam 후원
rail-support-github-sponsors = GitHub Sponsors
rail-support-kofi = Ko-fi
rail-support-patreon = Patreon
player-chrome-watch-together = 함께 보기
player-chrome-room = 방, { $count ->
   *[other] { $count }명
}
player-chrome-back = 뒤로
player-chrome-previous = 이전 에피소드
player-chrome-no-previous = 이전 에피소드 없음
player-chrome-no-next = 다음 에피소드 없음
player-chrome-play = 재생
player-chrome-pause = 일시정지
player-chrome-next = 다음 에피소드
player-chrome-mute = 음소거
player-chrome-unmute = 음소거 해제
player-chrome-more = 더보기
room-name-empty = 방에서 다른 사람에게 보일 이름을 입력하세요.
room-name-bad = 쓸 수 없는 이름이에요. 1~32자로 정하세요.
room-error-not-found = 그 코드의 방이 없어요. 보낸 사람에게 확인하세요. 방이 닫혔을 수 있어요.
room-error-full = 방이 꽉 찼어요. 방에는 10명까지 들어갈 수 있어요.
room-error-unreachable = 방 서버에 연결하지 못했어요. 연결을 확인하고 다시 시도하세요.
room-error-refused = 방 서버가 요청을 거부했어요. 잠시 후 다시 시도하세요.
room-error-proto = 그 방은 더 새로운 버전의 함께 보기를 써요. 참여하려면 { -app-name }을(를) 업데이트하세요.
room-error-not-in-room = 더 이상 그 방에 있지 않아요. 방을 다시 만들거나 참여하세요.
room-error-bad-code = 방 코드는 K7QM2X처럼 영문자와 숫자 6자예요.
room-error-bad-relay = 설정, 재생의 방 서버가 올바른 웹 주소가 아니에요. 거기서 고친 뒤 다시 시도하세요.
room-error-cannot-fetch = 호스트가 지금은 이 에피소드를 공유할 수 없어요. 호스트가 방에 돌아오면 다시 시도하세요.
room-error-needs-episode = 그 방 서버는 방을 만들려면 에피소드가 있어야 해요. 플레이어에서 만들어 주세요.
room-error-not-host = 재생을 제어할 사람은 호스트만 바꿀 수 있어요.
room-panel-title = 함께 보기
room-panel-close = 닫기
room-panel-reconnecting = 다시 연결 중
room-panel-name-label = 방에서 쓸 이름
room-panel-name-placeholder = 이름
room-panel-name-start = 방 만들기
room-panel-name-join = 방 참여
room-panel-start = 방 만들기
room-panel-join-label = 방 코드
room-panel-join = 참여
room-panel-code-label = 방 코드
room-panel-show-code = 방 코드 표시
room-panel-hide-code = 방 코드 숨기기
room-panel-copy = 링크 복사
room-panel-copy-code = 방 코드 복사
room-panel-qr-plain = 일반 QR 코드 표시
room-panel-qr-soft = 스타일 QR 코드 표시
room-panel-link-copied = 방 링크 복사됨
room-panel-code-copied = 방 코드 복사됨
room-panel-watching = { $series }, { $episode }
room-panel-open-episode = 에피소드 열기
room-panel-people = { $count ->
   *[other] { $count }명
}
room-panel-host = 호스트
room-panel-you = 나
room-panel-ready = 준비됨
room-panel-opening = 여는 중
room-panel-missing = 파일 없음
room-panel-offset = 내 오프셋
room-panel-offset-earlier = 0.5초 빠르게
room-panel-offset-later = 0.5초 느리게
room-panel-seconds = { $value }초
room-panel-suggested = 오프닝 기준 추천: { $offset }
room-panel-use-suggested = 적용
room-panel-leave = 방 나가기
room-panel-paste = 붙여넣고 참여
room-panel-paste-none = 방 코드나 링크가 없어요
room-panel-edit-name = 내 이름 변경
room-panel-leave-question = 나갔다가 돌아오면 더 이상 호스트가 아니에요
room-panel-leave-confirm = 나가기
room-panel-leave-stay = 남기
room-panel-remove = 방에서 제거
room-panel-remove-question = { $name }님을 제거할까요?
room-panel-get-media = 에피소드 받기
room-panel-downloading = 다운로드 중
room-panel-asking = 호스트에게 요청 중
room-panel-searching = 찾는 중
room-panel-failed = 받지 못했어요
room-panel-percent = { $percent }%
room-panel-left = { $time } 남음
room-panel-route-swarm = 호스트 토렌트
room-panel-route-sources = 자체 소스
room-panel-route-seed = 호스트 시드
room-panel-speed = { $speed }/s
room-panel-speed-left = { $speed }, { $left }
room-panel-peers =
    { $count ->
       *[other] 피어 { $count }, 시딩 { $seeds }
    }
room-panel-nothing-picked = 아직 선택한 것이 없어요
room-panel-this-episode = 이 에피소드
room-panel-whole-show = 시리즈 전체
room-panel-next-one = 다음 1개도
room-panel-next-three = 다음 3개도
room-panel-after-this = 이후도 모두
room-panel-more-episodes = 더 많은 에피소드
room-panel-next-one-later = 다음 에피소드
room-panel-next-three-later = 다음 3개
room-panel-after-this-later = 이후 모두
# The host's ready gate (#922): how many in the room have the episode open
room-gate-ready = { $total }명 중 { $ready }명 준비됨, { $percent }%
room-gate-start = 그래도 시작
room-gate-wait = 모두 기다리기
room-gate-waiting = 모두 기다리는 중
player-room-speed = 속도는 방에 맞춰져요
player-room-detach = 방 동기화 해제
player-room-resync = 다시 동기화
player-room-host-controls = 호스트만 재생을 제어해요. 다시 동기화할 때까지 따로 재생돼요.
settings-find-room-name =
    .words = 함께 보기 방 이름 친구
settings-find-room-relay =
    .words = 함께 보기 방 릴레이 서버
key-help-key-ctrl-j = Ctrl+J
key-help-room = 함께 보기
settings-playback-together = 함께 보기
settings-playback-room-name = 함께 보기 방에서 쓸 이름
settings-playback-room-name-placeholder = 이름
settings-playback-room-relay = 방 서버

## Pairing (#557)
pair-ask-wants = { $name }에서 페어링을 요청해요
pair-ask-trust = 신뢰
pair-ask-refuse = 거절
pair-ask-waiting = { $name }의 응답을 기다리는 중이에요. 그 기기에서 신뢰를 누르세요.
pair-ask-paired = { $name } 기기와 페어링했어요
settings-paired-title = 페어링된 기기
settings-paired-none = 페어링된 기기가 아직 없어요
settings-paired-since = { $date }에 페어링됨
settings-paired-unpair = 페어링 해제
onboarding-step-devices = 내 기기
onboarding-title-devices = 휴대전화에서 보기
onboarding-devices-payoff = 이 컴퓨터의 라이브러리 전체를 휴대전화에서 바로 재생해요
onboarding-devices-paired = { $name } 기기와 페어링됨
onboarding-devices-share = 내 기기와 공유
onboarding-devices-step-open = 휴대전화에서 Anibeam을 열고 더보기, 컴퓨터로 들어가세요.
onboarding-devices-step-pair = 거기에 이 컴퓨터의 주소를 입력하고 페어링을 누르세요.
onboarding-devices-step-trust = 양쪽에 같은 코드가 뜨는지 확인하고 둘 다 신뢰를 누르세요.
onboarding-devices-your-phone = 내 휴대전화
onboarding-ready-devices = 내 기기
onboarding-ready-devices-as = { $name } 기기와 페어링했어요.
# Experimental section: profiles (#1785)
settings-section-experimental = 실험
settings-about-experimental = 실험 기능
settings-experimental-profiles = 프로필
settings-experimental-profile-devices =
    { $count ->
        [0] 기기 없음
       *[other] 기기 { $count }대
    }
settings-experimental-profile-no-trackers = 트래커 없음
settings-experimental-owner = 이 컴퓨터의 소유자
settings-experimental-owner-nobody = 선택 안 함
settings-find-experimental =
    .words = 실험 프로필

usage-bar-legend = { $label } { $value }
