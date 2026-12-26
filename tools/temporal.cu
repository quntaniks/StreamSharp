// CUDA compute for FSRCNNX video fine-tuning. Activations are [C, batch, y, x].
// Each even/odd pair uses the same crop in successive frames.
#define S 32
#define A (S*S)
#define B 8
#define N (A*B)
#define MARGIN 10
#define VALID (B*(S-2*MARGIN)*(S-2*MARGIN)*4)
#define KERNEL extern "C" __global__ void
__device__ int sample_pos(int p,int k,int side,int dir){
 int x=p%S+dir*(k/side-side/2),y=(p/S)%S+dir*(k%side-side/2);
 return (unsigned)x<S && (unsigned)y<S ? (p/A)*A+y*S+x:-1;
}
KERNEL forward(float* x,float* w,float* z,float* y,float* skip,int ci,int co,int side,int kind){
 int ix=blockIdx.x*128+threadIdx.x,o=ix/N,p=ix%N;
 int count=side*side*ci;
 float v=w[count*co+o];
 for(int k=0;k<side*side;k++){
  int a=sample_pos(p,k,side,1);if(a<0)continue;
  for(int c=0;c<ci;c++)v=fmaf(w[(k*ci+c)*co+o],x[c*N+a],v);
 }
 if(kind==7)v+=skip[ix];
 z[ix]=v;
 y[ix]=(kind>0 && kind<8 && v<0.f)?v*w[(count+1)*co+o]:v;
}
__device__ float robust(float e){return e*rsqrtf(e*e+0.000064f);}
KERNEL objective(float* out,float* truth,float* grad,float* scores){
 int t=blockIdx.x*128+threadIdx.x,p=t%N,x=p%S,y=(p/S)%S;
 if(x<MARGIN||y<MARGIN||x>=S-MARGIN||y>=S-MARGIN){
  grad[t]=0.f;scores[t]=scores[t+4*N]=scores[t+8*N]=0.f;return;
 }
 float e=out[t]-truth[t];
 int paired=t^A;
 float motion=e-(out[paired]-truth[paired]);
 // Subpixel order (0,0),(0,1),(1,0),(1,1).
 int q=t/N;
 int neighbors[4]={t+((q&2)?2*N:2*N-1)-((q&2)?4*N-1:0),
                    t+((q&2)?-2*N:2*N), t+((q&1)?-N+S:N-S),t+((q&1)?-N:N)};
 float spatial=0.f,edge=0.f;
 for(int k=0;k<4;k++){
  int j=neighbors[k];
  float de=e-(out[j]-truth[j]);
  spatial+=robust(de);edge+=de*de;
 }
 grad[t]=(robust(e)+0.11f*spatial+0.24f*robust(motion))/VALID;
 scores[t]=e*e;scores[t+4*N]=motion*motion;scores[t+8*N]=edge*.25f;
}
KERNEL backward(float* dz,float* w,float* dx,float* skip,int ci,int co,int side,int kind){
 int ix=blockIdx.x*128+threadIdx.x,c=ix/N,p=ix%N;
 float v=kind==1?skip[ix]:0.f;
 for(int k=0;k<side*side;k++){
  int a=sample_pos(p,k,side,-1);if(a<0)continue;
  for(int o=0;o<co;o++)v=fmaf(w[(k*ci+c)*co+o],dz[o*N+a],v);
 }
 dx[ix]=v;
}
KERNEL activation(float* dy,float* z,float* w,float* dz,int slope){
 int i=blockIdx.x*128+threadIdx.x;
 dz[i]=dy[i]*(z[i]<0.f?w[slope+i/N]:1.f);
}
KERNEL weight_grad(float* x,float* dz,float* z,float* dy,float* dw,int ci,int co,int side){
 int i=blockIdx.x,row=i/co,o=i%co,k=row/ci,c=row%ci;
 int tid=threadIdx.x;
 float sum=0.f;
 for(int p=tid;p<N;p+=128){
  int t=o*N+p;
  if(row==side*side*ci)sum+=dz[t];
  else if(row>side*side*ci)sum+=fminf(z[t],0.f)*dy[t];
  else {
   int a=sample_pos(p,k,side,1);
   if(a>=0)sum=fmaf(x[c*N+a],dz[t],sum);
  }
 }
 __shared__ float acc[128];acc[tid]=sum;__syncthreads();
 for(int d=64;d>0;d>>=1){if(tid<d)acc[tid]+=acc[tid+d];__syncthreads();}
 if(tid==0)dw[i]=acc[0];
}
KERNEL update(float* w,float* dw,float* m,float* v,float* w0,int n,int iter,int steps){
 int i=blockIdx.x*128+threadIdx.x;if(i>=n)return;
 float g=dw[i]+0.00012f*(w[i]-w0[i]);
 float rate=(0.000001f+0.000031f*(.5f+.5f*cosf(3.14159265f*iter/steps)))*fminf(1.f,iter/80.f);
 m[i]=0.9f*m[i]+0.1f*g;
 v[i]=0.999f*v[i]+0.001f*g*g;
 float d=(m[i]/(1.f-powf(.9f,(float)iter)))/(sqrtf(v[i]/(1.f-powf(.999f,(float)iter)))+1.e-7f);
 if(n==816 && i<800 && i%32>=16)rate*=12.f; w[i]-=rate*fminf(2.f,fmaxf(-2.f,d));
}

