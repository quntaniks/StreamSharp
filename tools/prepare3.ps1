$ErrorActionPreference="Stop"
New-Item -ItemType Directory -Force target/sr3 |Out-Null
foreach($clip in 'train_kristen','train_four','train_34','train_145','train_194','train_215','train_235','train_254','train_275','train_295','train_324','train_345','train_385','train_404','train_454','train_487','train_extra100','train_extra440','train_extra570','train_extra600','val_talk','test_face','test_johnny'){
 $src="../video-data/$clip.hr"
 $file="target/sr3/$clip"
 foreach($crf in 18,28){
 $filter=if($crf -eq 18){'lanczos'}else{'bicubic'}
 ffmpeg -v error -nostdin -y -f rawvideo -s 768x640 -pix_fmt gray -framerate 24 -i $src -vf "crop=768:630:0:0,scale=256:210:flags=$filter,format=yuv420p" -preset veryfast -threads 4 -c:v libx264 -crf $crf "$file-$crf.mp4"
 if($LASTEXITCODE){throw $clip}
 ffmpeg -v error -nostdin -y -i "$file-$crf.mp4" -vf format=gray -f rawvideo "$file.$crf"
 if($LASTEXITCODE){throw $clip}
 }
}
