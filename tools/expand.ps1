param([Parameter(Mandatory)][string]$Data)
$ErrorActionPreference='Stop'
$Data=(Resolve-Path $Data).Path
$movie='tears_of_steel_1080p.mov'
function Convert-TrainingClip($split,$id,$file,$start,$x,$y,$n){
    $prefix=Join-Path $Data "${split}_$id"
    $source=Join-Path $Data $file
    $argsIn=@('-v','error','-nostdin','-y','-ss',"$start",'-i',$source,'-map','0:v:0','-an')
    $region="fps=24,crop=768:640:${x}:${y}"
    ffmpeg @argsIn -frames:v $n -vf "$region,format=gray" -f rawvideo "$prefix.hr"
    if ($LASTEXITCODE -or (Get-Item "$prefix.hr").Length -ne $n*768*640){throw "Reference $id"}
    foreach($crf in 22,31){
        $scale=if($crf -eq 22){'lanczos'}else{'bicubic'}
        ffmpeg @argsIn -frames:v $n -vf "$region,scale=384:320:flags=$scale,format=yuv420p" -c:v libx264 -threads 4 -g 48 -preset fast -crf $crf "$prefix-$crf.mp4"
        if ($LASTEXITCODE){throw "Encode $id"}
        ffmpeg -v error -y -nostdin -i "$prefix-$crf.mp4" -vf format=gray -f rawvideo "$prefix.$crf"
        if ($LASTEXITCODE -or (Get-Item "$prefix.$crf").Length -ne $n*384*320){throw "Decode $id"}
    }
    Write-Output "$split $id $n frames"
}
foreach($t in (40..96 + 100..390 + 424..465 + 565..640)){
 if($t % 5 -ne 0 -or ($t -ge 100 -and $t -le 390 -and $t%10 -ne 0)) {continue}
 Convert-TrainingClip train "extra$t" $movie $t (296+($t*26)%550) 64 72
}
