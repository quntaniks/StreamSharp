// Match backwards in low-resolution space. Keep the fractional phase.
void main(){
 float refY[9];vec2 grad[9];float a=.0005,b=0.,d=.0005;
 vec2 x=vec2(stepSize.x,0.),z=vec2(0.,stepSize.y);
 for(int k=0;k<9;k++){
    vec2 p=coord+stepSize*vec2(float(k-3*(k/3)-1),float(k/3-1));
    refY[k]=y(texture2D(t0,p).rgb);
    vec2 g=.5*vec2(y(texture2D(t0,p+x).rgb)-y(texture2D(t0,p-x).rgb),
                     y(texture2D(t0,p+z).rgb)-y(texture2D(t0,p-z).rgb));
    grad[k]=g;a+=g.x*g.x;b+=g.x*g.y;d+=g.y*g.y;
 }
 float best=100.;vec2 shift=vec2(0.),rhs=vec2(0.);
 for(int j=0;j<25;j++){
    vec2 delta=vec2(float(j-5*(j/5)-2),float(j/5-2));
    float cost=.002*dot(delta,delta);vec2 sum=vec2(0.);
    for(int k=0;k<9;k++){
        vec2 p=coord+stepSize*(delta+vec2(float(k-3*(k/3)-1),float(k/3-1)));
        float e=y(texture2D(t1,p).rgb)-refY[k];
        cost+=abs(e);sum-=e*grad[k];
    }
    if(cost<best){best=cost;shift=delta;rhs=sum;}
 }
 vec2 f=clamp(mat2(d,-b,-b,a)*rhs/(a*d-b*b),-.6,.6);
 vec2 flow=floor(3.*(shift+f)+.5);
 float err=0.;
 for(int k=0;k<9;k++){
    vec2 p=coord+stepSize*(flow/3.+vec2(float(k-3*(k/3)-1),float(k/3-1)));
    err+=abs(y(texture2D(t1,p).rgb)-refY[k]);
 }
 gl_FragColor=vec4(flow,1.-smoothstep(.065,.29,err),best);
}
