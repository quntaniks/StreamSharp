// Nine overlapping 5x5 neighborhoods per training example. At inference each
// spatial position is evaluated only once, in shared RGBA feature maps.
K void patches(float *src,float *x,float *truth,int offset){
 int i=blockIdx.x*128+threadIdx.x,k=i/B,p=i%B;
 float *a=src+(offset+p)*58;
 if(k<9)truth[i]=a[49+k];
 int loc=k/25,j=k%25,center=7*(loc/3)+loc%3+16;
 x[i]=a[center+j%5+7*(j/5)-16]-a[center];
}
K void conv(float*x,float*w,float*y){
 int i=blockIdx.x*128+threadIdx.x,l=i/B/24,c=i/B%24,p=i%B;
 float s=w[600+c];
 for(int j=0;j<25;j++)s+=w[c*25+j]*x[(l*25+j)*B+p];
 y[i]=fmaxf(s,.1f*s);
}
K void shared_update(float*x,float*dy,float*w,float*m,float*v,float lr){
 int i=blockIdx.x,c=i<600?i/25:i-600,p=threadIdx.x;
 float s=0;
 for(int l=0;l<9;l++)for(int k=p;k<B;k+=128)
    s+=(i<600?x[(25*l+i%25)*B+k]:1.f)*dy[(24*l+c)*B+k];
 __shared__ float a[128];
 a[p]=s;__syncthreads();
 for(int t=64;t;t/=2){if(p<t)a[p]+=a[p+t];__syncthreads();}
 if(!p){
   float g=a[0]/B;
   float mm=m[i]=.9f*m[i]+.1f*g;
   float vv=v[i]=.999f*v[i]+.001f*g*g;
   w[i]-=lr*mm*rsqrtf(vv+1e-12f);
 }
}
