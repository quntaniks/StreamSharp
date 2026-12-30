$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
Push-Location target/v21
try {
function Join-Raw($out,$names) {
 $dest=[IO.File]::Create("$PWD/$out.yuv")
 try{foreach($n in $names){$b=[IO.File]::ReadAllBytes("$PWD/$n");$dest.Write($b,0,$b.Length)}}finally{$dest.Dispose()}
}
$train=@(Get-ChildItem Beauty*.yuv,Jockey*.yuv,ReadySteadyGo*.yuv |Sort-Object Name|Select-Object -ExpandProperty Name)
foreach($n in 'AnnWagner','CoryGardner'){
 ffmpeg -v quiet -y -i "$n.mkv" -vf 'select=not(mod(n\,5))' -fps_mode passthrough -frames:v 14 -pix_fmt yuv420p -f rawvideo "$n.yuv"
 $train+="$n.yuv"
}
Join-Raw train $train
ffmpeg -v quiet -y -i BillCassidy.mkv -frames:v 120 -pix_fmt yuv420p -fps_mode passthrough -f rawvideo face.yuv
if((Get-Item face.yuv).Length -ne 120*3110400){throw 'Face frame count'}
if(@(Get-ChildItem basket?.yuv).Count -eq 10){Join-Raw motion (0..9 |ForEach-Object {"basket$_.yuv"})}
foreach($n in 'train','face','motion'){
 if(!(Test-Path "$n.yuv")){continue}
 ffmpeg -v error -y -f rawvideo -pix_fmt yuv420p -s 1920x1080 -i "$n.yuv" -vf scale=854:480:flags=lanczos -f rawvideo "$n.lr"
 ffmpeg -v error -y -f rawvideo -pix_fmt yuv420p -s 854x480 -i "$n.lr" -vf scale=1920:1080:flags=lanczos -f rawvideo "$n.base"
 "$n $((Get-Item "$n.yuv").Length/3110400) frames"
}
} finally {Pop-Location}
