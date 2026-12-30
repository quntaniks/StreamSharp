$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
New-Item -ItemType Directory -Force target/v23|Out-Null
Push-Location target/v23
try {
 foreach($n in 'train','face','motion'){
 ffmpeg -v error -y -f rawvideo -pix_fmt yuv420p -s 640x360 -i "../v22/$n.lr" -vf "gblur=sigma=0.86:steps=4" -c:v libx264 -g 15 -preset fast -crf 17 "$n.mp4"
 ffmpeg -v error -y -i "$n.mp4" -f rawvideo "$n.lr"
 if($n -ne 'train'){
 ffmpeg -v error -y -i "$n.mp4" -vf scale=1920:1080:flags=lanczos -f rawvideo "$n.base"
 }
 }
 ../v22/poly.exe|Tee-Object fit.log
} finally {Pop-Location}
