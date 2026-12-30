$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
New-Item -ItemType Directory -Force target/v22 | Out-Null
Push-Location target/v22
try {
 foreach($name in 'train','face','motion'){
  $src="../v21/$name.yuv"
  if((Get-Item $src).Length % 3110400){throw "Truncated $src"}
  ffmpeg -v error -y -f rawvideo -pix_fmt yuv420p -s 1920x1080 -i $src -vf scale=640:360:flags=lanczos -f rawvideo "$name.lr"
  if($name -ne 'train'){
   ffmpeg -v error -y -f rawvideo -pix_fmt yuv420p -s 640x360 -i "$name.lr" -vf scale=1920:1080:flags=lanczos -f rawvideo "$name.base"
  }
 }
} finally {Pop-Location}
