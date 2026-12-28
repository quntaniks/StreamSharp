# Prepare an optional clip with the local RealBasicVSR x4 runner.
param([Parameter(Mandatory)][ValidatePattern('^[a-zA-Z0-9_-]{11}$')][string]$VideoId,
[Parameter(Mandatory)][string]$InputVideo,
[Parameter(Mandatory)][double]$FirstFrameSeconds,
[Parameter(Mandatory)][string]$ExtensionDirectory,
[Parameter(Mandatory)][string]$Checkpoint)
$ErrorActionPreference='Stop'
$root=(Resolve-Path "$PSScriptRoot/../..").Path
$bin="$root/target/rbcargo/release/streamsharp-realbasicvsr.exe"
$dest=Join-Path (Resolve-Path $ExtensionDirectory) "realbasicvsr/$VideoId"
if(Test-Path $dest){throw 'Cache already present. Choose an unused output location.'}
if($FirstFrameSeconds -lt 0){throw 'Invalid time'}
if((Get-FileHash $Checkpoint).Hash -ne 'F2D73C0FE3E33869C812F608BE77CBDBFC356443B718B78C9A6CB97027CE5DE7'){throw 'Expected the authors RealBasicVSR.pth checkpoint.'}
$meta=ffprobe -v error -select_streams v:0 -show_entries stream=width,height,avg_frame_rate -of json $InputVideo|ConvertFrom-Json
$v=$meta.streams[0]
if($v.width -ne 640 -or $v.height -ne 360){throw 'Expected 640x360 video.'}
$n,$d=$v.avg_frame_rate.Split('/')
$fps=[double]$n/[double]$d
if($fps -le 0 -or $fps -gt 60){throw 'Expected a constant frame rate up to 60.'}
$stage=New-Item -ItemType Directory -Path "$root/target/rb-$([guid]::NewGuid())"
ffmpeg -v error -nostdin -i $InputVideo -map 0:v:0 -fps_mode passthrough -pix_fmt rgb24 -f rawvideo "$stage/input.rgb"
if($LASTEXITCODE){throw 'Video decode failed'}
$env:PYTHONHOME=Split-Path (Get-Command python).Source
$env:PATH="$env:PYTHONHOME;$env:PATH"
$env:PYTHONPATH="$root/target/rbenv/Lib/site-packages"
$env:PYTHONNOUSERSITE="1"
& $bin $Checkpoint "$stage/input.rgb" "$stage/output.rgb"
if($LASTEXITCODE){throw 'Inference failed'}
New-Item -ItemType Directory "$stage/frames"|Out-Null
ffmpeg -v error -nostdin -f rawvideo -pix_fmt rgb24 -s 1920x1080 -framerate $v.avg_frame_rate -i "$stage/output.rgb" -q:v 1 -pix_fmt yuvj444p -start_number 0 "$stage/frames/%d.jpg"
if($LASTEXITCODE){throw 'Cache encoding failed'}
@{start=$FirstFrameSeconds;fps=$fps;count=(Get-ChildItem "$stage/frames/*.jpg").Count}|ConvertTo-Json|Set-Content "$stage/frames/index.json" -Encoding ascii
New-Item -ItemType Directory -Force (Split-Path $dest)|Out-Null
Copy-Item -Recurse "$stage/frames" $dest
Write-Output "Cache saved in $dest. Intermediate RGB files in $stage."
