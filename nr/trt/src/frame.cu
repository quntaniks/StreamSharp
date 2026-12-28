// TensorRT SRVGG residuals use channel-first half storage and 4x pixel shuffle.
typedef unsigned short Half;
__device__ Half half_of(float f){Half h;asm("cvt.rn.f16.f32 %0,%1;":"=h"(h):"f"(f));return h;}
__device__ float value(Half h){float f;asm("cvt.f32.f16 %0,%1;":"=f"(f):"h"(h));return f;}
__device__ unsigned char byte_of(float v){return (unsigned char)fminf(255.f,fmaxf(0.f,v+.5f));}
extern "C" __global__ void prepare(const uchar4* raw,Half* x){
 int p=blockIdx.x*128+threadIdx.x;
 uchar4 a=raw[p];
 x[p]=half_of(a.x/255.f);x[p+230400]=half_of(a.y/255.f);x[p+460800]=half_of(a.z/255.f);
}
__device__ float fetch(const Half* out,int p,int c,int i,int j){
 return value(out[(16*c+4*j+i)*230400+p]);
}
// Exact area reduction 4x -> 3x. Each 3x phase uses two 4x samples per axis.
__device__ float channel(const Half* out,int p,int c,int i,int j,float base){
 float a=.25f*(i+1),b=.25f*(j+1);
 float r0=fetch(out,p,c,i,j)*(1-a)+a*fetch(out,p,c,i+1,j);
 float r1=fetch(out,p,c,i,j+1)*(1-a)+a*fetch(out,p,c,i+1,j+1);
 return fminf(255.f,fmaxf(0.f,base+255.f*((1-b)*r0+b*r1)));
}
extern "C" __global__ void finish(const uchar4* raw,const Half* out,unsigned char* dst){
 int idx=blockIdx.x*128+threadIdx.x;
 int x=(idx%960)*2,y=(idx/960)*2;
 float u=0,v=0;
 for(int j=0;j<2;j++)for(int i=0;i<2;i++){
  int a=x+i,b=y+j,p=(b/3)*640+a/3;
  uchar4 s=raw[p];
  float r=channel(out,p,0,a%3,b%3,s.x);
  float g=channel(out,p,1,a%3,b%3,s.y);
  float blue=channel(out,p,2,a%3,b%3,s.z);
  // Retain some measured texture on skin and temper high-contrast overshoot.
  int dx=min(639,max(0,a/3+a%3-1)),dy=min(359,max(0,b/3+b%3-1));
  uchar4 u1=raw[b/3*640+dx],u2=raw[dy*640+a/3],u3=raw[dy*640+dx];
  float br=(4*s.x+2*u1.x+2*u2.x+u3.x)/9.f;
  float bg=(4*s.y+2*u1.y+2*u2.y+u3.y)/9.f;
  float bb=(4*s.z+2*u1.z+2*u2.z+u3.z)/9.f;
  float warm=fminf(1.f,fmaxf(0.f,(br-bg-4.f)/22.f))*fminf(1.f,fmaxf(0.f,(bg-bb+4.f)/15.f));
  float contrast=fabsf((br-r)*.2126f+(bg-g)*.7152f+(bb-blue)*.0722f);
  float mix=.19f+.13f*warm+.16f*fminf(1.f,contrast/48.f);
  r+=mix*(br-r);g+=mix*(bg-g);blue+=mix*(bb-blue);
  float l=.2126f*r+.7152f*g+.0722f*blue;
  dst[b*1920+a]=byte_of(16.f+l*(219.f/255.f));
  u+=(blue-l)*.11835f;
  v+=(r-l)*.13946f;
 }
 dst[2073600+idx]=byte_of(128+u);dst[2592000+idx]=byte_of(128+v);
}
