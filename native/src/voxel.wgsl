struct View {
    view_proj: mat4x4<f32>,
    inverse_view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    selection: vec4<f32>,light:vec4<f32>, realm:vec4<f32>,
};
@group(0) @binding(0) var<uniform> camera: View;
@group(0) @binding(1) var atlas: texture_2d<f32>;
struct Surface {
    @builtin(position) clip: vec4<f32>,
    @location(0) pos: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) @interpolate(flat) tile: u32,
    @location(3) @interpolate(flat) light:u32,
    @location(4) face_uv: vec2<f32>,
    @location(5) @interpolate(flat) brightness: f32,
};
fn horizon(dir: vec3<f32>) -> vec3<f32> {
    return mix(vec3(0.75,0.86,0.88),vec3(0.24,0.55,0.79),smoothstep(-0.12,0.78,dir.y));
}
@vertex fn terrain(@builtin(vertex_index) vertex: u32, @location(0) pos: vec3<f32>, @location(1) color: vec3<f32>, @location(2) tile: u32) -> Surface {
    var out: Surface;
    out.clip = camera.view_proj * vec4(pos,1.);
    // Each cuboid face is two triangles; these coordinates stay on its surface.
    let k = vertex % 6u;
    out.face_uv = vec2<f32>(select(0.,1., k==1u || k==2u || k==4u), select(0.,1.,k==2u || k>=4u));
    out.pos = pos;
    out.color = color;
    out.tile=tile & (511u | 262144u);
    out.light=(tile>>9u)&511u;
    let sky_light = f32(out.light >> 4u) / 15.;
    let block_light = f32(out.light & 15u) / 15.;
    out.brightness = 0.045 + 0.955 * max(camera.eye.w * pow(sky_light, 1.65), pow(block_light, 1.4));
    return out;
}
fn hash(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q,q.yzx+vec3(33.33));
    return fract((q.x+q.y)*q.z);
}
@fragment fn material(s: Surface) -> @location(0) vec4<f32> {
    let normal = normalize(cross(dpdx(s.pos),dpdy(s.pos)));
    let inside = s.pos + normal*0.001;
    let view = s.pos-camera.eye.xyz;
    let dist = length(view);
    let noise = (hash(floor(inside*8.))-0.5)*0.085*(1.-smoothstep(18.,48.,dist));
    let mottling = (hash(floor(inside))-0.5)*0.065;
    var base = s.color*(1.+noise+mottling);
    // Grass overhang follows the voxel top. Bark varies in vertical strips.
    let ratio = s.color.r/max(s.color.g,0.001);
    let fine = floor(inside*8.);
    if(abs(normal.y)<0.1 && abs(ratio-1.529)<0.01) {
        let rim = 0.8+0.12*hash(vec3(fine.x,0.,fine.z));
        if(fract(inside.y)>rim){base=vec3(0.37,0.50,0.22)*(1.+noise);}
    }
    if(abs(ratio-1.414)<0.01 && abs(s.color.b/s.color.g-0.586)<0.02 && abs(normal.y)<0.1) {
        base*=0.82+0.30*hash(vec3(fine.x,floor(fine.y/5.),fine.z));
    }
    let atlas_tile=s.tile&511u;
    if(atlas_tile < 384u && dist < 95.) {
        var uv = vec2(s.pos.x,-s.pos.y);
        if(abs(normal.y)>0.5) {uv=s.pos.xz;} else if(abs(normal.x)>0.5) {uv=vec2(s.pos.z,-s.pos.y);}
        let tile_origin = vec2<i32>(i32(atlas_tile%16u),i32(atlas_tile/16u))*16;
        let texel = textureLoad(atlas, tile_origin + vec2<i32>(floor(fract(uv)*16.)),0);
        let face = select(select(0.78,0.89,abs(normal.z)>0.5),select(0.58,1.,normal.y<0.),abs(normal.y)>0.5);
        let surface_color=select(texel.rgb*face, s.color*(0.55 + 0.85*dot(texel.rgb,vec3(0.30,0.59,0.11))),(s.tile & 262144u) != 0u);
        base=mix(base,surface_color*(1.+mottling),texel.a*(1.-smoothstep(36.,95.,dist)));
    }
    if(atlas_tile == 510u) {
        base = s.color * (0.95 + 0.1 * hash(vec3(floor(s.face_uv * 8.), 0.)));
    }
    if(atlas_tile != 510u && camera.selection.w>0. && all(floor(inside)==camera.selection.xyz)) {
        let damage = camera.realm.w;
        if damage > 0. {
            var uv = fract(inside.xy);
            if abs(normal.y)>0.5 {uv=fract(inside.xz);} else if abs(normal.x)>0.5 {uv=fract(inside.zy);}
            let q = floor(uv*32.)/32. - vec2(0.5);
            let angle = atan2(q.y,q.x);
            let radius = length(q);
            let jag = hash(vec3(floor(radius*24.),0.,3.)) * 0.28;
            let seam = abs(sin(angle * 3. + jag + radius*2.));
            if radius < 0.08 + damage*0.63 && seam*max(radius,0.025) < 0.032 {base*=0.23;}
        }
        let edge = abs(fract(inside)-0.5);
        if(max(min(edge.x,edge.y),max(min(edge.x,edge.z),min(edge.y,edge.z)))>0.475){base*=0.55;}
    }
    if camera.realm.x>0.5 {
        let hell=camera.realm.x<1.5;
        let fog=select(vec3(0.085,0.06,0.12),vec3(0.29,0.085,0.05),hell);
        let glow=select(f32(s.light&15u)/15.,0.7,s.light>255u);
        let ambient=select(0.56,0.34,hell);
        return vec4(mix(base * mix(ambient,1.,glow),fog,smoothstep(20.,select(100.,62.,hell),dist)*0.95),1.);
    }
    let glow = camera.light.w * clamp(1. - distance(s.pos, camera.light.xyz) / 12., 0., 1.);
    base *= select(s.brightness, max(camera.eye.w, glow), s.light > 255u);
    return vec4(mix(base,camera.eye.w*horizon(normalize(view)),smoothstep(66.,150.,dist)*0.93),1.);
}
struct Sky {
    @builtin(position) pos: vec4<f32>,
    @location(0) ray: vec3<f32>,
    @location(1) @interpolate(flat) sun: vec3<f32>,
    @location(2) @interpolate(flat) basis: vec3<f32>,
    @location(3) @interpolate(flat) up: vec3<f32>,
};
@vertex fn sky_vertex(@builtin(vertex_index) index: u32) -> Sky {
    let xy = vec2(f32((index<<1u)&2u),f32(index&2u))*2.-1.;
    let far = camera.inverse_view_proj * vec4(xy, 0.8, 1.);
    let theta = camera.realm.y * 6.2831853;
    let sun = normalize(vec3(cos(theta), sin(theta), 0.23));
    let basis = normalize(cross(sun, vec3(0., 0., 1.)));
    // The homogeneous ray is affine in screen coordinates.
    return Sky(vec4(xy,1.,1.), far.xyz - camera.eye.xyz * far.w, sun, basis, cross(basis, sun));
}
@fragment fn sky(s: Sky) -> @location(0) vec4<f32> {
    let dir = normalize(s.ray);
    if camera.realm.x>1.5 {let dust=hash(floor(dir*230.));return vec4(vec3(0.065,0.04,0.095)+dust*dust*0.043,1.);}
    if camera.realm.x>0.5 {return vec4(mix(vec3(0.3,0.09,0.045),vec3(0.16,0.035,0.035),smoothstep(-0.1,0.8,dir.y)),1.);}
    let sun = s.sun;
    let moon=-sun;
    var rgb = horizon(dir);
    rgb += vec3(0.3,0.21,0.08)*pow(max(0.,dot(dir,sun)),30.);
    let dusk=(1.-smoothstep(0.,0.32,abs(sun.y)))*max(0.,1.-abs(dir.y)*3.);
    rgb=mix(rgb,vec3(0.91,0.43,0.21),dusk*max(0.,dot(dir,sun))*0.76);
    let disc=vec2(dot(dir,s.basis),dot(dir,s.up));
    let box=max(abs(disc.x),abs(disc.y));
    let night=1.-smoothstep(-0.20,0.12,sun.y);
    let grid=floor(dir*240.);
    if(dir.y>0.05 && hash(grid)>0.9975){rgb+=vec3(1.)*night;}
    if(box<0.039 && dot(dir,sun)>0.9 && dir.y>0.){rgb=vec3(1.,0.97,0.83);}
    if(box<0.031 && dot(dir,moon)>0.9 && dir.y>0.) {
        let lit=cos(camera.realm.z*0.785398+acos(clamp(disc.x/0.031,-1.,1.)))>0.;
        rgb=mix(vec3(2.3,2.45,2.65),vec3(0.17,0.23,0.31),select(0.,0.87,lit)*min(1.,camera.realm.z));
    }
    if(dir.y>0.06){
        let uv = floor((camera.eye.xz+dir.xz*(125.-camera.eye.y)/dir.y)/vec2(20.,12.));
        let clouds = smoothstep(0.43,0.68,hash(vec3(uv,1.))*0.36+hash(vec3(floor(uv/3.),7.))*0.64);
        rgb=mix(rgb,vec3(0.91,0.94,0.92),clouds*smoothstep(0.08,0.29,dir.y)*0.74);
    }
    return vec4(rgb*camera.eye.w,1.);
}
