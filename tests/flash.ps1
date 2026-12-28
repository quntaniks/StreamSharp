$ErrorActionPreference = 'Stop'
# Synchronous flash and low amplitude click, every second from 0.5s.
ffmpeg -loglevel error -y -f lavfi -i "testsrc2=size=640x360:rate=30:duration=13" -f lavfi -i "aevalsrc=0.15*sin(2*PI*880*t)*between(mod(t\,1)\,0.5\,0.535):s=48000:d=13" -vf "drawbox=x=0:y=0:w=128:h=128:c=black:t=fill,drawbox=x=0:y=0:w=128:h=128:c=white:t=fill:enable='between(mod(t,1),0.5,0.59)'" -c:v libx264 -preset veryfast -threads 2 -crf 20 -c:a aac -b:a 160k -movflags +faststart target/flash17.mp4
if($LASTEXITCODE){throw 'Cannot generate flash fixture'}
