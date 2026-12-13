@echo off
chcp 65001 >nul
setlocal
rem StockFlowMonitor RS - 안드로이드 APK 빌드 (arm64). 도구 경로는 이 창 안에서만 잡는다 (PATH · 레지스트리 변경 없음)
rem 서명 키 위치는 SFM_KEYSTORE (keystore.properties 경로) 로 정한다. 키 파일은 읽기만 한다
if not defined SFM_TOOLS set "SFM_TOOLS=D:\tools"
set "RUSTUP_HOME=%SFM_TOOLS%\rust\rustup"
set "CARGO_HOME=%SFM_TOOLS%\rust\cargo"
rem JDK 21 = SFM_JDK, 없으면 SFM_TOOLS 안 jdk-21* 폴더 (PC 마다 판 번호가 달라도 됨, 2026-12-12 LG 노트북 jdk-21.0.13+9)
if not defined SFM_JDK for /d %%J in ("%SFM_TOOLS%\jdk-21*") do set "SFM_JDK=%%~fJ"
set "JAVA_HOME=%SFM_JDK%"
set "ANDROID_HOME=%SFM_TOOLS%\android"
set "NDK_HOME=%SFM_TOOLS%\android\ndk\28.2.13676358"
set "PATH=%CARGO_HOME%\bin;%JAVA_HOME%\bin;%PATH%"
for %%I in ("%~dp0..") do set "ROOT=%%~fI"
rem (2026-12-10 원 세션) Gradle · npm 저장소는 C 가 아니라 작업 폴더 위 공용 work 로 (사용자 지정, C 공간 부족)
rem   ROOT\..\..\work = 프로젝트들을 담은 폴더의 work. SFM_CACHE 로 바꿀 수 있음
if not defined SFM_CACHE for %%I in ("%ROOT%\..\..\work") do set "SFM_CACHE=%%~fI"
set "GRADLE_USER_HOME=%SFM_CACHE%\gradle_home_rs"
set "npm_config_cache=%SFM_CACHE%\npm-cache"
set "CARGO_TARGET_DIR=%ROOT%\work\target"

cd /d "%~dp0app"
if not exist node_modules call npm install --no-audit --no-fund
if not exist src-tauri\gen\android call npx tauri android init --ci
if errorlevel 1 (echo [실패] android init & exit /b 1)
call npx tauri android build --apk --target aarch64 --ci
if errorlevel 1 (echo [실패] android build & exit /b 1)

set "VER=0.9.13-RS"
set "UNSIGNED=%~dp0app\src-tauri\gen\android\app\build\outputs\apk\universal\release\app-universal-release-unsigned.apk"
set "OUT=%ROOT%\release\StockFlowMonitorRS_v%VER%.apk"
if not defined SFM_KEYSTORE (echo [안내] SFM_KEYSTORE 가 없어 서명하지 않았습니다: %UNSIGNED% & exit /b 0)
python -X utf8 -I "%~dp0sign_apk.py" "%SFM_KEYSTORE%" "%UNSIGNED%" "%OUT%" "%ANDROID_HOME%\build-tools\35.0.0"
if errorlevel 1 (echo [실패] 서명 & exit /b 1)
rem (2026-12-13) 다른 장비에서 늘 같은 주소로 최신판을 받게 판 번호 없는 이름으로도 둔다 (GitHub release/StockFlowMonitorRS_latest.apk)
copy /y "%OUT%" "%ROOT%\release\StockFlowMonitorRS_latest.apk" >nul
echo [완료] %OUT% (+ StockFlowMonitorRS_latest.apk)
endlocal
