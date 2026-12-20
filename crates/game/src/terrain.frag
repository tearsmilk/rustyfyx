float hash(vec2 p) {
    vec3 a=fract(vec3(p.xyx)*vec3(.1031,.1030,.0973));
    a+=dot(a,a.yzx+33.33);
    return fract((a.x+a.y)*a.z);
}
// Lightmap.getBrightness for a dimension with zero ambient light.
float brightness(float level) {
    float v=clamp(level,0.,1.);
    return v/(4.-3.*v);
}
void main(){
    float dist=length(relative);
    float packedState=floor(info.x+0.5);
    float kind=mod(packedState,32.);
    vec2 px=floor(uv*12.);
    float shade=tint.a*1.25;
    bool top=info.y>1.5;
    float tile=floor((info.y-(top?2.:0.))*127.+.5);
    vec2 seed=vec2(tile,tile*3.);
    float n=hash(px+seed);
    float grain=(n-.5)*.11+(hash(floor(px*.5)+seed)-.5)*.085;
    vec3 base=tint.rgb;
    if(abs(kind-1.)<.1 && !top && 11.-px.y<8.+floor(hash(vec2(px.x,3.))*2.))
        base=vec3(.53,.323,.203)*shade;
    if(abs(kind-3.)<.1 && !top)
        grain+=(hash(vec2(px.x,5.))-.5)*.18;
    if(abs(kind-4.)<.1 || abs(kind-5.)<.1)
        grain+=(hash(floor(px*.36)+seed)-.5)*.23;
    if(abs(kind-7.)<.1){
        float sparkle=hash(vec2(floor(px.x*.22),px.y)+seed+floor(Eye.w*1.6));
        grain=step(.92,sparkle)*.21+(n-.5)*.035;
        base+=vec3(.38,.23,.13)*pow(max(0.,dot(normalize(relative.xz),normalize(vec2(-.84,-.61)))),22.);
    }
    vec3 rgb=base*mix(vec3(.86,.95,1.08),vec3(1.,1.,1.),smoothstep(.5,.96,shade))+grain*(1.-smoothstep(8.,34.,dist));
    // 8 x 9 atlas, nearest sampling. Transparent slots keep the demo material.
    float slot=floor(packedState/32.);
    if(abs(kind-7.)<.1) slot=40.+mod(floor(Eye.w*10.),32.);
    vec2 faceUV=uv;
    vec2 cellIndex=vec2(mod(slot,8.),floor(slot/8.));
    vec4 texel=sampleBlock((cellIndex+clamp(faceUV,.001,.999))/vec2(8.,9.));
    if(texel.a>.0) rgb=texel.rgb*shade;
    float sky=brightness(info.z);
    float block=brightness(info.w);
    vec3 skyColor=mix(vec3(.12,.17,.31),vec3(.95,.97,1.),Daylight);
    float v=2.*info.w-1.;
    vec3 lampColor=mix(vec3(1.,.61,.26),vec3(1.),.9*v*v);
    vec3 lighting=vec3(.055,.058,.075)+skyColor*sky+1.4*block*lampColor;
    if(abs(kind-17.)<.1) {
        if(texel.a==0.) rgb=mix(vec3(.76,.38,.09),vec3(1.,.94,.59),smoothstep(.2,.72,n));
    } else {
        rgb*=min(lighting,vec3(1.15));
    }
    float fog=smoothstep(14.,50.,dist);
    vec3 haze=mix(vec3(.47,.725,.855),vec3(1.,.876,.716),smoothstep(.52,1.,fog));
    // Keep enclosed, unlit spaces dark even when distant.
    haze=mix(vec3(.064,.102,.205),haze,Daylight);
    out_color=vec4(mix(rgb,haze,fog*clamp(2.*sky,0.,1.)),1.);
}
