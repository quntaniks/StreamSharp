param([string]$Data="../video-data",[string]$Out="../teacher",[string]$Real="../real6")
$ErrorActionPreference="Stop"
New-Item "$Out/in","$Out/out" -ItemType Directory -Force | Out-Null
$names=@('train_four','train_kristen','train_145','train_194','train_235','train_265','train_295','train_345','train_365','train_404','train_448','train_487','train_extra60','train_extra220','train_extra430','train_extra570','train_extra590','train_extra625','val_talk','val_action')
foreach($name in $names){
 foreach($q in 22,31){
  $start=if($q -eq 22){0}else{28}
  ffmpeg -v error -y -i "$Data/$name-$q.mp4" -vf "select=between(n\,$start\,$($start+5))" -fps_mode passthrough "$Out/in/$name-$q-%02d.png"
  if($LASTEXITCODE){throw $name}
 }
}
$timer=[Diagnostics.Stopwatch]::StartNew()
& "$Real/realesrgan-ncnn-vulkan.exe" -i "$Out/in" -o "$Out/out" -n realesrgan-x4plus -s 4 -g 0 -t 384 -j 2:1:2 -f png
if($LASTEXITCODE){throw 'Teacher failed'}
$timer.Elapsed.TotalSeconds
foreach($name in $names){
 foreach($q in 22,31){
  ffmpeg -v error -y -i "$Out/out/$name-$q-%02d.png" -vf "scale=768:640:flags=lanczos,format=gray" -f rawvideo "$Out/$name.$q"
  if($LASTEXITCODE -or (Get-Item "$Out/$name.$q").Length -ne 2949120){throw $name}
 }
}
