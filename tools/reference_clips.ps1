param([string]$Master="../video-data/tears_of_steel_1080p.mov",[string]$Out="target/qa17")
$ErrorActionPreference="Stop"
New-Item -ItemType Directory -Force $Out|Out-Null
# Diagnostic excerpts of Tears of Steel (Blender Foundation). Same-film clips are not independent of training.
$cuts=@(@("foliage",26,22),@("titles",42,26),@("shadows",71,24),@("motion",150,27),@("pan",262,23),@("face",354,24),@("reserve1",505,25),@("reserve2",547,26))
foreach($c in $cuts){
 $id,$at,$q=$c
 $dir="$Out/$id"
 New-Item -ItemType Directory -Force $dir|Out-Null
 ffmpeg -v error -y -nostdin -ss $at -i $Master -t 10 -an -vf 'pad=1920:1080:0:140:black,setsar=1' -c:v libx264 -threads 5 -preset veryfast -crf 10 "$dir/hd.mp4"
 if($LASTEXITCODE){throw $id}
 ffmpeg -v error -y -nostdin -i "$dir/hd.mp4" -vf 'scale=640:360:flags=lanczos' -c:v libx264 -threads 4 -preset fast -crf $q "$dir/360.mp4"
 if($LASTEXITCODE){throw $id}
 ffmpeg -v error -y -nostdin -i "$dir/360.mp4" -vf 'gblur=sigma=0.5' -c:v libx264 -threads 4 -preset veryfast -crf 29 "$dir/reupload.mp4"
 if($LASTEXITCODE){throw $id}
 Write-Output "$id $at $q"
}
