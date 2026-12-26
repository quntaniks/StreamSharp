# Build an optional local, timestamped clip for the unpacked extension.
param([Parameter(Mandatory)][string]$VideoId,[Parameter(Mandatory)][string]$InputVideo,
      [Parameter(Mandatory)][double]$FirstFrameSeconds,
      [Parameter(Mandatory)][string]$ExtensionDirectory)
$ErrorActionPreference='Stop'
if ($VideoId -notmatch '^[a-zA-Z0-9_-]{11}$' -or $FirstFrameSeconds -lt 0) {throw 'Invalid video ID or first frame time'}
$meta=ffprobe -v error -select_streams v:0 -show_entries stream=width,height,avg_frame_rate -of json $InputVideo |ConvertFrom-Json
$v=$meta.streams[0]
if ($v.width -ne 1920 -or $v.height -ne 1080) {throw 'Expected a 1080p render.'}
$num,$den=$v.avg_frame_rate.Split('/')
$fps=[double]$num/[double]$den
if ($fps -le 0 -or $fps -gt 60) {throw 'Expected a constant frame rate up to 60 fps.'}
$dir=Join-Path (Resolve-Path $ExtensionDirectory) "previews/$VideoId"
if(Test-Path $dir){throw 'Preview exists. Choose a fresh extension directory.'}
New-Item -ItemType Directory $dir|Out-Null
ffmpeg -nostdin -v error -i $InputVideo -fps_mode passthrough -q:v 1 -pix_fmt yuvj444p -start_number 0 "$dir/%d.jpg"
if($LASTEXITCODE){throw 'Frame encoding failed'}
@{start=$FirstFrameSeconds;fps=$fps;count=(Get-ChildItem "$dir/*.jpg").Count}|ConvertTo-Json|Set-Content "$dir/index.json" -Encoding ascii
