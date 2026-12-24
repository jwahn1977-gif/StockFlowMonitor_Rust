# StockFlowMonitor RS (Rust 판) — 개발 기록

> **📢 2026-12-23 클라우드 세션 알림**: 0.9.14 화면 고침 올림, **빌드 안 함** ([타점 목록] 위 현재 상태 줄 · 확인 조건 3 가지 · 보조지표 ADX · ATR · CMF · 백테스트 다음 거래일 시가 + 왕복 비용, `engine.rs` 도 바뀜 - 자세히 Python 판 `dev\NEXT_RELEASE.md` 0.9.14). 판 번호는 0.9.13-RS 그대로 → 빌드할 때 0.9.14 (versionCode 9014) 로 올린다. 손대기 전에 `git pull`.

> **📢 2026-12-14 00:07 옛 PC 알림**: 0.9.13-RS 올림 (APK versionCode 9013 · PC exe). 화면 고침은 Python 판과 같음 (차트 높이 끌기 자동 스크롤 · 표 위 기준 줄 · 마지막 날짜). `dev\build_apk.bat` 줄 끝을 CRLF 로, `.gitattributes` 추가. 자세히 Python 판 `dev\HANDOFF_LG.md` 맨 위. LG 에서 손대기 전에 `git pull`.

파이썬판 StockFlowMonitor v0.9.9 의 화면(`bin\ui\index.html` · `chart.js`)을 그대로 쓰고, 화면이 부르는 기능 65 개를 모두 Rust (Tauri 2) 로 옮긴 판 (0.9.9-RS, API 는 v0.9.7 과 같음).
처음 (v0.9.5, 18 개 기능) 목적은 크기 · 시작 시간 · 계산값을 재서 전체 이전 여부를 정하는 것이었다. 파이썬판은 그대로 둔다 (백업 zip: `StockFlowMonitor\release\_backup\StockFlowMonitor_python_v0.9.5_20261210_source.zip`).

투자 판단 참고용이며 투자 권유가 아닙니다. 주문 기능은 없습니다 — 주문 계산 칸은 계산 · 기록 · 증권사 앱 열기까지 (주문은 증권사 앱에서 직접).

## 폴더

