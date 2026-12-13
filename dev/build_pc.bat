@echo off
chcp 65001 >nul
setlocal
rem StockFlowMonitor RS - PC exe 빌드. Rust 도구 경로는 이 창 안에서만 잡는다 (PATH · 레지스트리 변경 없음)
rem 도구 위치를 바꾸려면 SFM_TOOLS 를 먼저 정한다 (기본 D:\tools)
if not defined SFM_TOOLS set "SFM_TOOLS=D:\tools"
set "RUSTUP_HOME=%SFM_TOOLS%\rust\rustup"
set "CARGO_HOME=%SFM_TOOLS%\rust\cargo"
set "PATH=%CARGO_HOME%\bin;%PATH%"
for %%I in ("%~dp0..") do set "ROOT=%%~fI"
rem (2026-12-10 원 세션) npm 저장소는 C 가 아니라 작업 폴더 위 공용 work 로 (사용자 지정, C 공간 부족)
if not defined SFM_CACHE for %%I in ("%ROOT%\..\..\work") do set "SFM_CACHE=%%~fI"
set "npm_config_cache=%SFM_CACHE%\npm-cache"
set "CARGO_TARGET_DIR=%ROOT%\work\target"

cd /d "%~dp0app"
if not exist node_modules call npm install --no-audit --no-fund
call npx tauri build --no-bundle
if errorlevel 1 (echo [실패] tauri build & exit /b 1)
cargo build --release --manifest-path src-tauri\Cargo.toml --bin sfm_cli
if errorlevel 1 (echo [실패] sfm_cli & exit /b 1)

set "OUT=%ROOT%\release\StockFlowMonitorRS"
if not exist "%OUT%" mkdir "%OUT%"
copy /y "%CARGO_TARGET_DIR%\release\stockflowmonitor-rs.exe" "%OUT%\StockFlowMonitorRS.exe" >nul
copy /y "%CARGO_TARGET_DIR%\release\sfm_cli.exe" "%OUT%\sfm_cli.exe" >nul
rem 수수료 표 (계좌 평단) - exe 안에도 들어 있지만, 고쳐 쓸 수 있게 옆 library 폴더를 먼저 읽는다
xcopy /y /i /q "%ROOT%\library" "%OUT%\library" >nul
rem (2026-12-13) 다른 장비용 최신 PC 묶음 zip (exe 2 개 + library 만, 쓰면서 생기는 data · config 는 넣지 않음) - GitHub release/StockFlowMonitorRS_PC_latest.zip
if exist "%ROOT%\release\StockFlowMonitorRS_PC_latest.zip" del "%ROOT%\release\StockFlowMonitorRS_PC_latest.zip"
"%SystemRoot%\System32\tar.exe" -a -c -f "%ROOT%\release\StockFlowMonitorRS_PC_latest.zip" -C "%ROOT%\release" StockFlowMonitorRS\StockFlowMonitorRS.exe StockFlowMonitorRS\sfm_cli.exe StockFlowMonitorRS\library
if errorlevel 1 (echo [실패] zip & exit /b 1)
echo [완료] %OUT%\StockFlowMonitorRS.exe (+ release\StockFlowMonitorRS_PC_latest.zip)
endlocal
