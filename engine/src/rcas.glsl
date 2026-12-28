// FidelityFX Super Resolution Sample
//
// Copyright (c) 2021 Advanced Micro Devices, Inc. All rights reserved.
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files(the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and / or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions :
// The above copyright notice and this permission notice shall be included in
// all copies or substantial portions of the Software.
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
// THE SOFTWARE.
// Adapted from FsrRcasF, GPUOpen-Effects/FidelityFX-FSR, ffx-fsr/ffx_fsr1.h
// Revision a21ffb8f6c13233ba336352bdff293894c706575. Luma-only WebGL port.
uniform float rcasStrength;
float rcasDelta(float e,vec4 ring,float support){
    float mn4=min(min(ring.x,ring.y),min(ring.z,ring.w));
    float mx4=max(max(ring.x,ring.y),max(ring.z,ring.w));
    float lo=min(mn4,e),hi=max(mx4,e);
    float sum4=dot(ring,vec4(1.));
    float nz=1.-.5*clamp(abs(.25*sum4-e)/max(hi-lo,.0001),0.,1.);
    float hitMin=lo/max(4.*mx4,.0001);
    float hitMax=(1.-hi)/min(4.*mn4-4.,-.0001);
    float lobe=clamp(max(-hitMin,hitMax),-.1875,0.)*nz*rcasStrength;
    float resolved=(e+lobe*sum4)/(1.+4.*lobe);
    // StreamSharp limits new halos and backs off when earlier frames disagree.
    float limit=min(.018,.2*(hi-lo));
    return clamp(resolved-e,-limit,limit)*mix(.45,1.,support);
}
