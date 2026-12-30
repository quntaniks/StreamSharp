// Phase-specific, edge-conditioned luma reconstruction. Train and render at identical pixel centers.
#ifdef DIRECT360
__device__ int at(int x,int y){return max(0,min(359,y))*640+max(0,min(639,x));}
#else
__device__ int at(int x,int y){return max(0,min(479,y))*854+max(0,min(853,x));}
#endif
__device__ int gather(const float* s,int i,float* p){
 int x=i%1920,y=i/1920;
#ifdef DIRECT360
 int a=(x+2)/3-1,b=(y+2)/3-1;
#else
 int u=(2*x+1)*854+1920,v=8*y+13;
 int a=u/3840-1,b=v/18-1;
 #endif
 for(int j=0;j<6;j++)for(int k=0;k<6;k++)p[6*j+k]=s[at(a+k-2,b+j-2)];
 float h=p[15]+p[21]-p[14]-p[20],t=p[20]+p[21]-p[14]-p[15];
 int c=fabsf(h)+fabsf(t)<14?0:fabsf(h)>2*fabsf(t)?1:fabsf(t)>2*fabsf(h)?2:h*t>0?3:4;
#ifdef DIRECT360
 return (c*3+y%3)*3+x%3;
#else
 return (c*9+y%9)*32+u%3840/120;
#endif
}
extern "C" __global__ void fit(const float* s,const float* target,float* normal,long long step){
 int i=(blockIdx.x*128+threadIdx.x)*7+step;
 if(i>=2073600)return;
 float p[36];int bin=gather(s,i,p);
 float base=p[14];
 for(int k=0;k<36;k++)p[k]-=base;
 float* g=normal+bin*37*37;
 for(int j=0;j<36;j++){
   float z=p[j];
   if(z==0)continue;
   for(int k=j;k<36;k++)atomicAdd(g+37*j+k,z*p[k]);
   atomicAdd(g+37*j+36,z*(target[i]-base));
 }
 atomicAdd(g+1368,1.f);
}
extern "C" __global__ void apply(const float* s,const float* w,float* out){
 int i=blockIdx.x*128+threadIdx.x;
 float p[36];int bin=gather(s,i,p);
 float r=0;
 for(int j=0;j<36;j++)r+=w[bin*36+j]*p[j];
 out[i]=r;
}
