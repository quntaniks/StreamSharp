#define K extern "C" __global__
#define B 1024
K void gather(float *data,float *x,float *target,int offset){
 int i=blockIdx.x*128+threadIdx.x;
 int k=i/B,p=i%B;
 float val=data[ROW*(offset+p)+k];
 if(k<INPUT)x[i]=val;else target[i-INPUT*B]=val;
}
K void future(float *data,float *x,int offset){
 int i=blockIdx.x*128+threadIdx.x;
 x[i]=data[ROW*(offset+i%B)+INPUT+9+i/B];
}
// Stop-gradient EMA target, normalized separately for each sample.
K void latent(float *pred,float *teacher,float *grad,float *data,int offset){
 int k=threadIdx.x,p=blockIdx.x,i=k*B+p;
 __shared__ float sum[128],sq[128];
 float t=teacher[i];
 sum[k]=t;sq[k]=t*t;__syncthreads();
 for(int d=64;d;d/=2){
   if(k<d){sum[k]+=sum[k+d];sq[k]+=sq[k+d];}
   __syncthreads();
 }
 float mean=sum[0]/128.f;
 float target=(t-mean)*rsqrtf(fmaxf(0.f,sq[0]/128.f-mean*mean)+1e-5f);
 float e=pred[i]-target;
 grad[i]=data[ROW*(offset+p)+ROW-1]*e*rsqrtf(e*e+.01f)*(pred[i]>0?1.f:.1f);
}
K void merge(float *x,float *head,float *grad,float *dx){
 int i=blockIdx.x*128+threadIdx.x;
 float s=0;
 for(int j=0;j<128;j++)s+=head[j*128+i/B]*grad[j*B+i%B];
 dx[i]+=.016f*s*(x[i]>0?1.f:.1f);
}
K void ema(float *target,float *student,int n){
 int i=blockIdx.x*128+threadIdx.x;
 if(i<n)target[i]+=.004f*(student[i]-target[i]);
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
#if INPUT == 120
 // The wider net favors fidelity over residual contrast on soft edges.
 float grad=e*2.9f+.38f*e*rsqrtf(e*e+.006f);
 const float direction=.17f, energy=.04f;
#else
 float grad=e*rsqrtf(e*e+.006f);
 const float direction=.27f, energy=.085f;
#endif
 for(int j=0;j<9;j++){
   if(abs(j/3-k/3)+abs(j%3-k%3)!=1)continue;
   int n=j*B+i%B;
   float g=e-(y[n]-t[n]);
   grad+=direction*g*rsqrtf(g*g+.001f);
   // Match local residual gradient energy, with a bounded penalty on false texture.
   float pred=y[i]-y[n], ref=t[i]-t[n];
   float mag=sqrtf(pred*pred+.0004f), goal=sqrtf(ref*ref+.0004f);
   grad+=energy*(mag-goal)*rsqrtf((mag-goal)*(mag-goal)+.001f)*pred/mag;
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
