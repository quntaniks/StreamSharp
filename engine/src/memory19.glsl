// R,G hold measured luma and its decaying mass. B,A are a separate
// prediction and mass. Only source sample centers can deposit observations.
uniform float hasHistory;
void main(){
 vec2 phase=mod(floor(gl_FragCoord.xy),3.);
 vec4 flow=texture2D(t1,coord);
 vec2 q=coord+flow.xy*stepSize/3.;
 bool inside=all(greaterThan(q,vec2(0.)))&&all(lessThan(q,vec2(1.)));
 vec4 old=texture2D(t2,q);
 float src=y(texture2D(t0,coord).rgb);
 vec3 row=texture2D(t3,coord).rgb;
 float packedY=phase.y<1.?row.r:phase.y<2.?row.g:row.b;
 float weight=phase.x<1.?1.:phase.x<2.?256.:65536.;
 float cur=clamp(src+(mod(floor(packedY/weight),256.)-128.)/896.,0.,1.);
 float trust=inside?hasHistory*flow.z*(1.-smoothstep(.015,.065,abs(old.b-cur))):0.;
 float mass=old.g*.94*trust;
 float deposit=all(equal(phase,vec2(1.)))?1.:0.;
 float observed=(old.r*mass+src*deposit)/max(.0001,mass+deposit);
 float n=min(2.,old.a*.68*trust);
 float predicted=cur+clamp(old.b-cur,-.016,.016)*n/(1.+n);
 gl_FragColor=vec4(observed,min(8.,mass+deposit),predicted,1.+n);
}
