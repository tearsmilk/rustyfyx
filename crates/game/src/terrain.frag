#version 100
precision highp float;
varying highp vec2 uv;
varying highp vec3 relative;
varying lowp vec3 tint;
varying highp vec4 info;
uniform vec4 Eye;
float hash(vec2 p) {
    vec3 a=fract(vec3(p.xyx)*vec3(.1031,.1030,.0973));
    a+=dot(a,a.yzx+33.33);
    return fract((a.x+a.y)*a.z);
}
void main(){
    float dist=length(relative);
    float kind=info.x;
    vec2 px=floor(uv*12.);
    float tile=floor(info.y*127.+.5);
    vec2 seed=vec2(tile,tile*3.);
    float n=hash(px+seed);
    float grain=(n-.5)*.11+(hash(floor(px*.5)+seed)-.5)*.085;
    vec3 base=tint;
    if(abs(kind-1.)<.1 && info.z<.5 && px.y<8.+floor(hash(vec2(px.x,3.))*2.))
        base=vec3(.53,.323,.203)*info.w;
    if(abs(kind-3.)<.1 && info.z<.5)
        grain+=(hash(vec2(px.x,5.))-.5)*.18;
    if(abs(kind-4.)<.1 || abs(kind-5.)<.1)
        grain+=(hash(floor(px*.36)+seed)-.5)*.23;
    if(abs(kind-7.)<.1){
        float sparkle=hash(vec2(floor(px.x*.22),px.y)+seed+floor(Eye.w*1.6));
        grain=step(.92,sparkle)*.21+(n-.5)*.035;
        base+=vec3(.38,.23,.13)*pow(max(0.,dot(normalize(relative.xz),normalize(vec2(-.84,-.61)))),22.);
    }
    vec3 rgb=base*mix(vec3(.86,.95,1.08),vec3(1.,1.,1.),smoothstep(.5,.96,info.w))+grain*(1.-smoothstep(8.,34.,dist));
    float fog=smoothstep(14.,50.,dist);
    vec3 haze=mix(vec3(.47,.725,.855),vec3(1.,.876,.716),smoothstep(.52,1.,fog));
    gl_FragColor=vec4(mix(rgb,haze,fog),1.);
}
