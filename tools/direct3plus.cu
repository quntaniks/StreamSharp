#define K extern "C" __global__
#define B 1024
K void gather(float *data,float *x,float *target,int offset){
 int i=blockIdx.x*128+threadIdx.x;
 int k=i/B,p=i%B;
 float val=data[69*(offset+p)+k];
 if(k<60)x[i]=val;else target[i-60*B]=val;
}
K void forward(float* x,float* w,float* y,int c,int d){
 int i=blockIdx.x*128+threadIdx.x;
 int r=i/B,p=i%B;
 float sum=w[c*d+r];
 for(int j=0;j<c;j++)sum+=w[r*c+j]*x[j*B+p];
 y[i]=d==9?sum:fmaxf(sum,.1f*sum);
}
K void loss(float* y,float* t,float* dy){
 int i=blockIdx.x*128+threadIdx.x;
 float e=y[i]-t[i];
  // Robust reconstruction plus within-tile directional gradient fidelity.
 int k=i/B;
 float grad=e*rsqrtf(e*e+.006f);
 for(int j=0;j<9;j++){
   if(abs(j/3-k/3)+abs(j%3-k%3)!=1)continue;
   int n=j*B+i%B;
   float g=e-(y[n]-t[n]);
   grad+=.19f*g*rsqrtf(g*g+.002f);
 }
 dy[i]=grad;
}
K void back(float* x,float* w,float* dy,float* dx,int c,int d){
 int i=blockIdx.x*128+threadIdx.x,r=i/B,p=i%B;
 float sum=0;
 for(int j=0;j<d;j++)sum+=w[j*c+r]*dy[j*B+p];
 dx[i]=sum*(x[i]>0?1.f:.1f);
}
K void update(float* x,float* dy,float* w,float* m,float* v,int c,int d,float lr){
 int i=blockIdx.x,r=i<c*d?i/c:i-c*d,j=i%c,p=threadIdx.x;
 float s=0;
 #pragma unroll
 for(int k=p;k<B;k+=128)s+=(i<c*d?x[j*B+k]:1.f)*dy[r*B+k];
 __shared__ float a[128];
 a[p]=s;__syncthreads();
 for(int t=64;t>0;t/=2){if(p<t)a[p]+=a[p+t];__syncthreads();}
 if(!p){
 float g=a[0]/B;
 float mm=m[i]=.9f*m[i]+.1f*g;
 float vv=v[i]=.999f*v[i]+.001f*g*g;
 w[i]-=lr*mm*rsqrtf(vv+1e-12f);
 }
}
