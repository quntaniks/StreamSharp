@echo off
setlocal
cd /d "%~dp0"
set "PYTHONHOME=%USERPROFILE%\AppData\Local\Programs\Python\Python312"
set "PYTHONNOUSERSITE=1"
set "PYTHONDONTWRITEBYTECODE=1"
set "PATH=%PYTHONHOME%;%CD%\target\trt20\tensorrt_libs;%CD%\target\rbenv\Lib\site-packages\torch\lib;%PATH%"
set "PYTHONPATH=%CD%\nr\trt\live;%CD%\target\rbenv\Lib\site-packages;%CD%\target\v25\cv;%CD%\target\rbdeps;%CD%\target\deps20"
for %%F in ("%PYTHONHOME%\python312.dll" "target\trtbin\release\streamsharp-trt.exe" "target\general20.plan" "target\v25\study\more\fast.onnx" "target\v25\yunet.onnx" "target\trt20.key" "extension\trt-key.js") do (
 if not exist "%%~F" (
   echo Missing local component %%~F
   pause
   exit /b 1
 )
)
echo Load or reload this unpacked extension at chrome://extensions
echo "%CD%\extension"
"%PYTHONHOME%\python.exe" -I -S -c "from pathlib import Path; import re,sys; k=Path('target/trt20.key').read_text(); sys.exit(0 if re.fullmatch('[0-9a-f]{32}',k) and ('streamSharpKey='+chr(39)+k+chr(39)) in Path('extension/trt-key.js').read_text() else 1)"
if errorlevel 1 (
  echo Pairing files do not match. Restore the matching extension and companion from one installation.
  echo For a fresh pairing, run target\trtbin\release\streamsharp-trt.exe init from this folder, then reload the extension.
  exit /b 1
)
if /i "%~1"=="--check" (
  node tests\live-detail.mjs fixture
  exit /b
)
echo StreamSharp Live Detail - keep this window open while watching.
echo Wait for ready on 127.0.0.1 port 48739. Refresh YouTube, select 360p and enable Live Detail.
echo Look for Extension connected here. Only one Live Detail tab can use the GPU at a time.
echo Press Ctrl+C to stop.
"target\trtbin\release\streamsharp-trt.exe" detail
if errorlevel 1 pause
