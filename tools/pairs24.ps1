$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
New-Item -ItemType Directory -Force target/v24|Out-Null
Push-Location target/v24
try{
 $hr=@('-f','rawvideo','-pix_fmt','yuv420p','-s','1920x1080','-i')
 $lr=@('-f','rawvideo','-pix_fmt','yuv420p','-s','640x360','-i')
 foreach($name in 'AnnWagner','CoryGardner'){
  ffmpeg -v quiet -y -i "../v21/$name.mkv" -frames:v 60 -fps_mode passthrough -pix_fmt yuv420p -f rawvideo "$name.yuv"
  if((Get-Item "$name.yuv").Length -ne 186624000){throw "Invalid $name"}
 }
 ffmpeg -v error -y -i ../sample480.mp4 -frames:v 60 -pix_fmt yuv420p -f rawvideo trees.yuv
 foreach($sec in 34,205,244,295,365,395,455,485,550){
  ffmpeg -v error -y -ss $sec -i ../../../video-data/tears_of_steel_1080p.mov -frames:v 24 -vf "pad=1920:1080:0:140" -pix_fmt yuv420p -f rawvideo "shot$sec.yuv"
 }
 # Simulate integer HD camera pans. One HD pixel is 1/3 of a source pixel.
 foreach($name in 'Beauty215','Jockey215','ReadySteadyGo300'){
  ffmpeg -v error -y @hr "../v21/$name.yuv" -vf "loop=loop=23:size=1:start=0,crop=1840:1020:'20+n':'20+10*sin(n/6)':exact=1,scale=1920:1080:flags=lanczos" -frames:v 24 -f rawvideo "$name.yuv"
 }
 foreach($name in 'AnnWagner','CoryGardner','Beauty215','Jockey215','ReadySteadyGo300','trees','shot34','shot205','shot244','shot295','shot365','shot395','shot455','shot485','shot550'){
  ffmpeg -v error -y @hr "$name.yuv" -vf scale=640:360:flags=lanczos -f rawvideo "$name.lr"
  ffmpeg -v error -y @lr "$name.lr" -vf 'gblur=sigma=0.86:steps=4' -c:v libx264 -g 15 -preset fast -crf 17 "$name.mp4"
  ffmpeg -v error -y -i "$name.mp4" -f rawvideo "$name.soft"
 }
 ffmpeg -v error -y @lr trees.lr -vf scale=1920:1080:flags=lanczos -f rawvideo trees.base
 ffmpeg -v error -y @lr trees.soft -vf scale=1920:1080:flags=lanczos -f rawvideo trees.softbase
}finally{Pop-Location}
