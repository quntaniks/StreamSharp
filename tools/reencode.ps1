$ErrorActionPreference="Stop"
foreach($file in Get-ChildItem target/sr3/*.18){
 if($file.BaseName -notmatch '^(train|val)_'){continue}
 $base="target/sr3/$($file.BaseName)"
 foreach($q in 24,31){
    $blur=if($q -eq 24){0.42}else{0.64}
    ffmpeg -v error -nostdin -y -i "$base-18.mp4" -vf "gblur=sigma=$blur" -preset veryfast -threads 4 -c:v libx264 -crf $q "$base-re$q.mp4"
    if($LASTEXITCODE){throw $base}
    ffmpeg -v error -nostdin -y -i "$base-re$q.mp4" -vf format=gray -f rawvideo "$base.re$q"
    if($LASTEXITCODE){throw $base}
 }
}
