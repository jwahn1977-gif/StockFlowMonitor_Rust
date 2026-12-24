# StockFlowMonitor 내려받기 (늘 최신판)

아래 링크는 **바뀌지 않습니다.** 새 판을 빌드해 올릴 때마다 같은 주소의 파일이 최신판으로 바뀝니다.
다른 휴대폰 · PC 에서 이 페이지를 즐겨찾기해 두고 필요할 때 누르면 됩니다.

| 무엇 | 내려받기 | 설치 · 실행 |
|---|---|---|
| 휴대폰 - Python 판 | [StockFlowMonitor_latest.apk](https://github.com/jwahn1977-gif/StockFlowMonitor/raw/main/release/StockFlowMonitor_latest.apk) | 받은 파일 열기 → 설치 ("출처를 알 수 없는 앱" 허용이 필요할 수 있음) |
| 휴대폰 - Rust 판 | [StockFlowMonitorRS_latest.apk](https://github.com/jwahn1977-gif/StockFlowMonitor_Rust/raw/main/release/StockFlowMonitorRS_latest.apk) | 같음 (Python 판과 따로 깔림) |
| PC (Windows) - Rust 판 | [StockFlowMonitorRS_PC_latest.zip](https://github.com/jwahn1977-gif/StockFlowMonitor_Rust/raw/main/release/StockFlowMonitorRS_PC_latest.zip) | 아무 폴더에 압축 풀기 → `StockFlowMonitorRS\StockFlowMonitorRS.exe` 더블클릭 (설치 없음, WebView2 필요 - Windows 10 · 11 은 보통 있음) |

- 지금 올라간 판: 휴대폰 **v0.9.15** (2026-12-24) · PC **v0.9.13** (2026-12-14). 앱 머리글에서 판 번호를 볼 수 있습니다.
- 서명 키가 늘 같아 휴대폰은 지우지 않고 덮어 설치됩니다 (관심 종목 · 설정 유지).
- PC 판은 새 zip 을 같은 폴더에 덮어 풀면 됩니다. 쓰면서 생긴 자료 (`data` · `config`) 는 zip 에 없어 지워지지 않습니다.
- 투자 권유가 아닙니다. 앱은 계산 · 기록 · 증권사 앱 열기까지만 하고 주문은 내지 않습니다.

## 올리는 사람 (개발)

1. 빌드: Python `dev\android\build_apk.bat` · Rust `dev\build_apk.bat` · `dev\build_pc.bat` - 각각 `release\*_latest.*` 도 같이 만든다.
2. 이 페이지의 '지금 올라간 판' 줄을 고친다.
3. `git add release README.md` → 커밋 → push. (`release\` 의 판 번호 붙은 파일은 올리지 않는다 - .gitignore)