| 폴더 | 내용 |
|---|---|
| `bin\ui` | 화면 (파이썬판 `bin\ui` 사본 + Tauri 연결 두 곳: `ready()` 의 `__TAURI__` 확인, `call()` 의 `invoke("api")`. `chart.js` · `display_controls.js` 는 그대로) |
| `dev\app\src-tauri\gen\android` | 안드로이드 프로젝트 — `MainActivity.kt` 에 화면이 부르는 휴대폰 연결 `window.SFMA` (아래), `AndroidManifest.xml` 에 증권사 앱 `<queries>` |
| `dev\app\src-tauri\src` | Rust 코드 (아래 표) |
| `dev\build_pc.bat` · `dev\build_apk.bat` · `dev\sign_apk.py` | PC exe · APK 빌드 · 서명 |
| `tests` | `core_test.rs` (평단 식 · 타점 시험), `compare_python.py` (파이썬 ↔ Rust 값 비교), `measure_start.ps1` (시작 시간 · 메모리), `cdp_check.mjs` (창 화면 점검) |
| `release` | `StockFlowMonitorRS\StockFlowMonitorRS.exe` · `sfm_cli.exe` · `library\` (0.9.9-RS), `StockFlowMonitorRS_v0.9.9-RS.apk` + 바로 앞 `v0.9.8-RS.apk`, `_backup\` (더 옛 APK · 지난 exe) |
| `work` | 빌드 중간물 (`target`) · 비교 자료 (`cmp_root`) · 기록 |

## Rust 모듈 ↔ 파이썬 원본

| Rust | 파이썬 | 내용 |
|---|---|---|
| `engine.rs` | `sfm_core.py` | 설정 · 일봉 / 투자자 순매수 받기 · 평단 · SMA · OBV · MFI · 타점 · 지금 상태 · 백테스트 · 일봉 3 년 / 주봉 10 년 / 월봉 20 년 시세 (data\<code>_<unit>.json, 10 분) |
| `live.rs` | `sfm_live.py` | 실시간 시세 (시장 KOSPI · KOSDAQ 포함) · 지수 · 분봉 (1 · 3 · 5 · 10 · 30 분) · 분봉 추세 / 타점 |
| `market.rs` | `sfm_market.py` | 종목 매매동향 · 시장 동향 · 순위 · 테마 · 수급 순위 · 거래원 · 공매도 (KRX, 쿠키 세션) · 증시 자금 (금융투자협회) |
| `news.rs` | `sfm_news.py` | 종목 뉴스 · 시황 뉴스 · 공시 목록 / 본문 (스크립트 · 이벤트 속성 지움) · 현재가 창 · 호가창 (상한가 · 하한가 · 호가 단위 · KRX / NXT 체결가 · 중간가) |
| `us.rs` | `sfm_us.py` | 미국 시세 · 지수 · 일봉 · 종목 찾기 · 미국 관심 목록 · 시장 지도 (미국 · 코스피 · 코스닥) · 업종 수급 · 업종 즐겨찾기 |
| `fin.rs` | `sfm_fin.py` | 재무 요약 (네이버) · DART 인증키 (config\dart.json) · 회사 목록 zip / XML · 전체 재무제표 · 주요 계정 18 개 |
| `brief.rs` | `sfm_brief.py` | 일자별 브리핑 (규칙 기반 본문, data\briefing\*.md, Windows 는 CRLF) · AI 설정 (config\ai_keys.json) · AI 해설 (Claude · Gemini · GPT) |
| `alert.rs` | `sfm_alert.py` · `sfm_notify.py` | 알림 · 예약 매매 규칙 (config\alerts.json) · 장중 30 초 감시 스레드 · PC 는 Windows 알림. 주문은 하지 않음 |
| `portfolio.rs` | `sfm_portfolio.py` | 계좌 · 매매 기록 (config\portfolio.json) · 이동평균 평단 · 수수료 / 세금 (library\broker_fees.json, exe 에도 넣음) · 날짜별 손익 이력 · 주문 계산 (계산만) |
| `store.rs` | `sfm_portfolio.drawings_*` | 차트 그림 저장 |
| `calls.rs` | `sfm_app.Api` | 화면 기능 이름 → 기능 (v0.9.7 화면 기능 65 개 전부), 오류 글 꼴도 파이썬 감싸기 규칙 (_mk · _fin · _pf · _alert) 그대로 |
| `py.rs` | — | 파이썬과 같은 결과를 위한 도움 함수: `round` (반은 짝수), `sum()` (Neumaier 보정 합산), `str` · 참거짓, `{:,}` · `%g` · repr, urlencode · json.dumps 꼴, 순서 지키는 스레드 묶음 |
| `net.rs` | `urllib` | 인터넷 받기 (ureq + rustls, ttl 캐시, 쿠키), 비교 시험용 녹화 재생 (`SFM_NET_REPLAY`) |

화면 기능 65 개를 모두 옮겼다 (파이썬판 v0.9.7 기준). 파이썬 `sfm_core.period_key` · `aggregate_rows` 는 파이썬 시험에서만 쓰여 (주 · 월 묶음은 화면 `periodData` 가 함) 옮기지 않았다.

휴대폰 화면 여백 (`MainActivity.kt` `onCreate`, 0.9.9-RS): targetSdk 37 은 화면을 상태 표시줄 · 아래 탐색 막대 밑까지 그리므로 (테마의 `windowOptOutEdgeToEdgeEnforcement` 는 36 부터 무시됨)
파이썬판 `MainActivity.java` 와 같은 방법으로 화면 틀 (`android.R.id.content`) 에 systemBars · displayCutout · ime 여백을 `setPadding`, 바탕 #0F172A, 막대 아이콘은 밝게 (`SystemBarStyle.dark`).

휴대폰 연결 `window.SFMA` (`MainActivity.kt`, 파이썬판 `MainActivity.java` 의 Bridge 와 같은 이름):

| 함수 | 하는 일 |
|---|---|
| `setLandscape(on)` | 차트 [⛶ 전체 화면] 때 가로 (`SENSOR_LANDSCAPE`), 풀면 원래대로 |
| `copyText(text)` | 주문 계산 칸 [증권사 앱 열기] 의 종목 · 수량 · 가격 글을 클립보드에 |
| `openApp(pkgs)` | 쉼표로 이은 패키지 가운데 설치된 첫 증권사 앱을 엶 (매니페스트 `<queries>` 의 SK증권 · 카카오페이 · 하나증권), 없으면 "" |
| `bgState()` · `bgToggle()` | 휴대폰 백그라운드 감시 (`WatchService`) 켜짐 여부 · 켜고 끄기 (0.9.16) |

안드로이드 알림 · 백그라운드 감시는 0.9.16 부터 있다 (아래 0.9.16-RS 절).

## 전체 값 비교 (녹화 · 재생, 2026-12-10 · 12-11)

`tests\compare_full.py` — 파이썬판 고정 사본 (v0.9.6 `work\py096` · v0.9.7 `work\py097`) 의 Api 를 부르며 인터넷 응답을 `work\cmp_full\rec` 에 녹화하고,
Rust (`sfm_cli`) 는 `SFM_NET_REPLAY` 로 녹화만 재생 → 같은 입력 바이트에서 결과 JSON 을 값 · 키 차례까지 비교.
설정 · 계좌 · 알림 · 키는 두 판이 따로 폴더 (`py_root` · `rs_root`) 에서 같은 순서로 부르고 마지막 파일까지 비교.
DART · AI 회사는 시험용 가짜 키 + 만든 응답 (밖에 나가지 않음) — AI 요청 본문도 녹화 열쇠에 들어가 json.dumps 꼴까지 같아야 재생된다.

- v0.9.6 (2026-12-10): **168 / 168 같음** (기능 경우 155 건 + 마지막 파일 13 개), 인터넷 437 번 녹화 · 만든 응답 20 번, Rust 재생 누락 0.
- v0.9.7 (2026-12-11 01:53): **219 / 219 같음** — 화면이 부르는 기능 65 개 전부, 기능 경우 198 건 + 마지막 파일 21 개 (config · config\drawings · data), 인터넷 457 번 녹화 · 만든 응답 20 번, Rust 재생 누락 0.
  더한 경우 45 건: 차트 그림 저장 (없는 키 · 저장 · 읽기 · 한글 / 특수 글자 키 · 500 개 넘음 · null · 빈 목록 지우기), 숨긴 종목 (prefs_set hidden_codes · show_hidden → info), 일봉 3 년 / 주봉 10 년 / 월봉 20 년 · 10 분 캐시 · 틀린 단위 · null,
  지수 띠, 시세 (6 자리만 · 빈 목록 · 글자 · 숫자), 호가창 ETF 069500 · 레버리지 122630 (상 · 하한가 null) · 코스닥 247540,
  계좌 목록, 주문 계산 (매수 · 매도 일부 · 보유보다 많이 · 수량 0 · 모르는 계좌 · 계좌 null · 미국 · 가격 틀림 · 보유 없음) · [기록] · [기록 취소].
- v0.9.8 (2026-12-11 03:22): 파이썬 백엔드는 `sfm_app.py` 의 `VERSION` 한 줄, 화면이 부르는 기능 이름 · 인자 꼴은 v0.9.7 과 같음 (API 문서 14 절 '화면 파일 2 개만')
  → 값 비교는 다시 돌리지 않고 `info` 판 번호 (`0.9.8-RS`) 와 실제 창 점검만: [분 ▾] 펼침 칸 `fixd` 로 보임 · ⚙ 설정 칸 열림 · [1 분] → 장중 감시 1 분봉 2,529 봉 ·
  [시장 동향] 에서 닫힌 관심 종목 서랍 화면 밖 + `visibility:hidden`, 다시 읽을 때 예외 0 (그림 `work\screens\rs098_*.png`).
- v0.9.9 (2026-12-11 05:25): 화면만 바뀜 (차트 ▲ 매수 · ▼ 손절 타점 켜고 끄기 - 범례 · ⚙ '타점' 줄 · 보조지표 맨 위 체크, 일봉 분석 = `sig` · 장중 분봉 = `sig_live` 따로 기억 /
  앱 안 서버 연결 실패 때 읽기 호출 두 번 더 + 한국어 알림 [다시 시도] - Rust 는 `invoke` 라 해당 없음) + 위 휴대폰 화면 여백. 백엔드 · API 같음 → 값 비교는 다시 안 함.
  확인: `info` = `0.9.9-RS`, Rust 창에서 ⚙ '타점' 줄 · 끄면 차트가 바뀌고 범례가 흐려짐 · 다시 켜면 그대로 · 분봉은 따로, APK 의 dex 에 여백 코드 (systemBars · displayCutout · ime · #0F172A) 가 0.9.9-RS 에만 있음.
- v0.9.10 (2026-12-12, LG 노트북): API 하나 더함 `trades_1m` (1 분 단위 체결, 다음 금융 - `news.rs` · `calls.rs`, 파이썬 `sfm_news.trades_1m` 을 옮김) + 화면 [현재가] 체결 칸 · [5 호가 | 10 호가] 단추.
  확인: 파이썬 ↔ `sfm_cli trades_1m` 실제 응답 3 종목 (005930 · 069500 · 035420) × 30 줄 **값 모두 같음** (받은 시각 `time` 만 뺌). compare_full.py 녹화 비교는 다시 안 함 (녹화 자료 `work\` 가 옛 PC 에만 있음).
  빌드 도구는 이 PC 의 `C:\tools` (SFM_TOOLS), JDK 는 `jdk-21*` 폴더를 찾게 배치 고침 (SFM_JDK 로 바꿀 수 있음).
비교 중 고친 것: overview 의 백테스트 키 차례 (serde_json `remove` → `shift_remove`), GPT 응답 content null · choices 빈 목록 처리 (코드 대조에서 발견).

```bash
python -X utf8 -I tests/compare_full.py work/py097 work/target/release/sfm_cli.exe work/cmp_full
```

## 빌드 · 시험 명령

도구: `D:\tools\rust` (rustc 1.100.1), `D:\tools\android` (NDK 28.2.13676358, build-tools 35), `D:\tools\jdk-21.0.12.1+1`. 경로는 배치 파일 안에서만 잡는다 (PATH · 레지스트리 변경 없음, 다른 위치면 `SFM_TOOLS`).

받아 두는 저장소는 C 드라이브에 두지 않는다 — 배치 파일이 같은 창 안에서 잡는 환경 변수:

| 변수 | 값 | 쓰는 곳 |
|---|---|---|
| `SFM_CACHE` | 기본 `<이 폴더>\..\..\work` (= 프로젝트들을 담은 폴더의 `work`, 지금 `D:\RAONX_DEV\JWAHN\Claude\work`). 미리 정하면 그 값 | 아래 두 저장소의 위치 |
| `GRADLE_USER_HOME` | `%SFM_CACHE%\gradle_home_rs` | `build_apk.bat` (Gradle 저장소 · 데몬) |
| `npm_config_cache` | `%SFM_CACHE%\npm-cache` | `build_pc.bat` · `build_apk.bat` (npm) |
| `RUSTUP_HOME` · `CARGO_HOME` | `%SFM_TOOLS%\rust\rustup` · `%SFM_TOOLS%\rust\cargo` | Rust 도구 · crate 저장소 |
| `CARGO_TARGET_DIR` | `<이 폴더>\work\target` | 빌드 중간물 |

배치 파일 밖에서 gradle · npm · cargo · rustup 을 직접 부를 때도 위 값을 그 창 안에서 먼저 잡는다 (안 잡으면 `C:\Users\<사용자>\.gradle` 등에 받아 C 공간을 씀 — 2026-12-10 1.27 GB 사례, KB `tauri-android-gradle-home-on-c-20261210`).

빌드 폴더 `work\target` 크기 관리 (2026-12-10 `target\debug` 5.7 GB 를 지운 뒤):
- `Cargo.toml` 의 `[profile.dev]` 는 `debug = 0` · `incremental = false` (디버그 정보 · 증분 자료를 만들지 않음), `[profile.release]` 는 `debug = false` · `strip = true`.
- 시험 · 값 비교 묶음이 끝나면 `work\target\debug` 를 지운다 (다음 `cargo test` 때 다시 만들어짐). `release` (PC exe · `sfm_cli`) 와 `aarch64-linux-android` (APK) 는 남긴다.
- 묶음 끝 보고에 `work\target` 크기를 한 줄로 적는다.

```bat
dev\build_pc.bat
set SFM_KEYSTORE=<파이썬판>\config\android_keystore\keystore.properties
dev\build_apk.bat
```

```bash
# Rust 시험 (RUSTUP_HOME · CARGO_HOME · CARGO_TARGET_DIR=work\target)
cargo test --manifest-path dev/app/src-tauri/Cargo.toml
# 파이썬 ↔ Rust 값 비교 (같은 SFM_ROOT, 파이썬이 받은 자료 파일을 Rust 가 계산)
python -X utf8 -I tests/compare_python.py <파이썬판>\bin release/StockFlowMonitorRS/sfm_cli.exe work/cmp_root
# 명령줄로 기능 부르기
release\StockFlowMonitorRS\sfm_cli.exe analyze 005930 false
```

## 2026-12-11 측정 결과 (0.9.7-RS, 0.9.8-RS · 0.9.9-RS 도 exe 10.9 MB · APK 10.5 MB 같음 — 화면 · 여백만 바뀜)

| 항목 | 파이썬판 | Rust 판 0.9.7-RS |
|---|---|---|
| PC 배포물 | 빌드 폴더 25 MB (파일 61 개, release 에 있는 것은 v0.9.1 빌드) | exe 10.9 MB + `sfm_cli.exe` 5.0 MB + `library\broker_fees.json` |
| 창이 뜨기까지 (3 회, `tests\measure_start.ps1`) | 2.52 · 1.70 · 1.44 초 (v0.9.1 빌드) | 0.39 · 0.31 · 0.48 초 |
| 메모리 (하위 프로세스 포함, 대부분 WebView2) | 611 · 617 · 570 MB | 558 · 557 · 541 MB |
| APK | 22.4 MB (v0.9.7, versionCode 18) | 10.5 MB (arm64, `libsfm_rs_lib.so` 8.8 MB, versionCode 9007), 서명 인증서 같음 (SHA-256 3f012bd9…997b) |

재는 법 주의: 강제로 끈 뒤 2 초 안에 다시 띄우면 앞 실행의 WebView2 가 정리되기 전이라 새 창이 바로 꺼질 수 있다 (같은 WebView2 저장 폴더) → 실행 사이에 남은 msedgewebview2 수가 처음으로 돌아올 때까지 기다린 뒤 잰다.
창 점검 (WebView2 디버깅 포트 + `tests\cdp_check.mjs`): 다시 읽을 때 예외 0, 판 `v0.9.7-RS`, 주봉 570 · 일봉 962 · 월봉 252 봉, 지수 띠 · 시세 `mkt` · 호가창 상 · 하한가 · 계좌 목록 · 주문 계산 정상, 화면 `work\screens\rs097_main.png` (5400 × 3420).

## 2026-12-10 측정 결과 (시험판)

| 항목 | 파이썬판 | Rust 시험판 |
|---|---|---|
| PC 배포물 | 빌드 폴더 25.5 MB (파일 61 개) · 설치 파일 12.9 MB | exe 1 개 8.4 MB (zip 3.0 MB), 화면 포함 |
| 창이 뜨기까지 (3 회) | 2.15 · 1.29 · 1.28 초 (v0.9.1 빌드) | 0.64 · 0.14 · 0.18 초 |
| 메모리 (하위 프로세스 포함, 대부분 WebView2) | 약 610 MB | 약 515 MB |
| 계산 (일봉 132 일, 자료 파일 읽기 포함) | 2 ~ 8 ms | 3 ~ 4 ms — 둘 다 체감 차이 없음 |
| 인터넷 받기 (일봉 + 투자자 3 쪽) | 0.67 ~ 0.91 초 | 0.81 ~ 1.03 초 |
| APK | 22.3 MB (v0.9.5, 파이썬 실행 환경 포함) | 8.5 MB (arm64, Rust 라이브러리 6.8 MB), 서명 인증서 같음, 앱 ID `kr.raonx.stockflow.rs` 라서 파이썬판과 함께 설치됨 |
| 코드 줄 수 | 3,288 줄 (bin\*.py 전체) | 1,629 줄 (옮긴 범위) |

값 비교 (`tests\compare_python.py`): **16 / 16 같음** — 일봉 5 종목의 모든 열 (132 일 × 29 열) · 신호 · 지금 상태 · 백테스트, 받은 일별 자료 (오늘 행 뺌), 분봉 1 · 5 · 30 분 추세 · 타점, 매매동향 20 일, 현재가 창 꼴, 종목 찾기.
처음 비교에서 006400 백테스트 평균만 −1.93 vs −1.94 로 달랐음 → 파이썬 3.12 이상의 `sum()` 이 보정 합산이라서. `py::pysum` 으로 맞춤 (KB `python312-sum-neumaier-vs-naive-loop-20261210`).

창 점검 (`tests\cdp_check.mjs`, 디버깅 포트): 시작 때 오류 · 예외 없음, 일봉 분석 · 장중 감시 · 현재가 탭 그림 `work\screens\rs_*.png`, 즐겨찾기 · 그림 저장 · 종목 추가 / 삭제 · 화면 설정 저장 정상.

## 다시 맞춰야 할 것

- 화면 사본 `bin\ui` 는 파이썬판 v0.9.5 시점 사본이다. 파이썬판 화면이 바뀌면 (원 세션의 화면 배치 개편 등) 다시 복사하고 위의 Tauri 연결 두 곳을 다시 넣는다.

- (2026-12-12 오후, 빌드 전) 검토 고침: 설정 · 캐시 tmp+rename + 설정 .bak 복구 (R1 · R5), 규칙 값 범위 clean_rule (P5), 계좌 요약 모든 계좌 시세 · 잠금 없이 (P2 · R8), 휴대폰 바깥 링크 → 브라우저 SFMA.openUrl (R2). 파이썬판 dev\REVIEW_20261212.md.
- (2026-12-12 15:43) 위 고침으로 0.9.11-RS APK 만듦 (versionCode 9011). PC exe 는 다음 배포 때.
- (2026-12-13) 검토 낮음 고침: R3 · R4 · R6 · R7 · R9 · R10 · R11 · R12 · R13 · R14 · R15 (CSP 켬 - style 은 줄 속 style 때문에 unsafe-inline, dangerousDisableAssetCspModification style-src) + 파이썬판과 같은 P9 · P10 · P11 · P14. 설정 저장 들여쓰기 1 칸 (파이썬판과 같은 바이트). calls.rs VERSION 은 판 번호 올릴 때 같이 바꿀 것.
- (2026-12-13) 호가창 3 칸 배치 화면 (Python 판 index.html 복사) + `quote_more` (news.rs · calls.rs) — Python 판과 같은 결과 (compare_full 223 / 223).

## 0.9.15-RS (2026-12-24)
조건검색 · 타점 알림 · 목표가/리포트 · 일정 · 전략 비교 · CSV. 새 파일 `src/screen.rs` (Python `bin/sfm_screen.py` 와 결과 같음), 화면 `bin/ui/screen.js`, Android `MainActivity.kt` 의 `saveCsv`. 자세히 Python 판 `dev/NEXT_RELEASE.md` 0.9.15. PC exe 는 0.9.13 그대로 (다음 배포 때).

## 0.9.16-RS (2026-12-24) — 휴대폰 백그라운드 알림
사용자 "Rust 판 휴대폰도 백그라운드 알림 되게 해줘". Rust 판 휴대폰 앱만 바뀜 (PC exe 는 0.9.15 그대로).

| 파일 | 하는 일 |
|---|---|
| `gen/android/…/SfmNative.kt` · `src/android.rs` | JNI 짝: 감시 스레드가 `SfmNative.show` 로 휴대폰 알림을 띄움. 이름을 바꾸면 둘 다 고칠 것 (`proguard-rules.pro` 에 keep) |
| `gen/android/…/WatchService.kt` | 포그라운드 서비스 (specialUse). 화면 없이 되살아나도 여기서 Rust 를 켬. 장중 WakeLock, 그 밖은 알람 |
| `src/alert.rs` `watch_plan` | 깨워 둘 시간 · 다음 알람 시간표 (시험 `watch_plan_times`). `SIG_AT` 은 SystemTime (Instant 는 휴대폰이 자는 동안 멈춤) |
| `src/lib.rs` | 감시 중이면 `ExitRequested` 를 막고 (안 막으면 Tauri 가 창이 닫힐 때 프로세스를 끝냄), `ActivityRequested` 에서 창을 새로 붙임 (안 하면 다시 열 때 빈 화면) |
| `bin/ui/index.html` | [휴대폰 백그라운드 감시] 단추를 두 판 같게, 도움말 16-3 (두 저장소 같음) |

확인 (안드로이드 15 에뮬레이터, 서명한 release APK, 장중 실제 시세): 0.9.15 위에 덮어 설치 · 알림 시험 · 밀어 닫은 뒤 + 화면 꺼짐 + Doze 에서 알림 · 강제 종료 뒤 1 초 만에 되살아남 · 다시 열기 · 알림 눌러 열기 · 끄고 닫으면 프로세스 끝남.
확인 전: 실제 휴대폰 (제조사 절전 기능), 며칠 켜 둔 상태, 알람으로 깨는 시간표 (식만 시험). 재부팅 뒤에는 앱을 한 번 열어야 함.
## 0.9.17-RS (2026-12-25) — 전투력 상황판
메뉴 [전투력]. 새 파일 `src/power.rs` (Python `bin/sfm_power.py` 와 결과 같음, 바꾸면 둘 다), `us::kr_every` (국내 모든 종목, 60 초 보관), 화면 `bin/ui/power.js` (두 저장소 같음). 자세히 Python 판 `dev/NEXT_RELEASE.md` 0.9.17. PC exe 도 0.9.17 (2026-12-25 배포판, `release/StockFlowMonitorRS_PC_latest.zip`).
