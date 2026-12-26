// GPL-3.0-only, generated with Veyra 2.2.7 worker layout.
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include "EffectChain.cpp"
#include "veyra/engine/ExportOptions.h"
using namespace veyra::engine;
using DWORD=uint32_t;using LONG=int32_t;using LONG64=int64_t;
enum class ExportState{Preparing=1};
namespace sink {enum class ExportRateControl{Cq=2};}
constexpr DWORD magic=0x56585931;
// A job continues after at most three GPU resets: four parts.
constexpr unsigned kMaxExportParts=4;
struct Shared {
    // Version 3 carries the effect chain alongside the settings struct. The
    // chain is fixed-capacity and trivially copyable, so it can cross the
    // process boundary; a worker that sees another version refuses the job
    // instead of reading a mismatched layout.
    // 10: 32-node chain with anti-aliasing; 11: beauty payloads and face detection.
    // 12: SR prescale/output fields change the shared settings layout.
    // 13: independent second SR parameters. 14: srOutput (the supersample
    // shrink) is honoured again; a version 13 worker would silently ignore it.
    // 15: final exclusion mask and independent output-control node payloads.
    // 16: the spatial video-denoise stage and strength controls.
    // 17: the smart SR switch (live preview only) changes the settings layout.
    // 18: NR residual stack layers + fgBorderGuard change the settings/chain layout.
    // 19: NR editing settings including the requested NVIDIA optical-flow grid.
    // 20: 2.2.3 integration: the 18 and 19 layouts together.
    // 21: fgAntiFlicker post-FG detail anti-flicker toggle.
    // 22: FSR SR provider version selection (fsrSrVersion) and Intel Arc FSR4 SR (kVideoSrFsr4 = 28).
    // 23: Unified VFG "性能优化版" toggle (vfgPerfOptimized) in EnhancementSettings / ChainGlobalSettings.
    static constexpr DWORD kVersion=23;
    DWORD signature=magic,version=kVersion,bytes=sizeof(Shared);
    EnhancementSettings settings;
    EffectChain chain;
    wchar_t input[32768]{},output[32768]{},temporary[32768]{};
    ExportMediaOptions media;
    unsigned hevc=0,maxFrames=0;
    int audioStreamIndex=-1;
    double trimStartSeconds=0.0,trimEndSeconds=0.0;
    uint32_t rateControl=uint32_t(sink::ExportRateControl::Cq);
    volatile LONG64 sourceFrames=0,generated=0,holds=0,encoded=0;
    volatile LONG messageLock=0;wchar_t message[1024]{};
    volatile LONG cancel=0,pause=0,watching=0,state=LONG(ExportState::Preparing),progress=0;
    // GPU reset mid-job (exit code 4): the worker closed its part and says where to go on.
    double resumeAtSeconds=0,segmentOriginSeconds=0;
    // Parts written by earlier processes of this job; the finishing worker joins them.
    unsigned priorCount=0,resumeAttempt=0;
    double priorOrigins[kMaxExportParts]{};
    wchar_t priorPaths[kMaxExportParts][2048]{};
};

int main(int argc,char**argv){
 if(argc!=3)return 1;
 static Shared s;
 s.settings.nr=true; s.settings.model.skin=1.4f; s.settings.residual.total=1.35f;
 s.settings.nrRuntime=NrRuntime::Ampere;
 s.settings.model.performance=true;
 s.settings.nrPolicy=veyra::pipeline::NrSizePolicy(atoi(argv[1]));
 s.settings=freezeExportSettings(s.settings);
 s.chain=toChain(s.settings);fromChain(s.chain,s.settings);
 if(!s.settings.nr||!s.settings.validate().empty())return 2;
 printf("%zu %zu %zu %zu %zu\n",sizeof(s),offsetof(Shared,input),offsetof(Shared,sourceFrames),offsetof(Shared,message),offsetof(Shared,progress));
 auto f=fopen(argv[2],"wb");if(!f)return 3;fwrite(&s,1,sizeof(s),f);fclose(f);
}


