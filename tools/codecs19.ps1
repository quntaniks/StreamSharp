$ErrorActionPreference='Stop'
foreach($clip in Get-ChildItem target/sr3/*.18){
 if($clip.BaseName -notmatch '^(train|val)_'){continue}
 $base="target/sr3/$($clip.BaseName)"
 foreach($codec in 'vp9','av1'){
    $opts=if($codec -eq 'vp9'){@('-c:v','libvpx-vp9','-deadline','realtime','-cpu-used','6','-crf','32','-b:v','0')}else{@('-c:v','libsvtav1','-preset','11','-crf','34','-svtav1-params','lp=4')}
    ffmpeg -v error -nostdin -y -f rawvideo -s 768x640 -pix_fmt gray -framerate 24 -i "../video-data/$($clip.BaseName).hr" -vf 'crop=768:630:0:0,scale=256:210:flags=lanczos,format=yuv420p' @opts -threads 4 "$base-$codec.mkv"
    if($LASTEXITCODE){throw $base}
    ffmpeg -v error -nostdin -y -i "$base-$codec.mkv" -vf format=gray -f rawvideo "$base.$codec"
    if($LASTEXITCODE -or (Get-Item "$base.$codec").Length -ne $clip.Length){throw $base}
 }
}
