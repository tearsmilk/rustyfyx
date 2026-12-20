float hash(vec2 p) {
    vec3 a=fract(vec3(p.xyx)*vec3(.1031,.1030,.0973));
    a+=dot(a,a.yzx+33.33);
    return fract((a.x+a.y)*a.z);
}
void main() {
    float sy=sin(Look.x),cy=cos(Look.x),sp=sin(Look.y),cp=cos(Look.y);
    vec3 front=vec3(sy*cp,sp,-cy*cp),right=vec3(cy,0.,sy);
    vec3 ray=normalize(front+(right*screen.x*Look.z+cross(right,front)*screen.y)*Look.w);
    vec3 light=normalize(vec3(-.81,.215,-.73));
    float glow=max(dot(light,ray),0.);
    vec3 sky=mix(vec3(1.,.876,.716),vec3(.32,.725,.95),smoothstep(.0,.31,ray.y));
    sky=mix(sky,vec3(.12,.43,.79),smoothstep(.44,1.,ray.y));
    sky+=vec3(.29,.16,.07)*pow(glow,12.);
    vec3 sun=abs(ray-light);
    if(max(sun.y,abs(dot(ray-light,normalize(vec3(-light.z,0.,light.x)))))<.056 && glow>.9)sky=vec3(1.,1.,.89);
    if(ray.y>.055){
        vec2 uv=ray.xz/ray.y;
        vec2 cell=floor(uv*vec2(4.,8.));
        vec2 cloud=floor(cell/vec2(5.,3.));
        float n=hash(cloud)*.68+hash(floor(cell/vec2(2.,2.)))*.32;
        float density=smoothstep(.56,.70,n)*smoothstep(.055,.19,ray.y);
        vec3 vapor=mix(vec3(.94,.892,.87),vec3(1.,.996,.947),step(.72,n));
        sky=mix(sky,vapor,.89*density*(1.-smoothstep(.97,.997,glow)));
    }
    vec3 night=mix(vec3(.064,.102,.205),vec3(.012,.018,.064),smoothstep(0.,.78,ray.y));
    if(ray.y>.055){
        vec2 stars=ray.xz/(1.+ray.y)*195.;
        float star=hash(floor(stars)+vec2(54.,13.));
        vec2 center=abs(fract(stars)-.5);
        if(star>.993 && max(center.x,center.y)<.19)
            night+=vec3(.84,.9,1.)*smoothstep(.055,.29,ray.y);
    }
    if(max(sun.y,abs(dot(ray-light,normalize(vec3(-light.z,0.,light.x)))))<.043 && glow>.9)
        night=vec3(.82,.89,1.);
    night+=vec3(.06,.085,.16)*pow(glow,24.);
    out_color=vec4(mix(night,sky,Daylight),1.);
}
