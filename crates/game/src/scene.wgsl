// Row layout matches the std140 Frame block in both GLSL fragments.
struct Frame {
    clip: mat4x4<f32>,
    eye: vec4<f32>,
    look: vec4<f32>,
    selection_center: vec4<f32>,
    viewport: vec4<f32>,
}
@group(0) @binding(0) var<uniform> frame: Frame;

struct Sky {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(perspective, centroid) screen: vec2<f32>,
}
@vertex fn sky(@builtin(vertex_index) i: u32) -> Sky {
    let xy = array(vec2f(-1,-1), vec2f(3,-1), vec2f(-1,3))[i];
    return Sky(vec4f(xy, 1, 1), xy);
}

struct Land {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(perspective, centroid) uv: vec2<f32>,
    @location(1) @interpolate(perspective, centroid) relative: vec3<f32>,
    @location(2) @interpolate(perspective, centroid) tint: vec3<f32>,
    @location(3) @interpolate(perspective, centroid) info: vec4<f32>,
}
@vertex fn terrain(@location(0) position:vec3f, @location(1) uv:vec2f,
                   @location(2) rgb:vec3f, @location(3) info:vec4f) -> Land {
    return Land(frame.clip * vec4f(position,1), uv, position-frame.eye.xyz, rgb, info);
}

@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var atlas_filter: sampler;

struct ColorVertex {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
}
@vertex fn selection(@builtin(vertex_index) i:u32) -> ColorVertex {
    let axis = i / 8u;
    var corner: vec3f;
    corner[axis] = f32(i & 1u);
    corner[(axis+1u)%3u] = f32((i >> 1u) & 1u);
    corner[(axis+2u)%3u] = f32((i >> 2u) & 1u);
    let pos = frame.selection_center.xyz + (corner - 0.5) * vec3f(1.007,frame.selection_center.w+0.007,1.007);
    return ColorVertex(frame.clip * vec4f(pos,1),vec4f(0.157,0.157,0.204,1),vec2f(-1));
}
@vertex fn hud(@location(0) xy:vec2f, @location(1) color:vec4f, @location(2) uv:vec2f) -> ColorVertex {
    let clip = xy / frame.viewport.xy * vec2f(2,-2) + vec2f(-1,1);
    return ColorVertex(vec4f(clip,0,1),color,uv);
}
@fragment fn solid(in:ColorVertex) -> @location(0) vec4f {
    if (in.uv.x >= 0.0) {
        return textureSampleLevel(atlas,atlas_filter,in.uv,0.0)*in.color;
    }
    return in.color;
}
