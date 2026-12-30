// Add to poly21.cu with DIRECT360 defined. Fit corrections to the frozen spatial model.
__device__ int features24(const float* s,const float* f,const float* w,int i,float* z,float& base){
 float p[36];int b=gather(s,i,p);base=0;
 for(int j=0;j<36;j++)base+=w[b*36+j]*p[j];
 int x=i%1920/3,y=i/1920/3;
 for(int j=0;j<9;j++){
  int k=at(x+j%3-1,y+j/3-1);
  for(int c=0;c<4;c++)z[4*j+c]=f[k*4+c];
 }
 float ctr=s[at(x,y)];
 z[36]=s[at(x-1,y)]+s[at(x+1,y)]-2*ctr;
 z[37]=s[at(x,y-1)]+s[at(x,y+1)]-2*ctr;
 z[38]=s[at(x-1,y-1)]+s[at(x+1,y+1)]-2*ctr;
 z[39]=s[at(x+1,y-1)]+s[at(x-1,y+1)]-2*ctr;
 return b;
}
extern "C" __global__ void learn24(const float* s,const float* f,const float* w,const float* truth,float* stats,long long offset){
 int i=(blockIdx.x*128+threadIdx.x)*13+offset;
 if(i>=2073600)return;
 float z[40],base;int b=features24(s,f,w,i,z,base);
 float* g=stats+b*41*41;
 for(int j=0;j<40;j++){
  if(z[j]==0.f)continue;
  for(int k=j;k<40;k++)atomicAdd(g+j*41+k,z[j]*z[k]);
  atomicAdd(g+j*41+40,z[j]*(truth[i]-base));
 }
 atomicAdd(g+1680,1.f);
}
extern "C" __global__ void infer24(const float* s,const float* f,const float* w,const float* model,unsigned char* outputs){
 int i=blockIdx.x*128+threadIdx.x;
 float z[40],base;int b=features24(s,f,w,i,z,base);
 float spatial=0,temporal=0;
 for(int j=0;j<36;j++)temporal+=z[j]*model[b*40+j];
 for(int j=36;j<40;j++)spatial+=z[j]*model[b*40+j];
 outputs[i]=min(255.f,max(0.f,base+0.5f));
 outputs[2073600+i]=min(255.f,max(0.f,base+0.5f+fminf(12.f,fmaxf(-12.f,spatial))));
 outputs[4147200+i]=min(255.f,max(0.f,base+0.5f+fminf(12.f,fmaxf(-12.f,spatial+temporal))));
}
