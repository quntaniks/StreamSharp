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
Convert-TrainingClip train four FourPeople.webm 0 264 0 216
Convert-TrainingClip train kristen KristenAndSara.webm 0 246 36 216
Convert-TrainingClip val talk $movie 414 430 40 72
Convert-TrainingClip val action $movie 474 596 76 72
Convert-TrainingClip test johnny Johnny.webm 0 230 0 192
Convert-TrainingClip test outdoors $movie 514 410 50 72
Convert-TrainingClip test motion $movie 536 600 48 72
Convert-TrainingClip test face $movie 554 480 38 72
foreach($shot in @(@(34,370),@(35,716),@(114,290),@(145,180),@(176,600),@(194,510),@(205,546),@(215,650),@(225,468),@(235,668),@(244,620),@(254,620),@(265,300),@(275,330),@(285,522),@(295,630),@(306,770),@(324,252),@(335,600),@(345,530),@(365,720),@(385,780),@(395,275),@(404,690),@(448,410),@(454,306),@(487,550),@(495,732))){
    Convert-TrainingClip train $shot[0] $movie $shot[0] $shot[1] 42 64
}
