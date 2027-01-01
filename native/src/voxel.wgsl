// Matches CameraUniform in renderer/camera.rs.
struct View {
    view_proj: mat4x4<f32>,
    sky_rays: mat4x4<f32>,
    eye: vec4<f32>,        // position, daylight
    selection: vec4<f32>,  // targeted block, presence
    light: vec4<f32>,      // source center, presence
    realm: vec4<f32>,      // dimension, day fraction, moon phase, mining progress
    range_data: vec4<f32>, // view distance, actor interpolation, camera medium, cloud, night vision and tall overworld flags
    box_min: vec4<f32>,    // world bounds, or local XZ for a sign
    box_max: vec4<f32>,
    player_offset: vec4<f32>, // local translation, show standing viewer
    lids: array<vec4<f32>, 64>, // center + half width, front direction + sin/cos
    material_frames: vec4<f32>, // prismarine, sea lantern, number of banner designs, gateway
    bells: array<vec4<f32>, 16>, // cell and signed age
    obscurity: vec4<f32>, // near, far, strength, spare
    pistons: array<vec4<i32>, 16>, // cell and presence flag for moving heads
    banners: array<vec4<u32>, 256>,
    masks: array<vec4<u32>, 192>, // 32 free + 10 stencil masks per texel
};

@group(0) @binding(0) var<uniform> camera: View;
@group(0) @binding(7) var terrain_sampler: sampler;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var skins: texture_2d_array<f32>;
@group(0) @binding(3) var items: texture_2d<f32>;
// MAX_OFFSETS in actors.rs includes 512 entities, 32 peers and the viewer.
@group(0) @binding(4) var<uniform> offsets: array<vec4<f32>, 545>;
@group(0) @binding(5) var coats: texture_2d<f32>;
// Slots 0..511 hold hull pivots, 512..544 seated necks. Pack two
// [yaw, pitch delta] pairs into each of the 256 remaining entries.
@group(0) @binding(6) var<uniform> pivots: array<vec4<f32>, 801>;

// Hull, cargo, passengers and held gear rotate around the same origin.
// Interpolate the short arc before translating the pivot toward its start.
fn ride_turn(pos: vec3<f32>, slot: u32) -> vec3<f32> {
    return turn_around(pos, pivots[slot]);
}

fn turn_around(pos: vec3<f32>, pivot: vec4<f32>) -> vec3<f32> {
    let angle = pivot.w * (1. - camera.range_data.y);
    let p = pos.xz - pivot.xz;
    let xz = pivot.xz + mat2x2f(cos(angle), -sin(angle), sin(angle), cos(angle)) * p;
    return vec3(xz.x, pos.y, xz.y);
}

// The current CPU pose is already on the track. Rotate back toward the
// preceding slope before applying yaw. Rigid parts share the axle frame.
// A seated player's upper body counter-leans over the hip as in rider.rs.
fn grade(pos: vec3f, slot: u32, peer: u32, part: u32) -> vec3f {
    let pair = pivots[545u + slot / 2u];
    let rail = select(pair.xy, pair.zw, (slot & 1u) != 0u);
    var delta = rail.y * (1. - camera.range_data.y);
    if delta == 0. { return pos; }
    let forward = vec3f(sin(rail.x), 0., cos(rail.x));
    let up = vec3f(0., 1., 0.);
    var p = pos - pivots[slot].xyz;
    var shift = vec3f(0.);
    if part != 0u {
        let pitch = pivots[peer].y;
        let prior = pitch + delta;
        let hip = 0.34 * (up * cos(pitch) - forward * sin(pitch));
        let before = 0.34 * (up * cos(prior) - forward * sin(prior));
        let lean = -asin(0.34 * sin(pitch) / 0.675);
        let old = -asin(0.34 * sin(prior) / 0.675);
        if part == 1u {
            // The gaze stays level and the neck stays centered.
            return pos + up * (before.y - hip.y + 0.675 * (cos(old) - cos(lean)));
        }
        p -= hip;
        shift = before - hip;
        delta = old - lean;
    }
    let local = vec2f(dot(p, forward), p.y);
    let c = cos(delta);
    let s = sin(delta);
    let step = mat2x2f(c, s, -s, c) * local - local;
    return pos + shift + forward * step.x + up * step.y;
}

// Vertex packing in terrain.rs. Bits 9..16 hold light unless the motion
// code is 1020..1023, in which case they carry the low eight motion bits.
const TILE_MASK = 4095u;
const BRIGHT = 1020u << 20u;
const VARIANT_TINT = 1u << 18u;
const MINIATURE = 1u << 19u;

struct Surface {
    @builtin(position) clip: vec4<f32>,
    @location(0) pos: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) @interpolate(flat) tile: u32,
    @location(3) @interpolate(flat) light: u32,
    @location(4) face_uv: vec2<f32>,
    @location(5) ambient: f32,
    @location(6) @interpolate(flat) layers: vec2<u32>,
};

// Perspective sends distant points close to z = w. Compute their
// small separation before multiplying by large world coordinates, so
// coplanar contact patches keep the same depth as the terrain below.
fn project_world(p: vec3<f32>) -> vec4<f32> {
    let point = vec4(p, 1.);
    let rows = transpose(camera.view_proj);
    let clip = camera.view_proj * point;
    return vec4(clip.xy, clip.w + dot(rows[2] - rows[3], point), clip.w);
}

fn surface(vertex: u32, pos: vec3<f32>, color: vec3<f32>, tile: u32) -> Surface {
    var out: Surface;
    out.clip = project_world(pos);
    // Each cuboid face is two triangles. These coordinates stay on its surface.
    let k = vertex % 6u;
    out.face_uv = vec2<f32>(
        select(0., 1., k == 1u || k == 2u || k == 4u),
        select(0., 1., k == 2u || k >= 4u),
    );
    out.ambient = 1.;
    out.pos = pos;
    out.color = color;
    // Reassemble the split selector above the motion and lighting fields.
    // All ones remains a flat color even after a motion index is attached.
    let selector = (tile & 511u) | ((tile >> 30u) << 9u) | ((tile >> 6u) & 2048u);
    out.tile = select(selector, 511u, selector == TILE_MASK) | (tile & (VARIANT_TINT | MINIATURE));
    out.light = select((tile >> 9u) & 255u, 511u, (tile & BRIGHT) == BRIGHT);
    return out;
}

// Draw the marked bodies at the front of the world range, behind the
// first-person hand. Center samples keep the current color and occupy
// the nearer depth. Only the outer edge of the four offset samples
// can pass the depth test. All copies follow the animated skeleton.
fn projected_rim(s: Surface, copy: u32) -> Surface {
    var out = s;
    var shift = vec2(0.);
    switch copy {
        case 1u: { shift.x = -1.; }
        case 2u: { shift.x = 1.; }
        case 3u: { shift.y = -1.; }
        case 4u: { shift.y = 1.; }
        default: {}
    }
    let rows = transpose(camera.view_proj);
    let inv_aspect = length(rows[0].xyz) / length(rows[1].xyz);
    let delta = shift * vec2(inv_aspect, 1.) * (fract(camera.range_data.w) * s.clip.w);
    let depth = select(0.0201, 0.0202, copy != 0u) * s.clip.w;
    let visible = s.clip.z >= 0. && s.clip.z <= s.clip.w;
    out.clip = vec4(s.clip.xy + delta, select(s.clip.z, depth, visible), s.clip.w);
    out.ambient = select(0., 1., copy != 0u);
    return out;
}

@fragment
fn glow_material(s: Surface) -> @location(0) vec4<f32> {
    let tile = s.tile & TILE_MASK;
    if tile >= 400u && tile < 434u {
        _ = skin_color(s, i32(tile - 400u));
    }
    if tile == 480u && textureLoad(items, vec2<i32>(floor(s.color.xy)), 0).a < 0.5 {
        discard;
    }
    return vec4(1., 0.985, 0.91, s.ambient);
}

// The rig faces -Z. Keep the bow, each half of the string and the
// corresponding wrist on the same pair of animated contact points.
fn archer_turn(p: vec3<f32>, a: f32) -> vec3<f32> {
    return vec3(p.x*cos(a) - p.z*sin(a), p.y, p.x*sin(a) + p.z*cos(a));
}

fn archer_tilt(p: vec3<f32>, a: f32) -> vec3<f32> {
    return vec3(p.x, p.y*cos(a) - p.z*sin(a), p.y*sin(a) + p.z*cos(a));
}

// Bend two equal bones about an elbow on the perpendicular bisector.
// The outward pole keeps the drawing elbow clear of the ribs.
fn archer_arm(p: vec3<f32>, joint: u32, turn: f32, height: f32, hand: vec3<f32>) -> vec3<f32> {
    let side = select(-1., 1., joint < 76u);
    let shoulder = archer_turn(vec3(side * 0.3125, height, 0.), turn);
    let span = hand - shoulder;
    let axis = normalize(span);
    let pole = vec3(side, -0.42, 0.38);
    let bend = normalize(pole - axis * dot(pole, axis));
    let len = 11. / 32.;
    let elbow = (shoulder + hand) * 0.5 + bend * sqrt(max(0., len*len - dot(span, span)*0.25));
    let forearm = (joint & 1u) != 0u;
    let start = select(shoulder, elbow, forearm);
    let bone = start - select(elbow, hand, forearm);
    let y = normalize(bone);
    let x = normalize(cross(y, select(vec3(0., 0., 1.), vec3(0., -1., 0.), abs(y.z) > 0.9)));
    let d = p - vec3(side * 0.3125, select(1.25, 0.90625, forearm), 0.);
    return start + x*d.x + bone*(d.y/len) + cross(x, y)*d.z;
}

fn archer(p: vec3<f32>, joint: u32, pose: u32, stride: f32, pull: f32, pitch: f32, chant: f32, caster: bool) -> vec3<f32> {
    let drawing = pose == 3u && chant == 0.;
    let lift = smoothstep(0., select(1., 0.42, drawing), pull);
    let tension = select(0., smoothstep(0.34, 1., pull), drawing);
    let extension = select(lift, tension, drawing);
    let turn = -(0.08 + 0.59 * extension) * lift;
    if joint <= 66u {
        let neck = vec3(0., 1.48, 0.);
        return neck + archer_tilt(p - neck, clamp(pitch, -0.84, 0.84));
    }
    if joint == 67u { return archer_turn(p, turn); }
    if joint >= 78u {
        let hip = vec3(0., 0.75, 0.);
        let gait = select(-stride, stride, (joint & 1u) != 0u);
        return archer_turn(hip + archer_tilt(p - hip, gait), turn * 0.48);
    }

    let eye = vec3(0., select(1.64, 1.5575, caster), 0.);
    let rest = vec3(0.3125, 0.5625, 0.);
    let aim = clamp(pitch, -1.18, 1.18);
    let angle = aim * lift;
    // Bring the bow close while nocking, then push the grip forward
    // while the string stays near the cheek. Raise the shoulder to
    // keep both elbows within reach when firing up a steep hillside.
    let high = max(0., sin(aim));
    let height = 1.25 + lift * (0.075 + 0.10*high);
    let reach = 0.545 + 0.255*extension - 0.228*high;
    let arc = 4. * lift * (1. - lift);
    let ready = mix(rest + vec3(0., 0.026, -0.17 + 0.17*stride),
                   eye + archer_tilt(vec3(0.10, -0.10, -reach), aim), lift)
                   - vec3(0., 0., 0.15*arc);
    // Both palms open outward before the spell breaks. Keep a carried bow
    // attached to its wrist throughout, with neither tension nor a nock.
    let raise = smoothstep(0., 0.58, chant);
    let palm = vec3(0.79,1.60+0.11*chant,-0.19);
    // Bring the clasped sleeves apart before the draw. An idle
    // illusionist stows the bow until the wrists part.
    let unfold = select(1., smoothstep(0., 0.21, max(pull, chant)), caster);
    let grip = mix(vec3(0.055, 0.99, -0.29), mix(ready, palm, raise), unfold);
    let nock = grip + archer_tilt(vec3(-0.07*tension, 0.10*tension, 0.125 + (0.335 - 0.17*high)*tension), angle);
    let low = mix(vec3(-0.055, 0.99, -0.29), vec3(-0.3125, 0.573, -0.08 - 0.16*stride), unfold);
    let fingers = mix(mix(low, nock, smoothstep(0., 0.21, pull)),palm*vec3(-1.,1.,1.),raise);
    if joint == 73u {
        if !drawing { return grip; }
        return fingers + unfold * archer_tilt(p*32. - vec3(0., 32., 0.), angle);
    }
    if joint >= 74u {
        var wrist = grip;
        if joint >= 76u {
            let recovery = eye + archer_tilt(vec3(-0.27, -0.05, -0.24), aim);
            wrist = select(mix(low, recovery, lift), fingers, drawing || chant > 0.);
        }
        return archer_arm(p, joint, turn, height, wrist);
    }
    let d = (p - rest) * unfold;
    let t = abs(d.y) / 0.46875;
    if joint == 70u || joint == 71u {
        let tip = grip + archer_tilt(vec3(0., sign(d.y)*0.46875, 0.125 + 0.09*tension), angle);
        return mix(nock, tip, t) + archer_tilt(vec3(d.x, 0., d.z - 0.125), angle);
    }
    return grip + archer_tilt(d + vec3(0., 0., t*t*0.09*tension), angle);
}

// Packed by Gaze::pack. The head angles are relative to the body.
// Reflect before and after solving the bow to preserve winding. Arms
// and the string keep their original hand-space center on the way in.
fn bow_input(p: vec3<f32>, joint: u32, left: bool) -> vec3<f32> {
    if !left { return p; }
    var pivot = 0.;
    if (joint >= 68u && joint <= 72u) || joint == 74u || joint == 75u { pivot = 0.3125; }
    if joint == 76u || joint == 77u { pivot = -0.3125; }
    return vec3(2. * pivot - p.x, p.yz);
}

// All positions are adult units here. Feet use distance, not combat
// progress. A strike turns the shoulders and extends the wrist, keeping
// the toes planted even if contact lands on a stationary target.
fn soldier(p: vec3<f32>, joint: u32, gaze: vec3<f32>, cycle: f32,
           lighting: u32, pose: u32, age: f32) -> vec3<f32> {
    let reach = f32(lighting >> 27u) / 31.;
    let style = (lighting >> 24u) & 7u;
    let handed = select(-1., 1., (lighting & (1u << 22u)) != 0u);
    let raising = pose == 3u;
    let striking = pose == 2u;
    let launch = select(0., smoothstep(0., 18., age + 1.), raising);
    let swing = select(0., 1. - smoothstep(0., 7., age), striking);
    let follow = select(0., sin(3.14159265 * clamp(age / 7., 0., 1.)), striking);
    let gait = 0.52 * gaze.z * sin(6.28318531 * cycle);
    let twist = select(handed * (0.34 * launch - 0.35 * swing + 0.10 * follow) + 0.12 * gaze.x, 0., style == 5u);
    if joint <= 121u {
        let neck = vec3(0., 1.34, 0.);
        return neck + archer_turn(archer_tilt(p - neck, gaze.y - 0.08 * follow), gaze.x);
    }
    if joint == 122u { return archer_turn(p, twist); }
    if joint <= 124u {
        let hip = vec3(0., 0.74, 0.);
        return hip + archer_tilt(p - hip, select(-gait, gait, joint == 124u));
    }
    let tool = joint == 127u;
    let side = select(select(-1., 1., joint == 126u), handed, tool);
    let leading = side == handed;
    let shoulder = vec3(side * 0.34375, 1.25, 0.);
    let aim = gaze.y * 0.60;
    var lift = mix(0.23 - side * gait, 1.36 + aim - 0.11 * side * gait, reach);
    var angle = 0.;
    if style == 0u {
        lift += select(0.19, 0.41, leading) * swing - 0.46 * follow;
    } else if !leading {
        lift = mix(-side * gait, 0.84 + aim, reach) - 0.50 * swing;
    } else if style == 2u {
        // Brace the shaft, thrust forward at contact and recover.
        lift = mix(0.27 - 0.42 * side * gait, 0.58, reach) + 0.33 * launch + (1.00 + aim) * swing;
        angle = mix(0.98, aim, max(launch, swing));
    } else if style >= 3u {
        lift = mix(0.34 - 0.38 * side * gait, 0.79, reach) + 2.33 * launch + (0.98 + aim) * swing;
        angle = mix(0.92, aim, launch);
    } else {
        lift = mix(0.27 - 0.41 * side * gait, 0.86, reach) + (0.87 + aim) * swing - 0.42 * follow;
        angle = mix(0.64, 1.12, reach) - 1.08 * swing - 0.94 * follow + aim;
    }
    var limb = archer_tilt(p - shoulder, lift);
    if tool {
        let center = vec3(-0.34375, 0.625, 0.);
        let wrist = archer_tilt(vec3(0., -0.625, 0.), lift);
        if style == 0u || (style >= 3u && striking) { return archer_turn(shoulder + wrist, twist); }
        limb = wrist + archer_tilt(p - center, angle);
    }
    return archer_turn(shoulder + limb, twist);
}

fn unpack_gaze(bits: u32) -> vec3<f32> {
    let pair = vec2(f32(bits & 255u), f32((bits >> 8u) & 255u));
    return vec3((pair - 127.) / 127., f32(bits >> 16u) / 255.);
}

fn wolf_gaze(sample: f32) -> vec4<f32> {
    let bits = u32(abs(sample));
    let gesture = sign(sample) * f32(bits >> 20u) / 15.;
    return vec4(unpack_gaze(bits & 65535u).xy, f32((bits >> 16u) & 15u) / 15., gesture);
}

fn wolf_roll(q: vec3<f32>, a: f32) -> vec3<f32> {
    return vec3(q.x*cos(a) - q.y*sin(a), q.x*sin(a) + q.y*cos(a), q.z);
}

// The crest reaches the shoulders after the muzzle, then the brush.
// The last four ticks let the tip settle before the coat is dry.
fn shake_roll(t: f32) -> f32 {
    let u = clamp(t / 36., 0., 1.);
    return 0.471239 * sin(u * 3.141593) * sin(u * 34.55752);
}

fn watch(p: vec3<f32>, j: u32, gaze: vec3<f32>, cycle: f32, clock: f32) -> vec3<f32> {
    var q = p;
    if j == 84u || j == 85u || j == 88u || j == 89u {
        // On contact the local toe travels exactly as far backwards as
        // the animal moves forward. Lift only on the return stroke.
        let phase = fract(cycle + select(0., 0.5, (j & 1u) != 0u));
        let weight = clamp(1. - p.y / 0.34, 0., 1.) * gaze.z;
        q.z += (0.16 - abs(phase - 0.5) * 0.64) * weight;
        q.y += 0.086 * weight * max(0., -sin(phase * 6.2831853));
    } else if j == 83u {
        q.x += 0.042 * sin(clock * 3.) * smoothstep(0.4375, 0.56, p.z);
    } else if j == 91u || j == 92u {
        // Let the two branches crackle out of phase. Specks orbit
        // independently of the conducting forks, even while at rest.
        let side = sign(p.x);
        if j == 91u {
            let energy = sin(clock * 11. + side * 1.4);
            q.x *= 1. + energy * 0.09;
            q.z += 0.048 * energy;
        } else {
            q = archer_turn(q, clock * 2.);
            q.y += 0.09 * sin(clock * 4. + side);
        }
    } else if j != 93u && j != 94u {
        let pig = j <= 82u || j == 95u;
        let classic = j == 80u || j == 95u;
        let neck = select(vec3(0., select(30., 35., j == 86u), 0.),
                          vec3(0., 24., select(-12., -10., classic)), pig) / 32.;
        if j == 82u || j == 95u {
            let flick = max(0., cos(clock * 2. + sign(q.x)));
            q.y += 0.04 * flick * flick * smoothstep(0.17, 0.32, abs(q.x));
        }
        let breath = select(0.023, 0.055, pig) * sin(clock);
        q = neck + archer_turn(archer_tilt(q - neck, gaze.y + breath), gaze.x);
    }
    return q;
}

// Both hands derive from the same grip and track as the weapon. Solve
// the elbow after mirroring, preserving triangle winding on lefties.
fn raider(p: vec3<f32>, j: u32, gaze: vec3<f32>, cycle: f32, clock: f32,
          left: bool, boar: bool, axe: bool, pose: u32, t: f32) -> vec3<f32> {
    // Same dominant side as the soldier grip when a raider swaps gear.
    let hand = select(-1., 1., left);
    let arm = (j & 3u);
    let side = select(1., -1., arm >= 2u);
    let swing = cos(cycle * 6.2831853) * gaze.z;
    let idle = 0.012 * sin(clock);
    let draw = pose == 3u;
    let released = pose == 2u;
    // A repeating shot rejoins a load in progress on the first
    // tick after recoil. Keep both hands near the stock until then.
    let load = select(0., smoothstep(0., 5., t), draw || (released && j < 135u));
    let pull = select(0., smoothstep(4., 15., t), draw);
    let aim = select(select(0., smoothstep(15., 20., t), draw),
                     1. - smoothstep(2., 8., t), released);
    let kick = select(0., exp(-t * 0.73), released);
    let unit = vec3(0.025, 1.95 / 32., 0.025);
    let origin = vec3(11., 10., 0.) * unit;
    var wrist: vec3<f32>;
    if axe {
        // The same two-bone solve holds the sleeves closed and anchors
        // the axe in the attacking hand throughout the swing.
        let extend = select(0., 1. - smoothstep(2., 8., t), released);
        let reach = select(extend, 1., pose == 1u || draw);
        let main = mix(vec3(0.068, 0.994 + idle, -0.26), vec3(0.34, 0.82, -0.28), reach)
                   + vec3(0., 0.52, -0.25) * extend;
        if j == 135u {
            return main * vec3(hand, 1., 1.) + reach * archer_tilt(p - origin, 0.47 + 0.72 * extend);
        }
        let off = mix(vec3(-0.068, 0.99 + idle, -0.26), vec3(-0.33, 0.78, -0.18), reach);
        wrist = select(main, off, arm >= 2u) * vec3(hand, 1., 1.);
    } else if j >= 135u {
        // At rest the alchemist's wrists fold across the chest. The
        // bottle inverts at the lips, or lifts above the throwing elbow.
        let sip = select(0., smoothstep(0., 7., t) * (1. - smoothstep(26., 32., t)), pose == 7u);
        let toss = select(0., 1. - smoothstep(1., 8., t), released);
        let rear = select(0., smoothstep(4., 17., t), draw);
        var main = vec3(0.069, 0.992 + idle, -0.236);
        main = mix(main, vec3(0.043, 1.419 + 0.019 * sin(t * 1.1), -0.684), sip);
        main = mix(main, vec3(0.39, 1.15, -0.31), load);
        main = mix(main, vec3(0.421, 1.59, 0.08), rear);
        main = mix(main, vec3(0.191, 1.38, -0.648), toss);
        if j == 135u {
            let tilt = sip * (1.84 + 0.12 * sin(t * 1.1)) - 0.49 * rear;
            let flask = archer_tilt(p - origin, tilt) * max(load, sip);
            return main * vec3(hand, 1., 1.) + flask;
        }
        let off = mix(vec3(-0.072, 0.985, -0.252), vec3(-0.32, 0.75, -0.153), max(max(load, sip), toss));
        wrist = select(main, off, arm >= 2u) * vec3(hand, 1., 1.);
    } else {
        let rest = vec3(0.247, 0.707 + idle, -0.173 - 0.12 * swing);
        var grip = mix(rest, vec3(0.139, 1.003, -0.236), load);
        grip = mix(grip, vec3(0.103, select(1.245, 1.377, boar), -0.243 + 0.057 * kick), aim);
        let pitch = mix(-0.119 + 0.022 * swing, 0., load) + (gaze.y + kick * 0.186) * aim;
        let mount = grip * vec3(hand, 1., 1.);
        if j >= 132u {
            var stock = p - origin;
            if j == 133u {
                stock.z += 0.25 * pull * (1. - abs(stock.x) / 0.30);
            } else if j == 134u {
                // Degenerate the bolt into the grip on the release tick.
                stock *= smoothstep(12., 15., pull * 15.);
            }
            return mount + archer_tilt(stock, pitch);
        }
        let low = vec3(-0.298, 0.642, 0.118 * swing);
        let draw_hand = vec3(-0.088, 0.187, -0.274 + 0.25 * pull);
        let brace = vec3(-0.133, -0.014, -0.206);
        let offer = mount + archer_tilt(mix(draw_hand, brace, aim) * vec3(hand, 1., 1.), pitch);
        let off = mix(low * vec3(hand, 1., 1.), offer, max(load, aim));
        wrist = select(mount, off, arm >= 2u);
    }
    // Map the two short grid segments to the same lengths as the
    // skeletal elbow solver. The bracers overlap the joint at full bend.
    let fore = (arm & 1u) != 0u;
    let dy = p.y / unit.y - select(21., 15., fore);
    let y = select(1.25, 0.90625, fore) + dy * 0.34375 / select(6., 5., fore);
    let v = vec3(p.x - side * origin.x + side * hand * 0.3125, y, p.z);
    return archer_arm(v, select(74u, 76u, side * hand < 0.) + (arm & 1u), 0., 1.25, wrist);
}

// Counter-rotating banks keep turning through each burst. The 20 tick
// instance clock loops by whole revolutions, even at low frame rates.
fn tempest(p: vec3<f32>, j: u32, gaze: vec3<f32>, clock: f32, pose: u32, t: f32) -> vec3<f32> {
    let k = j & 254u;
    let draw = select(0., smoothstep(0., 20., t), pose == 3u);
    let flash = select(0., 1. - smoothstep(0., 8., t), pose == 2u);
    let heat = draw + flash;
    var q = p;
    if k < 148u {
        let scale = select(1., 0.5, k >= 144u);
        let center = vec3(0., 2.49 * scale, 0.);
        if k == 142u || k == 146u {
            let reach = max(0., 1.45 * scale - p.y);
            let phase = clock + p.x * 1.3 / scale + p.z;
            q += reach * vec3(0.13 * sin(phase), 0.048 * cos(phase), 0.17 * cos(phase));
        }
        if j == 141u {
            let mouth = vec3(0., 59., -38.) / 32.;
            q = mouth + (q - mouth) * heat * vec3(1.3, 2.05, 1.7);
        } else if j == 145u && p.y < 1.103 {
            let lip = vec3(0., 1., -21. / 32.);
            q = lip + (q - lip) * vec3(1. + 0.35 * heat, 1. + 0.56 * heat, 1.);
        }
        q = center + archer_turn(archer_tilt(q - center, gaze.y * 0.53 + 0.13 * flash), gaze.x);
        q.y += scale * (0.045 + 0.041 * sin(clock));
    } else if k == 148u {
        let neck = vec3(0., 1.045, 0.);
        q = neck + archer_turn(archer_tilt(q - neck, gaze.y + 0.11 * flash), gaze.x);
        q.y += 0.025 * sin(clock) + 0.044 * draw;
    } else if k == 152u {
        q.x *= 1. + 0.57 * heat;
        q.z *= 1. + 0.57 * heat;
        q = archer_turn(q, clock);
    } else {
        let wind = k >= 156u;
        let side = select(-1., 1., k == 150u || k == 156u);
        let radius = 1. + select(0.033, 0.25, wind) * heat + 0.019 * sin(clock + side);
        q = archer_turn(p * vec3(radius, 1., radius), side * clock * select(1., 2., wind));
        let rise = select(0.035, 0.023, wind) * sin(clock + side);
        q.y += side * (rise - select(0.086, 0.032, wind) * heat);
    }
    return q;
}

// One pivot per articulated part, in the same space as the mesh. The
// unsigned height covers tall creatures, including a giant's shoulders.
// Neck yaw and pitch, leg strength and pose blend at one simulation sample.
fn feline_look(bits: u32) -> vec4<f32> {
    return vec4(unpack_gaze(bits & 65535u).xy, f32((bits >> 16u) & 15u) / 15., f32(bits >> 20u) / 15.);
}

// Both eyes, the crest and the lower mandible inherit the neck transform.
// The high byte of each sample holds stride, wing extension and dance.
fn bird_pose(bits: u32) -> vec3<f32> {
    return vec3(f32((bits >> 16u) & 7u)/7., f32((bits >> 19u) & 7u)/7., f32(bits >> 22u)/3.);
}

fn plumage(p: vec3<f32>, part: u32, look: vec4<f32>, stride: f32, lighting: u32, t: f32) -> vec3<f32> {
    let j = part & 255u;
    let packed = bitcast<i32>(part);
    let pivot = vec3(f32((packed << 16u) >> 24u), f32((part >> 16u) & 255u)*2.,
                     f32(packed >> 24u)) * 0.03125;
    let prev = u32(look.y);
    let now = u32(look.z);
    let gaze = mix(unpack_gaze(prev & 65535u), unpack_gaze(now & 65535u), t);
    let pose = mix(bird_pose(prev), bird_pose(now), t);
    let perch = mix(f32((lighting >> 22u) & 3u), f32((lighting >> 24u) & 3u), t) / 3.;
    let wing = pose.y;
    let music = pose.z;
    // Integer harmonics keep the 64-tick wrap continuous even at low fps.
    let clock = (f32(lighting >> 26u) + t - 1.) * 0.09817477;
    let rock = sin(clock * 10.) * music;
    let pulse = 0.5 + 0.5 * sin(clock * 18.);
    let walk = sin(6.283185 * mix(look.w, stride, t)) * pose.x * (1. - perch);
    let step = 0.017 * abs(walk);
    let voice = select(0., 0.63 + 0.37*sin(clock * 13.), (lighting & 8192u) != 0u);
    let sink = 0.106 * perch;
    var q = p;
    if j == 195u || j == 196u {
        let side = select(-1., 1., j == 196u);
        let tread = side * walk;
        // Keep toe tips out of the floor while the hocks fold behind
        // the body. The feet stay planted during the lateral sway.
        let fold = 0.68 * wing + 0.95 * perch;
        let angle = 0.50*tread - fold;
        q = pivot + archer_tilt(p - pivot, angle);
        q.y += 0.044 * abs(sin(angle)) + 0.053 * max(0., tread) - sink * 0.55;
        q.x += side * 0.027 * music;
        return q;
    }
    if j == 194u || j == 200u || j == 201u {
        if j == 200u {
            q = pivot + archer_tilt(p - pivot, -0.58 * voice);
        } else if j == 201u {
            q = pivot + archer_tilt(p - pivot, 0.15 + 0.12*sin(3.*clock) - 0.31 * voice + 0.19*wing);
        }
        let neck = vec3(0., 0.5, -0.09375);
        let nod = clamp(gaze.y, -0.55, 0.64)*(1. - music) + 0.09*voice + 0.036*sin(2.*clock);
        let pan = gaze.x*(1. - music);
        q = neck + archer_turn(archer_tilt(wolf_roll(q-neck, 0.40*rock), nod), pan);
    } else if j == 197u || j == 198u {
        let side = select(-1., 1., j == 198u);
        let lift = 0.06 + wing * (0.12 + pulse * 1.83) + 0.07 * music;
        let feather = archer_turn(p - pivot, -side * 0.36 * wing);
        q = pivot + wolf_roll(feather, side * lift);
    } else if j == 199u {
        let sweep = -0.14 * perch - 0.21 * wing + 0.07 * walk;
        q = pivot + archer_turn(archer_tilt(p - pivot, sweep), 0.10 * rock);
    }
    q.x += 0.059 * music * cos(clock * 10.);
    q.y += step - sink + 0.052*rock + 0.036*wing*pulse + 0.004*sin(2.*clock);
    return q;
}

fn feline_part(p: vec3<f32>, part: u32, sample: vec4<f32>, cycle: f32, lighting: u32, claw: f32,
               clock: f32) -> vec3<f32> {
    let j = part & 255u;
    let packed = bitcast<i32>(part);
    let root = vec3(f32((packed << 16u) >> 24u), f32((part >> 16u) & 255u) * 2.,
                    f32(packed >> 24u)) * 0.03125;
    let young = (lighting & 8192u) != 0u;
    let size = select(1., 0.5, young);
    let a = (lighting >> 22u) & 7u;
    let b = (lighting >> 25u) & 7u;
    // Same order as FelinePose. The smooth transition starts from the
    // preceding posture, including when the cat wakes partway through a nap.
    let t = smoothstep(0., 1., sample.w);
    let stalk = mix(select(0., 1., a == 1u), select(0., 1., b == 1u), t);
    let run = mix(select(0., 1., a == 2u), select(0., 1., b == 2u), t);
    let sleep = mix(select(0., 1., a == 3u), select(0., 1., b == 3u), t);
    let rest = mix(select(0., 1., a == 4u), select(0., 1., b == 4u), t);
    let hiss = mix(select(0., 1., a == 5u), select(0., 1., b == 5u), t);
    let quiet = sleep + rest;
    let stretch = run * sample.z;
    let step = fract(cycle + select(0., 0.5, j == 185u));
    let bound = sin(12.5663706 * cycle) * stretch;
    let low = (stalk * 0.068 + rest * 0.126 + sleep * select(0.191, 0.144, young)
               - hiss * 0.046 - 0.021 * bound - claw * 0.035) * size;
    let reach = (-claw * 0.113 + hiss * 0.056) * size;
    var q = p;
    if j == 184u || j == 185u {
        // Short diagonal steps at a walk, forelegs together at full gallop.
        // Keep the toes planted while folding the knees under the body.
        let distal = clamp((root.y - p.y) / max(root.y, 0.0625), 0., 1.);
        let front = root.z < 0.;
        let lead = front && root.x > 0.;
        let phase = fract(cycle + select(0., 0.5, front) + sign(root.x) * 0.085);
        let sweep = mix(0.25 - abs(step - 0.5), 0.25 - abs(phase - 0.5), run);
        let lift = mix(-sin(step * 6.2831853), -sin(phase * 6.2831853), run);
        let pace = sample.z * (1. - quiet);
        let raise = max(0., lift) * (0.091 + 0.053 * run) * pace;
        q.y += distal * size * raise - (1. - distal) * low;
        q.z += (1. - distal) * reach + distal * size
              * (sweep * 0.64 * pace - select(0.09, 0.145, front) * quiet);
        q.x += sign(root.x) * (0.044 * quiet + 0.034 * hiss) * distal * size;
        if lead && claw > 0. {
            // Sweep from the shoulder, preserving the thickness of the paw
            // and the sole as the cat reaches forward and takes its weight back.
            let joint = root + vec3(0., -low, reach);
            let planted = mix(q, joint + (p - root), claw);
            q = joint + archer_tilt(planted - joint, 1.09 * claw);
        }
        return q;
    }
    if j == 183u || j == 191u || j == 192u {
        let nod = clamp(sample.y, -0.56, 0.62) * (1. - quiet)
                  - 0.19 * rest - 0.09 * sleep + 0.16 * hiss - 0.16 * claw;
        let yaw = clamp(sample.x, -0.79, 0.79) * (1. - quiet) + 0.18 * sleep;
        var h = p - root;
        if j == 191u {
            // Close the eyelids around the center of the eye, in head space.
            h.y = mix(h.y, size * 0.0875, 0.88 * sleep + 0.38 * rest);
        } else if j == 192u {
            let base = vec3(sign(p.x) * select(0.125, 0.175, young), 0.154, -0.10) * size;
            h = base + wolf_roll(h - base, -sign(p.x) * (0.82 * hiss + 0.19 * sleep));
        }
        q = root + archer_turn(archer_tilt(wolf_roll(h, -0.33 * sleep), nod), yaw);
        q.y -= (0.038 * quiet + 0.056 * hiss) * size;
        q.z -= 0.029 * stalk * size;
    } else if j == 186u || j == 190u {
        // Straighten only the tip during pursuit. It remains attached to
        // the base while the tail swings, or wraps beside the haunch.
        let elbow = vec3(0., 0., 0.225) * size;
        let extend = 0.57 * stalk + 0.51 * run + 0.72 * quiet;
        if j == 186u {
            q = root + elbow + archer_tilt(p - root - elbow, extend);
        }
        let lift = 0.35 * run - 0.19 * stalk + 0.66 * hiss - 0.23 * quiet;
        let wag = 0.18 * sin(clock) * (1. - quiet) + 0.12 * hiss * sin(3. * clock) + 1.14 * sleep;
        q = root + archer_turn(archer_tilt(q - root, lift), wag);
    } else {
        q.y += smoothstep(0., 0.27 * size, p.y) * (0.004 * sin(clock) + hiss * 0.05) * size;
    }
    return q + vec3(0., -low, reach);
}

// The horn state comes from the mesh. Duck toward the selected runway
// independently of the gaze, tuck the feet in flight and relax on impact.
fn alpine_pose(word: u32) -> vec3<f32> {
    let n = word & 31u;
    return vec3(select(0., f32(n) / 15., n < 16u),
                select(0., (f32(n) - 16.) / 7., n >= 16u && n <= 23u),
                select(0., 1., n == 31u));
}

fn billy(p: vec3<f32>, part: u32, gaze: vec3<f32>, cycle: f32,
         lighting: u32, blend: f32, pose: u32, age: f32) -> vec3<f32> {
    let joint = part & 255u;
    let packed = bitcast<i32>(part);
    let root = vec3(f32((packed << 16u) >> 24u), f32((part >> 16u) & 255u) * 2.,
                    f32(packed >> 24u)) * 0.03125;
    let action = mix(alpine_pose(lighting >> 22u), alpine_pose(lighting >> 27u), blend);
    let low = smoothstep(0., 1., action.x);
    let hop = action.z;
    let hit = select(0., 1. - smoothstep(0., 4., age), pose == 2u);
    let size = select(1., 0.5, root.y < 0.46);
    let step = cycle * 6.2831853;
    let pace = gaze.z * (1. - hop);
    let drop = (0.172 * action.y + 0.057 * low + 0.03 * hit -
                0.025 * pace * abs(cos(step))) * size;
    let lean = (0.11 * hop - 0.114 * low + 0.064 * action.y);
    let chest = vec3(0., 0.625 * size, 0.);
    let seat = chest + vec3(0., -drop, 0.071 * hit * size);
    if joint == 216u {
        return seat + archer_tilt(p - chest, lean);
    }
    if joint == 217u {
        let neck = seat + archer_tilt(root - chest, lean);
        let chin = mix(clamp(gaze.y, -0.52, 0.49), -1.18, low) + 0.19 * hit + 0.13 * hop;
        let look_at = gaze.x * (1. - 0.86 * low);
        return neck + archer_turn(archer_tilt(p - root, chin), look_at);
    }
    let side = select(-1., 1., joint == 219u || joint == 220u);
    let back = joint >= 220u;
    let swing = 0.68 * cos(step) * pace * side;
    let bend = select(0.82, -0.62, back) * hop;
    let tuck = select(-0.27, 0.31, back) * action.y;
    let angle = swing + bend + tuck;
    // Hold the bottom corner of the cloven hoof at ground during support.
    let heel = max(0.125 * sin(angle), -0.0625 * sin(angle)) * size;
    let support = smoothstep(-0.15, 0.2, side * sin(step)) * pace;
    let floor = (root.y * (1. - cos(angle)) - heel) * (1. - hop) *
                max(1. - pace, support);
    return root + archer_tilt(p - root, angle) + vec3(0., 0.09 * hop * size - floor, 0.);
}

// Rear on the hind legs. The public fraction rises in sixths, and the
// body, head and dangling paws follow their own arcs from the same hip.
fn ice_bear(p: vec3<f32>, part: u32, gaze: vec3<f32>, cycle: f32, lighting: u32,
            blend: f32, pose: u32, age: f32) -> vec3<f32> {
    let joint = part & 255u;
    let packed = bitcast<i32>(part);
    let root = vec3(f32((packed << 16u) >> 24u), f32((part >> 16u) & 255u) * 2.,
                    f32(packed >> 24u)) * 0.03125;
    let early = lighting >> 22u;
    let late = lighting >> 27u;
    let fraction = mix(f32(early & 7u), f32(late & 7u), blend) / 6.;
    let up = fraction * fraction;
    let calling = mix(f32(early & 8u), f32(late & 8u), blend) / 8.;
    let hit = select(0., 1. - smoothstep(0., 5., age), pose == 2u);
    let hip = vec3(0., 0.75, 0.5625);
    let lifted = hip + vec3(0., -0.07 * up, -0.22 * up - 0.12 * hit);
    let tilt = 1.0995574 * up;
    let seat = lifted + archer_tilt(root - hip, tilt);
    if joint == 209u {
        return seat + archer_tilt(p - root, tilt);
    }
    if joint == 210u || joint == 215u {
        var v = p - root;
        if joint == 215u {
            let hinge = vec3(0., -0.125, -0.5);
            v = hinge + archer_tilt(v - hinge, -0.43 * max(calling, hit));
        }
        let chin = clamp(gaze.y - 0.471239 * up - 0.18 * hit + 0.13 * calling, -0.75, 0.41);
        return seat + vec3(0., 0.15 * up, 0.) + archer_turn(archer_tilt(v, chin), gaze.x);
    }
    let side = select(-1., 1., joint == 212u || joint == 213u);
    let step = 6.2831853 * cycle;
    let swing = 0.56 * cos(step) * side * gaze.z * (1. - up);
    let planted = smoothstep(-0.3, 0.3, side * sin(step));
    let ground = (root.y * (1. - cos(swing)) - 0.29 * abs(sin(swing))) * planted;
    if joint >= 213u {
        let paw = 1.413717 * up + 0.61 * hit;
        return seat + archer_tilt(p - root, swing + paw) - vec3(0., ground, 0.);
    }
    return root + archer_tilt(p - root, swing) - vec3(0., ground, 0.);
}

// Foot, hand and wrist marks share a pivot even during an upward blow.
// Time comes from the same ten authoritative samples as the attack sound.
fn watchman(p: vec3<f32>, part: u32, gaze: vec3<f32>, cycle: f32,
            gift: f32, pose: u32, age: f32) -> vec3<f32> {
    let joint = part & 255u;
    let packed = bitcast<i32>(part);
    let root = vec3(f32((packed << 16u) >> 24u), f32((part >> 16u) & 255u) * 2.,
                    f32(packed >> 24u)) * 0.03125;
    let step = (4. * abs(fract(cycle) - 0.5) - 1.) * gaze.z;
    let side = select(-1., 1., joint == 205u || joint == 207u);
    var q = p;
    if joint == 203u {
        q = root + archer_turn(archer_tilt(p - root, clamp(gaze.y, -0.39, 0.44)), gaze.x);
    } else if joint == 204u || joint == 205u {
        let swing = 0.56 * side * step;
        q = root + archer_tilt(p - root, swing);
        // Lower the planted sole during the back half of each step.
        let planted = smoothstep(-0.25, 0.25, side * sin(cycle * 6.2831853));
        q.y -= (root.y * (1. - cos(swing)) - 0.21 * abs(sin(swing))) * planted;
    } else if joint >= 206u {
        let wrist = joint == 208u;
        var lift = (0.08 * gaze.z - 0.56 * side * step);
        lift = mix(lift, select(0., 0.825 * gift / 31., side < 0.), min(1., gift / 7.));
        if pose == 2u {
            let raised = 1. - abs(1. - 0.2 * age);
            lift = mix(lift, 0.5 + 3. * raised, smoothstep(0., 1., min(age, 10. - age)));
        }
        if wrist {
            let shoulder = vec3(-0.6875, 1.9375, 0.);
            q = shoulder + archer_tilt(root - shoulder, lift) + (p - root);
        } else {
            q = root + archer_tilt(p - root, lift);
        }
    }
    let sway = 0.064 * sin(cycle * 6.2831853) * gaze.z;
    return vec3(q.x * cos(sway) - q.y * sin(sway),
                q.x * sin(sway) + q.y * cos(sway) + 0.28 * abs(sin(sway)), q.z);
}

fn hinged(p: vec3<f32>, part: u32, gaze: vec3<f32>, cycle: f32, clock: f32,
          gait: u32, pose: u32, strike: f32, age: f32) -> vec3<f32> {
    let label = part & 255u;
    let carapace = label >= 111u;
    let j = select(label, label - 15u, carapace);
    let style = select(gait & 15u, 0u, gait == 24u);
    let courier = gait == 20u;
    let bat = gait == 21u;
    let fold = select(0., smoothstep(0., 1., cycle), bat);
    let packed = bitcast<i32>(part);
    let root = vec3(f32((packed << 16u) >> 24u), f32((part >> 16u) & 255u) * 2.,
                    f32(packed >> 24u)) * 0.03125;
    let v = p - root;
    if style == 13u && pose == 0u && age >= 2. && age < 9.5 {
        let size = select(1., 0.5, (gait & 16u) != 0u);
        if age < 6. {
            // Roll forwards around the belly. The leading end clears
            // the ground as the back comes over the planted paws.
            let rolling = age >= 4.;
            let a = select(3.14159265, -6.2831853 * cycle, rolling);
            let pivot = vec3(0., 0.625, -0.14) * size;
            let q = archer_tilt(p - pivot, a);
            let lift = select(0.065, 0.75 * abs(sin(a)), rolling);
            return q + pivot + vec3(0., lift * size, 0.);
        }
        if age < 8. {
            // Thunder. Fold the paws and tuck the muzzle against the chest.
            if j == 98u || j == 99u {
                return vec3(p.x, p.y * 0.5, p.z);
            }
            let q = select(p, root + archer_tilt(v, -0.58), j == 97u);
            return q - vec3(0., 0.21 * size, 0.);
        }
        // A cub draws back, sneezes, then lifts its nose again.
        let nod = 0.32 * sin(3.14159 * cycle) - 0.76 * smoothstep(0.56, 0.8, cycle)
                    * (1. - smoothstep(0.8, 1., cycle));
        return select(p, root + archer_tilt(v, nod), j == 97u);
    }
    if style == 13u && pose == 0u && age >= 10. && age < 11.5 {
        // Eating panda. Fold the hind legs beneath the rump and lift the
        // forepaws to the nose. A short nod follows each lift.
        let beat = 4. * clock;
        if j == 98u || j == 99u {
            if root.z > 0. {
                return vec3(p.x, 0.42 * p.y, p.z);
            }
            return root + archer_tilt(v, 1.55 + 0.08 * sin(beat));
        }
        if j == 97u {
            return root + archer_tilt(v, -0.25 + 0.09 * sin(beat - 0.7));
        }
        return p - vec3(0., 0.22 * smoothstep(-0.18, 0.34, p.z), 0.);
    }
    if style == 13u && pose == 0u && age >= 27. {
        // Sitting foxes tuck just the hind legs. Asleep, the nose
        // settles on the forepaws and the brush curls beside the body.
        let asleep = age < 28.5;
        let kit = (gait & 16u) != 0u;
        let lowering = select(0.19, 0.09, kit);
        let paw = j == 98u || j == 99u;
        let hip = select(smoothstep(-0.2, 0.2, p.z), 1., asleep);
        var q = p;
        if paw {
            let fold = select(0., 1., asleep || root.z > 0.);
            q.y = p.y * (1. - fold * 0.70);
            q.z -= fold * max(0., 0.14 - p.y) * sign(root.z);
        } else if j == 104u {
            q = root + archer_turn(v, select(-0.72, -1.62, asleep));
            q.y -= lowering;
        } else if j == 97u {
            q = root + archer_turn(archer_tilt(v, gaze.y), gaze.x);
            q.y -= select(0., lowering, asleep);
        } else {
            q.y -= hip * lowering;
        }
        return q;
    }
    if style == 13u && pose == 3u {
        // Fox. Compress the legs above planted feet, then extend them
        // around the shoulder and hip pivots as the body arcs forwards.
        let kit = (gait & 16u) != 0u;
        let scale = select(1., 0.6, kit);
        let torso = vec3(0., select(0.35, 0.171, kit), 0.);
        let paw = j == 98u || j == 99u;
        let spring = smoothstep(6.8, 8.5, age);
        let dip = 0.095 * scale * smoothstep(0., 6., age) * (1. - spring);
        var q = p;
        if paw {
            let stretch = 0.88 * spring * (1. - smoothstep(15., 20., age));
            q = root + archer_tilt(v, -sign(root.z) * stretch);
            q.y -= dip * clamp(p.y / max(root.y, 0.05), 0., 1.);
        } else {
            q.y -= dip;
        }
        let lean = 0.78 * spring - 1.61 * smoothstep(8.5, 18.8, age);
        let planted = age >= 20.;
        let pitch = select(lean, -1.09 + 0.038 * sin(3. * clock), planted);
        return torso + archer_tilt(q - torso, pitch);
    }
    if carapace && style == 1u {
        // The leg hinges retract inside the lip before the dome settles.
        // The second half of this channel extends just the nose and eyes.
        let size = select(1., 0.60, (gait & 16u) != 0u);
        let tuck = smoothstep(0., 0.83, cycle);
        let settle = smoothstep(0.12, 1., cycle);
        let peek = smoothstep(1., 2., cycle);
        var q = p;
        if j == 97u {
            let free = 1. - tuck + 0.27 * peek;
            let nod = clamp(gaze.y, -0.44, 0.393) + 0.026 * sin(clock);
            let yaw = clamp(gaze.x, -0.567, 0.567);
            q = root + archer_turn(archer_tilt(v, nod * free), yaw * free);
            q.z += (0.50 * tuck - 0.34 * peek) * size;
            q.y += 0.048 * peek * size;
        } else if j == 98u || j == 99u {
            q += vec3(0., 0.16, -sign(root.z) * 0.08) * tuck * size;
        } else if j == 104u {
            q = root + archer_tilt(v, tuck * -0.21);
            q.z -= 0.373 * tuck * size;
        }
        q.y -= 0.1015625 * settle * size;
        return q;
    }
    let step = fract(cycle + select(0., 0.5, (j & 1u) != 0u));
    let wave = sin(step * 6.2831853);
    let swing = cos(step * 6.2831853) * gaze.z;
    let pond = style == 15u;
    let sea = style == 1u || style == 2u || pond;
    let air = (style >= 3u && style <= 5u) || style == 8u || style == 9u;
    var q = p;
    let tree = style >= 10u && style <= 12u;
    if style == 11u && j >= 98u && j <= 101u {
        return p;
    }
    if j == 97u || j == 106u || j == 107u {
        let idle = select(0.026 * sin(clock), 0., tree);
        let glance = select(gaze.x, gaze.x * 0.55 + 0.28 * sin(clock + sign(root.x)), j == 106u);
        var nod = gaze.y + idle;
        if style == 2u {
            // A short neck keeps the brow joined to the shoulders even
            // when tracking something immediately above the animal.
            nod = clamp(nod - cycle, -0.12, 0.12);
            if pose == 2u {
                nod -= 0.18 * strike;
            }
        } else if pond && pose == 2u {
            nod -= 0.28 * strike;
        }
        if style == 7u {
            // Lift the chin during the inhale, then push the muzzle down
            // and forward at release. The ears and markings ride with it.
            let rear = select(0., smoothstep(0., 19., age), pose == 3u);
            let spit = select(0., 1. - smoothstep(0., 7., age), pose == 2u);
            nod = clamp(nod, -0.39, 0.41) + 0.265 * rear - 0.21 * spit;
        }
        if style == 13u {
            // The snout hangs low at rest. Drive the entire head, including
            // tusks, up to its crest after five ticks and back by ten.
            let lift = select(0., max(0., 1. - abs(1. - 0.2 * age)), pose == 2u);
            nod = clamp(gaze.y, -0.23, 0.21) - 0.47 + 1.22173 * lift;
        }
        var yaw = select(glance, clamp(glance, -0.21, 0.21), style == 2u);
        if carapace {
            yaw = clamp(yaw, -0.567, 0.567);
            nod = clamp(nod, -0.44, 0.393);
        }
        q = root + archer_turn(archer_tilt(v, nod), yaw);
    } else if j == 98u || j == 99u {
        if bat {
            // On the last frame of the turn, claws touch the ceiling.
            q = root + archer_tilt(v, (-0.45 - 0.22 * gaze.z) * (1. - fold));
        } else if sea || air {
            q = root + archer_tilt(v, -0.15 - 0.28 * gaze.z + 0.11 * sin(clock + root.x));
        } else {
            // Match the sole's displacement to travel during stance. Keep
            // the foot level under load and lift it on the recovery stroke.
            let lift = max(0., -wave) * min(0.11, root.y * 0.42);
            let reach = (0.25 - abs(step - 0.5)) * select(0.64, 0.3712, (gait & 16u) != 0u);
            let influence = clamp(-v.y / max(0.0625, root.y), 0., 1.) * gaze.z;
            q += vec3(0., lift, reach) * influence;
        }
    } else if courier && (j == 100u || j == 101u) {
        let grip = smoothstep(0., 1., cycle);
        let raise = mix(0.12 * sin(clock + sign(root.x)), 0.31, grip);
        q = root + archer_turn(archer_tilt(v, raise), -sign(root.x) * 0.38 * grip);
    } else if (j == 100u || j == 101u) && gait == 30u {
        // Giant follows the same forward reach as the smaller undead.
        let lift = 1.31 + 0.09 * swing + 0.45 * gaze.y + select(0., 0.33 * strike, pose == 2u);
        q = root + archer_tilt(v, lift);
    } else if j == 100u || j == 101u {
        let reach = select(0., 1.44 * strike, pose == 2u);
        q = root + archer_tilt(v, reach + 0.48 * swing + select(0.034 * sin(clock), 0., tree));
    } else if style == 5u && (j == 102u || j == 103u || j == 108u || j == 109u) {
        // The bat and moth fold back at the wrist. The phantom fans out
        // on the downstroke, with the tips following the shoulder.
        let side = sign(root.x);
        let phase = 2. * clock;
        let spread = select(0.18 - 0.68 * cos(phase), 0.13 - 0.87 * cos(phase), bat);
        let roll = side * mix(spread, -1.34, fold);
        var fan = v;
        if j >= 108u {
            // In the phantom's rest mesh the first two panels touch at
            // (26.4, 5.5) above a packed shoulder of (7, 4) in 32nds.
            let wrist = select(vec2(19.4, 1.5) / 32., vec2(0.1875, 0.), bat);
            let elbow = vec3(side * wrist.x, wrist.y, 0.);
            let lag = -0.34 * sin(phase) - select(0.16, 0., bat);
            let bend = side * mix(lag, 2.75, fold);
            let tip = v - elbow;
            fan = elbow + vec3(mat2x2f(cos(bend), sin(bend), -sin(bend), cos(bend)) * tip.xy, tip.z);
        }
        q = root + vec3(mat2x2f(cos(roll), sin(roll), -sin(roll), cos(roll)) * fan.xy, fan.z);
    } else if style == 2u && (j == 102u || j == 103u) {
        // Pectoral fins trail below the body, banking into a turn.
        let roll = -sign(root.x) * (0.54 + 0.12 * gaze.z + 0.055 * sin(clock)) + 0.15 * gaze.x;
        q = root + vec3(mat2x2f(cos(roll), sin(roll), -sin(roll), cos(roll)) * v.xy, v.z);
    } else if j == 102u || j == 103u {
        // Sweep the whole fan and all of its inlays about the same root.
        let beat = select(4., 6., style == 4u);
        let roll = sign(root.x) * (0.18 - 0.68 * cos(beat * clock));
        q = root + vec3(mat2x2f(cos(roll), sin(roll), -sin(roll), cos(roll)) * v.xy, v.z);
    } else if style == 2u && (j == 104u || j == 110u) {
        // A fluke hinges independently at the end of the tailstock.
        let beat = gaze.z * cos(clock);
        var tail = v;
        if j == 110u {
            let tip = vec3(0., 0., select(0.525, 0.34125, (gait & 16u) != 0u));
            tail = tip + archer_tilt(v - tip, 0.20 * beat);
        }
        q = root + archer_tilt(tail, 0.10 * beat);
    } else if j == 104u {
        let arc = (0.19 + 0.39 * gaze.z) * sin(clock * 2. - 0.75);
        q = root + archer_turn(v, arc);
    } else if j == 105u {
        q = root + archer_tilt(v, 0.22 * sin(clock * 2. + root.x * 6.));
    }
    if bat {
        let angle = fold * 3.14159265;
        let pivot = vec2(0., 0.45);
        let hanging = mat2x2f(cos(angle), sin(angle), -sin(angle), cos(angle)) * (q.xy - pivot);
        q = vec3(hanging + pivot, q.z);
        q.y += 0.041 * sin(clock * 2.) * (1. - fold);
    } else if air {
        q.y += 0.041 * sin(clock * 2.);
    } else if style == 2u {
        let center = vec3(0., select(0.30, 0.195, (gait & 16u) != 0u), 0.);
        let thrust = select(0., strike, pose == 2u);
        let lean = cycle + (0.05 + 0.05 * cos(clock)) * gaze.z;
        q = center + archer_tilt(q - center - vec3(0., 0., 0.11 * thrust), lean);
    } else if sea {
        let lean = 0.09 * sin(clock * 2.) * (0.25 + gaze.z);
        q = archer_turn(q, lean);
        q.y += 0.017 * sin(clock);
        if pond && cycle > 0. {
            // Fold the feet, still the tail and float on one side.
            // Blend out the whole swimming transform, including its bob.
            let t = 0.5 - 0.5 * cos(3.14159265 * cycle);
            let size = select(1., 0.58, (gait & 16u) != 0u);
            var resting = p;
            if j == 98u || j == 99u {
                let sweep = select(1.03, 0.68, root.z > 0.);
                resting = root + archer_turn(archer_tilt(v, -0.63), sign(root.x) * sweep);
            }
            let center = vec3(0., 0.1875 * size, 0.);
            let u = archer_tilt(resting - center, 0.15);
            let rolled = vec3(mat2x2f(cos(0.35), sin(0.35), -sin(0.35), cos(0.35)) * u.xy, u.z);
            q = mix(q, center + rolled + vec3(0., 0.065 * size, 0.), t);
        }
    } else if (gait & 15u) == 6u {
        q.y += max(0., 0.15 * sin(6.2831853 * cycle)) * gaze.z;
    }
    return q;
}

@vertex
fn creature(
    @builtin(vertex_index) vertex: u32,
    @location(0) pos: vec3<f32>,
    @location(1) ink: vec4<f32>,
    @location(2) part: u32,
    @location(3) at: vec3<f32>,
    @location(4) lighting: u32,
    @location(5) previous: vec3<f32>,
    @location(6) stride: f32,
    @location(7) facing: vec2<f32>,
    @location(8) look: vec4<f32>,
    @location(9) ride: u32,
    @location(10) texel: vec2<u32>,
    @location(11) tint: u32,
) -> Surface {
    return creature_surface(vertex, pos, ink, part, at, lighting, previous, stride, facing, look, ride, texel, tint);
}

@vertex
fn glow_creature(
    @builtin(instance_index) copy: u32,
    @builtin(vertex_index) vertex: u32,
    @location(0) pos: vec3<f32>,
    @location(1) ink: vec4<f32>,
    @location(2) part: u32,
    @location(3) at: vec3<f32>,
    @location(4) lighting: u32,
    @location(5) previous: vec3<f32>,
    @location(6) stride: f32,
    @location(7) facing: vec2<f32>,
    @location(8) look: vec4<f32>,
    @location(9) ride: u32,
    @location(10) texel: vec2<u32>,
    @location(11) tint: u32,
) -> Surface {
    return projected_rim(creature_surface(vertex, pos, ink, part, at, lighting, previous, stride, facing, look, ride, texel, tint), copy);
}

// Rotate one arm in the vertical plane through its socket and the
// center of the mantle. Keep every segment attached through the stroke.
fn squid_arm(pos: vec3f, socket: vec3f, radial: vec2f, opening: f32) -> vec3f {
    let height = pos.y - socket.y;
    let reach = dot(pos.xz - socket.xz, radial);
    let shift = reach * (cos(opening) - 1.) - height * sin(opening);
    return vec3(pos.x + radial.x * shift,
                socket.y + height * cos(opening) + reach * sin(opening),
                pos.z + radial.y * shift);
}

// Motion profile boundaries are checked against avatars/rig/joints.rs.
const RIG_STRIDE = vec2(0u, 25u);
const RIG_MOUNT = vec2(26u, 32u);
const RIG_SWIMMER = vec2(40u, 43u);
const RIG_GLOW_SQUID = vec2(44u, 47u);
const RIG_BEE = vec2(48u, 51u);
const RIG_BALLOON = vec2(52u, 53u);
const RIG_PADDLE = vec2(54u, 55u);
const RIG_SNIFFER = vec2(56u, 58u);
const RIG_HOP = vec2(59u, 61u);
const RIG_SHULKER = vec2(62u, 64u);
const RIG_BOW = vec2(65u, 79u);
const RIG_WATCH = vec2(80u, 95u);
const RIG_HINGE = vec2(96u, 119u);
const RIG_MELEE = vec2(120u, 127u);
const RIG_RAIDER = vec2(128u, 139u);
const RIG_ELEMENTAL = vec2(140u, 159u);
const RIG_CUBE = vec2(160u, 167u);
const RIG_WOLF = vec2(168u, 174u);
const RIG_SNOW = vec2(175u, 179u);
const RIG_WOLF_REST = vec2(180u, 181u);
const RIG_FELINE = vec2(182u, 192u);
const RIG_PARROT = vec2(193u, 201u);
const RIG_IRON_GUARD = vec2(202u, 208u);
const RIG_POLAR = vec2(209u, 215u);
const RIG_GOAT = vec2(216u, 221u);
const RIG_CRAWL = vec2(222u, 224u);
const RIG_SQUID = vec2(225u, 232u);
const RIG_BLADE = vec2(253u, 253u);
const RIG_GLOW = vec2(254u, 254u);
const RIG_FIXED = vec2(255u, 255u);

fn in_joint_range(joint: u32, codes: vec2<u32>) -> bool {
    return joint >= codes.x && joint <= codes.y;
}

fn creature_surface(
    vertex: u32,
    pos: vec3<f32>,
    ink: vec4<f32>,
    part: u32,
    at: vec3<f32>,
    lighting: u32,
    previous: vec3<f32>,
    stride: f32,
    facing: vec2<f32>,
    look: vec4<f32>,
    ride: u32,
    texel: vec2<u32>,
    tint: u32,
) -> Surface {
    let blade = (part & 255u) == RIG_BLADE.x;
    let joint = select(part & 255u, RIG_HINGE.x + 4u, blade);
    let elemental = in_joint_range(joint, RIG_ELEMENTAL);
    let axe = (blade || in_joint_range(joint, RIG_RAIDER)) && ((lighting >> 22u) & 31u) == 24u;
    let raiding = in_joint_range(joint, RIG_RAIDER) || axe;
    let crossbow = ((lighting >> 24u) & 7u) == 5u;
    let repeater = raiding && crossbow;
    let shoulder = crossbow && (joint == 125u || joint == 126u);
    let rigid = in_joint_range(joint, RIG_HINGE);
    let feline = in_joint_range(joint, RIG_FELINE);
    let parrot = in_joint_range(joint, RIG_PARROT);
    let iron_guard = in_joint_range(joint, RIG_IRON_GUARD);
    let caprine = in_joint_range(joint, RIG_GOAT);
    let polar = in_joint_range(joint, RIG_POLAR);
    let cube = (in_joint_range(joint, RIG_CUBE)) || (rigid && ((lighting >> 22u) & 31u) == 14u);
    let shell = joint == 62u || joint == 63u;
    let attached = (shell || joint == 64u) && (lighting & 2048u) == 0u;
    let mantle = in_joint_range(joint, RIG_GLOW_SQUID);
    let tentacle = joint == 45u || joint == 47u;
    // Chicken jockeys have a riding pose and no vehicle buffer entry.
    let in_hull = (ride & 0xffffu) != 0u;
    let seated = (ride & 0x8000ffffu) != 0u;
    let half_size = (ride & 0x80000000u) != 0u;
    let pig = (joint >= 80u && joint <= 85u) || joint == 93u || joint == 95u;
    let combat = in_joint_range(joint, RIG_MELEE);
    let bow = in_joint_range(joint, RIG_BOW);
    let size = select(1., select(0.58, 0.5, pig || combat || bow || half_size), (lighting & 1024u) != 0u);
    let pose = select((lighting >> 14u) & 7u, 0u, (lighting & 4096u) != 0u);
    let progress = f32((lighting >> 17u) & 31u);
    let strike = sin((progress + 1.) * 0.392699);
    var local = pos;
    var center = mix(previous, at, camera.range_data.y);
    if (lighting & 2048u) != 0u {
        // Cages rotate the live model around its local center. Reuse
        // previous and stride for pivot and scale, retaining the coat UVs.
        center = at;
        local = (pos - previous) * stride;
        if joint == 73u || (joint >= 134u && joint <= 135u) { local = vec3(0.); }
    } else if (ride & 0x40000000u) != 0u {
        // Match the player on a bed. The host's anchor sits 1/8 block
        // above the mattress. Rotate the whole mesh face up at the pillow.
        let scale = select(1., 0.5, (lighting & 1024u) != 0u);
        local = vec3(pos.x, 0.2875 * scale - 0.125 - pos.z, pos.y - 1.5 * scale);
    } else if cube {
        // The host moves the feet. Deform around their plane, opening
        // the hot seam under the cap of an airborne magma cube.
        let blend = camera.range_data.y;
        let amount = mix(look.w, stride, blend);
        let h = 1. + amount;
        let gap = 0.44 * max(amount, 0.) * look.y;
        if joint == 164u || joint == 165u {
            local.y += gap * smoothstep(0.22 * look.y, 0.34 * look.y, pos.y);
        } else if joint == 166u || joint == 167u {
            local.y += gap;
        }
        local = archer_turn(local * vec3(1. / h, h, 1. / h), look.x * (1. - blend));
    } else if bow {
        let blend = camera.range_data.y;
        let pitch = mix(look.y, look.z, blend);
        let casting = (lighting & (1u << 23u)) != 0u;
        let amount = f32(lighting >> 24u) / 255.;
        let pull = mix(max(0.,look.w), select(amount,0.,casting), blend);
        let chant = mix(max(0.,-look.w),select(0.,amount,casting),blend);
        let left = (lighting & (1u << 22u)) != 0u;
        let caster = (lighting & 8192u) != 0u;
        if seated && joint >= 78u {
            let hip = vec3(0., 0.75 * size, 0.);
            local = hip + archer_tilt(pos - hip, 1.35);
        } else if joint >= 78u && stride >= 1. {
            // The horse sets the bearing of both knees even when the
            // bow turns through north or switches hands. Keep boots
            // and greaves on their own side of the ribcage.
            let bearings = u32(stride) - 1u;
            let angles = (vec2<f32>(f32(bearings & 4095u), f32(bearings >> 12u)) - 2047.) * (3.14159265 / 2047.);
            let legs = angles.x + angles.y * (1. - blend) - atan2(facing.x, facing.y);
            let side = select(-1., 1., joint == 79u);
            let hip = vec3(0.125 * side, 0.75, 0.);
            let swung = archer_tilt(pos - hip, 1.08);
            local = archer_turn(hip + archer_turn(swung, side * 0.86), legs);
        } else {
            // Mounted archers store saddle bearings in stride. Only the legs
            // use them. Feeding them into the walk cycle stretches both arms.
            let gait = select(stride, 0., stride >= 1.);
            var posed = archer(bow_input(pos / size, joint, left), joint,
                               select(pose, 0u, casting), gait, pull, pitch, chant, caster);
            posed.x = select(posed.x, -posed.x, left);
            local = size * archer_turn(posed, look.x * (1. - blend));
        }
    } else if elemental {
        let blend = camera.range_data.y;
        let gaze = mix(unpack_gaze(u32(look.y)), unpack_gaze(u32(look.z)), blend);
        let clock = (f32(lighting >> 27u) - (1. - blend)) * 0.31415927;
        let posed = size * tempest(pos / size, joint, gaze, clock, pose, progress + blend);
        local = archer_turn(posed, look.x * (1. - blend));
    } else if raiding || shoulder {
        let blend = camera.range_data.y;
        let gaze = mix(unpack_gaze(u32(look.y)), unpack_gaze(u32(look.z)), blend);
        let clock = (f32(lighting >> 27u) - (1. - blend)) * 0.31415927;
        let left = (lighting & 8192u) != 0u;
        // An armored boar reuses the melee chest plates. Attach each
        // shoulder cap to its corresponding upper arm through the draw.
        var input = pos;
        var limb = select(joint, 135u, blade);
        if shoulder {
            let side = select(-1., 1., joint == 126u);
            input += vec3(side * (select(-0.275, 0.275, left) - 0.34375), 21. * 1.95 / 32. - 1.25, 0.);
            limb = select(128u, 130u, (joint == 126u) != left);
        }
        let posed = raider(input, limb, gaze, mix(look.w, stride, blend), select(clock, 0., crossbow),
                           left, crossbow, axe, pose, progress + blend);
        local = archer_turn(posed, look.x * (1. - blend));
    } else if caprine {
        let blend = camera.range_data.y;
        let gaze = mix(unpack_gaze(u32(look.y)), unpack_gaze(u32(look.z)), blend);
        let posed = billy(pos, part, gaze, mix(look.w, stride, blend), lighting, blend, pose, progress + blend);
        local = archer_turn(posed, look.x * (1. - blend));
    } else if polar {
        let blend = camera.range_data.y;
        let gaze = mix(unpack_gaze(u32(look.y)), unpack_gaze(u32(look.z)), blend);
        let posed = ice_bear(pos, part, gaze, mix(look.w, stride, blend), lighting, blend, pose, progress + blend);
        local = archer_turn(posed, look.x * (1. - blend));
    } else if iron_guard {
        let blend = camera.range_data.y;
        let gaze = mix(unpack_gaze(u32(look.y)), unpack_gaze(u32(look.z)), blend);
        let gift = mix(f32((lighting >> 22u) & 31u), f32(lighting >> 27u), blend);
        let posed = watchman(pos, part, gaze, mix(look.w, stride, blend), gift, pose, progress + blend);
        local = archer_turn(posed, look.x * (1. - blend));
    } else if parrot {
        let blend = camera.range_data.y;
        let posed = plumage(pos, part, look, stride, lighting, blend);
        local = archer_turn(posed, look.x * (1. - blend));
    } else if feline {
        let blend = camera.range_data.y;
        let sample = mix(feline_look(u32(look.y)), feline_look(u32(look.z)), blend);
        let clock = (f32(lighting >> 28u) - (1. - blend)) * 0.39269908;
        let claw = select(0., 1. - smoothstep(0., 7., max(0., progress + blend - 1.)), pose == 2u);
        let posed = feline_part(pos, part, sample, mix(look.w, stride, blend), lighting, claw, clock);
        local = archer_turn(posed, look.x * (1. - blend));
    } else if rigid {
        let blend = camera.range_data.y;
        let gaze = mix(unpack_gaze(u32(look.y)), unpack_gaze(u32(look.z)), blend);
        let clock = (f32(lighting >> 27u) - (1. - blend)) * 0.31415927;
        let hinge = (part & 0xffffff00u) | joint;
        let posed = hinged(pos, hinge, gaze, mix(look.w, stride, blend), clock,
                           (lighting >> 22u) & 31u, pose, strike, progress + blend);
        local = archer_turn(posed, look.x * (1. - blend));
    } else if combat {
        let blend = camera.range_data.y;
        let scale = size * select(1., 1.25, (lighting & (1u << 23u)) != 0u);
        let gaze = mix(unpack_gaze(u32(look.y)), unpack_gaze(u32(look.z)), blend);
        let posed = soldier(pos / scale, joint, gaze, mix(look.w, stride, blend), lighting, pose, progress);
        local = scale * archer_turn(posed, look.x * (1. - blend));
        if seated && (joint == 123u || joint == 124u) {
            let hip = vec3(0., 0.74 * scale, 0.);
            local = hip + archer_tilt(pos - hip, 1.35);
        }
    } else if in_joint_range(joint, RIG_CRAWL) {
        // Adjacent legs on the same side alternate. Both halves of a
        // bent leg share one displacement, fading to zero at the hip.
        let step = look.w + stride * camera.range_data.y;
        let drive = min(1., stride * 3.3);
        if joint == 224u {
            // A travelling wave through the overlapping silverfish plates.
            let z = pos.z / size;
            local.x += 0.034 * size * drive * sin(2. * step - 9. * z);
        } else {
            let side = select(-1., 1., joint == 222u);
            let reach = smoothstep(0.13, 0.38, abs(pos.x) / size);
            let swing = side * reach * drive * size;
            local.z += 0.079 * swing * cos(step);
            local.y += 0.053 * max(0., swing * sin(step));
        }
    } else if in_joint_range(joint, RIG_SNOW) {
        // Both snow rigs throw from the right with a counterbalancing
        // left branch. The carved head and glowing eyes turn together.
        let blend = camera.range_data.y;
        let gaze = mix(unpack_gaze(u32(look.y)), unpack_gaze(u32(look.z)), blend);
        let t = progress + blend;
        let pull = select(0., smoothstep(0., 19., t), pose == 3u);
        let toss = select(0., 1. - smoothstep(0., 7., t), pose == 2u);
        let bob = 0.036 * sin((f32(lighting >> 27u) + blend) * 0.31415927);
        var q = pos;
        if joint == 176u || joint == 177u {
            let base = size * vec3(0., 1.2075, 0.);
            let lift = clamp(gaze.y, -0.48, 0.48) + bob + 0.12 * pull - 0.13 * toss;
            q = base + archer_turn(archer_tilt(pos - base, lift), gaze.x);
        } else if joint >= 178u {
            let side = sign(pos.x);
            let twig = joint == 178u;
            let root = size * select(vec3(side * 7., 30., 0.), vec3(side * 4., 18., 0.) * 1.8, twig) / 32.;
            let swing = select(0.33 * pull - 0.21 * toss, 0.86 * pull - 1.10 * toss, side > 0.);
            let raise = select(0.21 * toss, 0.86 * pull + 0.33 * toss, side > 0.);
            let roll = side * (bob + raise + select(0., 0.65 * max(pull, toss), twig));
            let arm = pos - root;
            let raised = vec3(mat2x2f(cos(roll), sin(roll), -sin(roll), cos(roll)) * arm.xy, arm.z);
            q = root + archer_turn(raised, swing);
        }
        local = archer_turn(q, look.x * (1. - blend));
    } else if (in_joint_range(joint, RIG_WOLF)) || in_joint_range(joint, RIG_WOLF_REST) {
        // The muzzle, ears and face inlays share one poll. Distinct grids
        // retain the neck and brush pivots for each coat and age.
        let blend = camera.range_data.y;
        let gaze = mix(wolf_gaze(look.y), wolf_gaze(look.z), blend);
        let raw = lighting >> 22u;
        let mood = raw % 23u;
        let wet = (lighting & 8192u) != 0u;
        let ticks = f32(raw / 23u) - (1. - blend);
        let clock = select(ticks * 0.31415927, 0., wet);
        let shake = select(-1., ticks - 1., wet);
        let young = (lighting & 1024u) != 0u;
        let bite = smoothstep(0., 1., -gaze.w);
        var q = pos / size;
        if joint <= 169u {
            let base = select(vec3(0., 10.5, -6.5), vec3(0., 8.5, -4.), young) / 17.5;
            let root = select(base, vec3(0., 24., -12.) / 32., joint == 169u);
            let pitch = clamp(gaze.y + 0.024 * sin(clock), -0.53, 0.47);
            let tilt = 0.261799 * max(0., gaze.w) + shake_roll(shake);
            let muzzle = wolf_roll(q - root, tilt) - vec3(0., 0.03, 0.093) * bite;
            q = root + archer_turn(archer_tilt(muzzle, pitch - 0.15 * bite), gaze.x);
        } else if joint == 181u {
            // Seated tails sweep along the ground, with the base pinned.
            let hip = vec3(0., 0., select(0.36, 0.29, young));
            q = hip + archer_turn(q - hip, sin(clock * 2.) * 0.17);
        } else if joint == 170u || joint == 180u {
            // Armor follows the ribcage. Pin the seated paws to the floor.
            let spine = vec3(0., 0.605, 0.);
            q = spine + wolf_roll(q - spine, shake_roll(shake - 3.2) * smoothstep(0., 0.4, q.y));
            q.z -= 0.052 * bite * smoothstep(0.12, 0.52, q.y);
        } else if joint == 171u || joint == 174u {
            let base = select(vec3(0.,12.,6.5), vec3(0.,10.,5.), young) / 17.5;
            let root = select(base, vec3(0.,21.,14.) / 32., joint == 171u);
            let wag = select(0.09 + 0.24 * gaze.z, 0., mood == 1u) * sin(clock * 3.);
            let lift = select(0., select(0.94, 0.03 + 0.05*(f32(mood) - 2.), mood >= 2u), mood != 0u);
            let angle = -min(lift, select(1.03, 0.18, young && joint == 171u));
            let brush = archer_turn(archer_tilt(q - root, angle), wag);
            q = root + wolf_roll(brush, shake_roll(shake - 4.));
        } else if joint >= 172u {
            let t = fract(mix(look.w, stride, blend) + select(0., 0.5, joint == 173u));
            let amount = clamp(1. - q.y / 0.4, 0., 1.) * gaze.z;
            q.y += 0.08 * max(0., -sin(t * 6.2831853)) * amount;
            q.z += 0.64 * (0.25 - abs(t - 0.5)) * amount;
        }
        local = size * archer_turn(q, look.x * (1. - blend));
    } else if in_joint_range(joint, RIG_WATCH) {
        let blend = camera.range_data.y;
        let gaze = mix(unpack_gaze(u32(look.y)), unpack_gaze(u32(look.z)), blend);
        let clock = (f32(lighting >> 27u) - (1. - blend)) * 0.31415927;
        let pace = select(gaze.z, 0., seated);
        let posed = watch(pos / size, joint, vec3(gaze.xy, pace), mix(look.w, stride, blend), clock);
        local = size * archer_turn(posed, look.x * (1. - blend));
    } else if (lighting & 4096u) != 0u {
        // Horse armor and tack use the same pivots as the body mesh.
        let foal = (lighting & 1024u) != 0u;
        let scale = select(1., 0.70, foal) / 32.;
        let pace = f32((lighting >> 13u) & 63u) / 63.;
        let graze = f32((lighting >> 19u) & 63u) / 63.;
        let lift = f32((lighting >> 25u) & 63u) / 63.;
        let gallop = smoothstep(0.34, 0.84, pace);
        var p = pos.yz / scale;
        if joint >= 26u && joint <= 29u {
            let front = pos.z < 0.;
            let side = sign(pos.x);
            let diagonal = select(-1., 1., (joint & 1u) != 0u);
            let trot = 0.31 * diagonal * sin(stride) * min(1., pace * 5.);
            let theta = stride + select(2.68159, 0., front) + side * 0.4;
            let running = select(0.425 * sin(theta) - 0.125, 0.4 * sin(theta) + 0.145, front);
            let jump = select(-0.58 + side * 0.09, 0.36 + side * 0.065, front);
            let thigh = mix(mix(trot, running, gallop), jump, lift);
            if joint >= 28u {
                let bend = select(0.08, -0.34 * (0.6 + 0.4 * sin(theta)), front);
                let leg = mix(gallop * max(0., cos(theta)) * bend, select(0.18, -1.13, front), lift);
                let knee = vec2(select(12., 14., foal), sign(pos.z) * select(11., 9., foal));
                p = knee + mat2x2f(cos(leg), sin(leg), -sin(leg), cos(leg)) * (p-knee);
            }
            let hip = vec2(20., sign(pos.z) * 10.);
            p = hip + mat2x2f(cos(thigh), sin(thigh), -sin(thigh), cos(thigh)) * (p-hip);
        } else if joint == 30u || joint == 31u {
            let root = vec2(29., -12.);
            let poll = vec2(46., -21.);
            let neck = graze * select(-1.831, -2.025, foal);
            let turn = mat2x2f(cos(neck), sin(neck), -sin(neck), cos(neck));
            if joint == 30u {
                let head = -0.71 * graze;
                p = root + turn * (poll-root) + mat2x2f(cos(head), sin(head), -sin(head), cos(head)) * (p-poll);
            } else {
                p = root + turn * (p-root);
            }
        } else if joint == 32u {
            let tail = vec2(34., select(18., 15.5, foal));
            let angle = -0.42 * max(lift, sqrt(pace));
            p = tail + mat2x2f(cos(angle), sin(angle), -sin(angle), cos(angle)) * (p-tail);
        }
        local = vec3(pos.x, p * scale);
    } else if attached {
        // Anchored sentries use facing for the previous and current lid
        // offsets from the authored pose and stride for the outward axis.
        let shift = mix(facing.x, facing.y, camera.range_data.y);
        let reach = select(1., 0.5, joint == 64u);
        if joint != 62u { local += shell_axis(u32(stride)) * (reach * shift); }
    } else if in_joint_range(joint, RIG_SWIMMER) {
        // Rigid motion keeps the colored markings attached to the flanks.
        // Only the fork bends at its species-specific pivot.
        let phase = stride + (camera.range_data.y - 1.) * 0.31415927;
        if joint == 41u {
            let hinge = f32(part >> 8u) / 1024.;
            let tail = 0.44 * sin(phase - 1.12);
            let rear = pos.z - hinge;
            local.x = pos.x * cos(tail) - rear * sin(tail);
            local.z = pos.x * sin(tail) + rear * cos(tail) + hinge;
        }
        let sway = 0.12 * sin(phase);
        let x = local.x * cos(sway) - local.z * sin(sway);
        local.z = local.x * sin(sway) + local.z * cos(sway);
        local.x = x;
        local.y += 0.009 * sin(phase);
        if joint == 42u || joint == 43u {
            let flipper = select(1., -1., joint == 42u);
            local.z += 0.022 * cos(phase + flipper * 0.64);
            local.y += 0.028 * sin(phase + flipper * 0.64);
        }
    } else if in_joint_range(joint, RIG_BEE) {
        // Each pair of wings sweeps as a rigid fan around its roots.
        // Seven cycles per second, with smooth sub-tick interpolation.
        let phase = stride + (camera.range_data.y - 1.) * 0.31415927;
        let unit = select(1., 0.5, joint >= 50u) / 32.;
        if (joint & 1u) != 0u {
            let side = sign(pos.x);
            let hinge = vec2(4. * side, 15.) * unit;
            let offset = pos.xy - hinge;
            let angle = side * (0.47 + 0.68 * sin(7. * phase));
            let c = cos(angle);
            let s = sin(angle);
            local.x = hinge.x + offset.x*c - offset.y*s;
            local.y = hinge.y + offset.x*s + offset.y*c;
        }
        local.y += 0.72 * unit * sin(phase);
    } else if joint == 52u || joint == 53u {
        // Match the 40-tick hover clock. Tentacles trail from a fixed
        // socket plane with a staggered ripple across the underside.
        let phase = stride + (camera.range_data.y - 1.) * 0.15707963;
        let unit = select(4., 0.95, size < 1.) / 32.;
        if joint == 53u {
            let row = round(pos.z / (10. * unit));
            let column = round(pos.x / (10. * unit));
            let reach = max(0., 6. * unit - pos.y);
            local.x += 0.21 * reach * sin(phase + row + column);
            local.z += 0.28 * reach * cos(phase + row - column);
        }
        local.y += unit * (0.55 + 0.5 * sin(phase));
    } else if joint == 54u || joint == 55u {
        // Turtle paddles sweep in the horizontal plane. Keep the inner
        // edge tucked under the plastron, even at full extension.
        let unit = select(0.4, 0.12, size < 1.) / 12.;
        let paddle = select(-1., 1., joint == 55u) * select(-1., 1., pos.z < 0.);
        local.z += paddle * stride * 0.7 * max(0., abs(pos.x) - 10. * unit);
        local.y += max(0., stride * paddle) * unit;
    } else if in_joint_range(joint, RIG_SNIFFER) {
        // Two tripods alternate beneath the sniffer. Its nose dips
        // slightly at both ends of the stride.
        let unit = select(1.75, 0.875, size < 1.) / 28.;
        if joint == 58u {
            local.y -= unit * abs(stride) * 2.;
        } else {
            let step = select(-stride, stride, joint == 56u);
            local.z += step * 1.625 * unit;
            local.y += max(0., step) * 3. * unit;
        }
    } else if in_joint_range(joint, RIG_HOP) {
        // Extend both hind legs on the upstroke. The forefeet reach
        // forward and return together on landing.
        let lift = abs(stride);
        local.y += lift * 0.15;
        if joint != 59u {
            local.z += select(-0.08, 0.18, pos.z > 0.) * lift;
            local.x += select(-0.02, 0.02, joint == 61u) * lift;
            local.y -= lift * 0.06;
        }
    } else if in_joint_range(joint, RIG_SQUID) {
        // Four pairs of arms share mirrored sockets.
        let arm = joint - RIG_SQUID.x;
        let pair = arm & 3u;
        let sockets = array<vec2f, 4>(
            vec2(2., -4.), vec2(4., -1.), vec2(4., 1.), vec2(2., 4.));
        let side = select(-1., 1., (arm & 4u) != 0u);
        let base = sockets[pair] * vec2(side, 1.);
        let socket = vec3(base.x, 16., base.y) * (size / 34.);
        let phase = stride + (camera.range_data.y - 1.) * 0.15707963;
        let wave = sin(phase + 0.11 * f32(pair));
        let opening = 0.19 + 0.25 * wave;
        local = squid_arm(pos, socket, normalize(base), opening);
    } else if mantle {
        // The eight arms rotate around their own sockets. All pieces of
        // one arm share the same transform, including the luminous tip.
        let phase = stride + (camera.range_data.y - 1.) * 0.15707963;
        if tentacle {
            let arm = part >> 8u;
            let pair = arm & 3u;
            let lateral = pair == 1u || pair == 2u;
            let unit = select(0.8, 0.5, joint == 47u) / 26.;
            let socket = vec2(
                select(3., 8., lateral) * select(-1., 1., arm >= 4u),
                select(8., 3., lateral) * select(-1., 1., pair >= 2u));
            let radial = socket * 0.11704115;
            let opening = 0.26 + 0.42 * sin(phase + 0.11 * f32(pair));
            local = squid_arm(pos, vec3(socket.x, 1., socket.y) * unit, radial, opening);
        }
        local.y += 0.012 * cos(phase);
    } else if joint < 28u {
        // Opposite diagonals of a quadruped pivot at the front/rear hips.
        // The biped pivots are on the center line at the hip or shoulder.
        var pivot = vec2(0.47, sign(pos.z) * (0.47 * 0.68));
        var swing = select(-stride, stride, (joint & 1u) != 0u);
        if joint >= 26u {
            pivot = vec2(20., sign(pos.z) * 10.) / 32.;
        } else if joint >= 22u {
            // Lambs and pups have shorter bodies as well as a smaller scale.
            let back = pos.z > 0.;
            let young = size < 1.;
            let sheep = vec2(select(12., 8., young),
                select(select(-4., 8., back), select(-3., 5., back), young));
            let wolf = vec2(select(7., 5., young),
                select(select(-5.5, 5.5, back), select(-3., 4., back), young));
            pivot = select(sheep, wolf, joint >= 24u) / 17.5;
        } else if joint >= 2u {
            // Each successive pair has the same pivot. The player-grid
            // characters use 1.8 times the pixel spacing of the others.
            var height = 20.;
            switch (joint / 2u) {
                case 2u: { height = 39.; }
                case 3u: { height = 36.; }
                case 4u: { height = 64.; }
                case 5u: { height = 36.; swing *= 0.36; }
                case 6u: { height = 6.; swing *= 7. / 9.; }
                case 7u: { height = 12. * 1.8; }
                case 8u: { height = 22. * 1.8; }
                case 9u: { height = 22. * 1.8; swing *= 0.36; }
                default: {}
            }
            pivot = vec2(height / 32., 0.);
        }
        if seated {
            // Rest the animal's fore and hind legs toward one another
            // around their usual hip pivots. Hold the toes and arms still.
            swing = select(0., sign(pos.z) * 0.42, joint < 2u || joint >= 20u);
        }
        let arms = (joint >= 6u && joint <= 11u) || (joint >= 16u && joint <= 19u);
        if arms && pose == 2u {
            swing += 0.75 * strike;
        }
        pivot *= size;
        let limb = pos.yz - pivot;
        local.y = pivot.x + limb.x * cos(swing) - limb.y * sin(swing);
        local.z = pivot.y + limb.x * sin(swing) + limb.y * cos(swing);
        if seated && (joint == 2u || joint == 3u || joint == 14u || joint == 15u) {
            // Place biped boots forward in the footwell, clear of the bow.
            local = vec3(pos.x, pivot.x - pos.z, limb.x * 0.52);
        }
    }
    var warning = false;
    if cube && pose == 1u {
        // The swallowed charge uses a six-second fuse. Squish is off
        // while full. Only the last half second expands the casing.
        let count = mix(f32(lighting >> 27u), progress, camera.range_data.y);
        let remaining = (30. - count) * (120. / 29.) - 1.5;
        let t = clamp(1. - remaining / 10., 0., 1.);
        local *= 1. + 0.3 * t * t * t * t;
        warning = (u32(remaining / 5.) & 1u) == 0u;
    } else if pose == 1u || (pose == 0u && joint >= 86u && joint <= 94u && ((lighting >> 22u) & 31u) != 0u) {
        // Interpolate both rising and falling counts. A defused pod
        // returns smoothly to rest without fabricating an explosion.
        let before = f32((lighting >> 22u) & 31u);
        let ticks = mix(before, select(0., progress, pose == 1u), camera.range_data.y);
        let t = clamp(ticks / 30., 0., 1.);
        let pulse = 0.035 * sin(ticks * 1.47) * t;
        let pressure = t * t * t * t;
        let width = 1. + 0.40 * pressure + pulse;
        local *= vec3(width, 1. + 0.10 * pressure - pulse, width);
        warning = ticks >= 29. || (u32(ticks / 3.) & 1u) != 0u;
    } else if pose == 2u && !combat && !repeater && !cube {
        local.z -= 0.16 * size * strike;
    } else if pose == 4u || pose == 6u {
        // Ease onto one side over half a second. Low crawlers roll
        // all the way over. Keep the body resting there until removal.
        let t = min(1., (progress + camera.range_data.y) / 10.);
        let angle = sqrt(t) * select(1.5707963, 3.1415926, pose == 6u);
        let lift = select(0.36 * sin(angle), 0.42 * (1. - cos(angle)), pose == 6u);
        local = vec3(local.x * cos(angle) + local.y * sin(angle),
                     local.y * cos(angle) - local.x * sin(angle) + size * lift, local.z);
    }
    if (ride & 0x00400000u) != 0u {
        // Half a turn around the local forward axis after articulation.
        // Reversing both axes preserves winding for back-face culling.
        local = vec3(-local.xy, local.z);
    }
    var heading = facing;
    if in_hull {
        let magnitude = length(facing);
        let angle = magnitude - 1.;
        heading /= magnitude;
        local = vec3(local.x, mat2x2f(cos(angle), sin(angle), -sin(angle), cos(angle)) * local.yz);
    }
    let rotated = vec3(
        local.x * heading.y - local.z * heading.x,
        local.y,
        local.x * heading.x + local.z * heading.y,
    );
    var world = select(rotated, local, attached) + center;
    if in_hull && camera.range_data.y < 1. {
        let cart = (ride & 0xffffu) - 1u;
        world = ride_turn(grade(rotated + at, cart, 0u, 0u), cart) + (center - at);
    }
    // Indexed cuboids and unindexed projectile triangles share shading.
    let material = u32(round(ink.a * 255.));
    let face = (material >> 3u) & 7u;
    let pigment = material & 7u;
    let shade = select(0.84, 1., face == 3u);
    var out = surface(vertex, world, ink.rgb, 0u);
    // Break depth ties between painted panels without moving an edge.
    // Near edge-on, interpolated depth can differ even on a shared plane.
    // Allow about 48 steps of 24-bit depth per layer. Cap the clip-space
    // shift at two blocks so the bias fades beyond that distance.
    let layer = f32(material >> 6u);
    out.clip.z -= layer * clamp(out.clip.w, 0., 2.) * 0.00000288;
    // The palette uses one row of the same offline page. Continuous
    // leather and fleece colors are instance data, never mesh keys.
    if pigment == 1u {
        var dye = unpack4x8unorm(tint).rgb;
        if tint == 0u {
            let before = unpack4x8unorm(u32(look.y)).rgb;
            let after = unpack4x8unorm(u32(look.z)).rgb;
            dye = mix(before, after, camera.range_data.y);
        }
        // Limit the highlight to the same face light as fixed paint.
        // A white fiber then matches its neighbor even on shaded sides.
        out.color = min(vec3(shade), dye * ink.r + vec3(ink.g));
    } else if pigment == 2u {
        let dye = unpack4x8unorm(tint).rgb;
        out.color = min(vec3(1.), dye * ink.r + vec3(ink.g)) * shade;
    } else if pigment == 4u || pigment == 5u {
        let slot = select(tint, tint >> 4u, pigment == 5u) & 15u;
        // Only tropical fish need this texture read. Keep the rest of
        // the vertex pass independent of all fragment textures.
        out.layers.x = 256u + slot;
        out.color = vec3(ink.r * 2., shade, 0.);
    }
    out.light = lighting & 511u;
    let painted = texel.y != 0u;
    var effect = vec4f(0.);
    // Bit 11 is a cage miniature. Bit 13 belongs to horse motion outside
    // this group. Neither changes block lighting or the light on neighbors.
    // The charging and armored phases share the ordinary flying rig.
    // Distinct surface colors keep them readable even at low particle LOD.
    let phase = (lighting >> 22u) & 31u;
    if rigid && phase == 8u {
        let wave = 0.5 - 0.5*cos(0.31415927*f32(lighting >> 27u));
        effect = vec4f(vec3(0.26, 0.55, 1.), 0.36 + 0.24*wave);
    } else if rigid && phase == 9u {
        let phase_y = 6.5*pos.y - 0.31415927*f32(lighting >> 27u);
        let edge = smoothstep(0.22, 0.96, cos(phase_y));
        effect = vec4f(vec3(0.53, 0.9, 0.91), 0.14 + 0.41*edge);
    }
    // The weapon shares its pose with a sleeve, offhand shell or arrow.
    // Keep those surfaces matte. One full sweep per 64-tick clock cycle.
    let sheen = (ride >> 28u) & 3u;
    let tool = blade || joint == 127u || (joint >= 68u && joint <= 72u) || joint == 132u || joint == 133u;
    if sheen == 2u || (sheen == 1u && tool) {
        let t = f32((ride >> 16u) & 63u) + camera.range_data.y;
        let band = smoothstep(0.1, 0.97, cos(dot(pos, vec3(4., 8., -5.)) - t * 0.09817477));
        effect = vec4f(vec3(0.76, 0.45, 1.), 0.18 + 0.36 * band);
    }
    let flaring = elemental && (pose == 3u || pose == 2u);
    if flaring && (joint == 141u || joint == 145u) {
        effect = vec4f(vec3(1., 0.19, 0.04), 0.56);
    }
    let ember = joint == 107u && (phase == 11u || phase == 12u);
    if joint == 107u && !ember {
        out.layers.x = 1u;
    }
    let self_lit = ember || joint == 177u || (in_joint_range(joint, RIG_CUBE) && (joint & 1u) != 0u) || (elemental && ((joint & 1u) != 0u || (flaring && joint >= 148u))) || joint == RIG_GLOW.x || joint == 66u || joint == 121u || (joint >= 90u && joint <= 92u) || joint == 94u || (mantle && (lighting & (2048u | 8192u)) != 0u);
    out.tile = (lighting & 512u) | select(0u, 8u, warning) | select(0u, 1u, painted) | select(0u, 2u, self_lit);
    // Cuboid base colors already carry 0.84 on non-top faces. Give the
    // sides a cooler shadow and distinguish the underside from the front.
    out.ambient = select(1., 0.76, face < 2u);
    if face == 2u { out.ambient = 0.68; }
    // Wet fur darkens the painted markings and the undercoat together.
    if ((in_joint_range(joint, RIG_WOLF)) || joint == 181u) && (lighting & 8192u) != 0u {
        let dry = clamp((f32((lighting >> 22u) / 23u) - 1.) / 40., 0., 1.);
        out.ambient *= mix(0.5, 1., dry);
    }
    if shell {
        out.tile |= 16u;
        out.layers.x = u32(round(ink.b * 255.));
    }
    out.layers.y = pack4x8unorm(effect);
    if painted {
        out.face_uv = vec2f(texel) / 16.;
        if face == 3u { out.tile |= 4u; }
    } else {
        // True projectile triangles retain the same material in flight.
        out.face_uv = pos.xy * (20. / size);
    }
    return out;
}

// ColumnQuad in terrain/quad.rs. Reuse one six-index pattern for each
// perimeter. Both terrain passes use world coordinates for their UVs.
@vertex
fn column(
    @builtin(vertex_index) vertex: u32,
    @location(0) first: vec4<f32>,
    @location(1) last: vec4<f32>,
    @location(2) rgba: vec4<u32>,
    @location(3) packed: vec2<u32>,
    @location(4) corners: u32,
) -> Surface {
    return column_surface(vertex, first, last, rgba, packed, corners);
}

@vertex
fn water(
    @builtin(vertex_index) vertex: u32,
    @location(0) first: vec4<f32>,
    @location(1) last: vec4<f32>,
    @location(2) rgba: vec4<u32>,
    @location(3) packed: vec2<u32>,
    @location(4) corners: u32,
) -> Surface {
    var s = column_surface(vertex % 4u, first, last, rgba, packed, corners);
    let block = (s.tile & TILE_MASK) / 3u;
    if block == 8u || block == 9u {
        // A camera exactly on the water plane would see neither face.
        // Keep the surface a fraction of one height step off the lens.
        if abs(s.pos.y - camera.eye.y) < 1. {
            s.clip += camera.view_proj[1] * select(-0.00025, 0.00025, camera.range_data.z == 1.);
        }
        if vertex >= 4u {
            // Clip the second copy to the opposite side of z=0, leaving
            // x, y, w and the normal depth of all distant faces intact.
            // This slice belongs in front of the opaque depth buffer.
            s.clip.z *= -0.0001;
        }
    } else if vertex >= 4u {
        // No second copy for glass and other translucent models.
        s.clip = vec4(0., 0., -1., 1.);
    }
    return s;
}

fn column_surface(vertex: u32, first: vec4<f32>, last: vec4<f32>, rgba: vec4<u32>,
                  packed: vec2<u32>, corners: u32) -> Surface {
    var xz: vec2<f32>;
    switch vertex {
        case 0u: { xz = first.xy; }
        case 1u: { xz = first.zw; }
        case 2u: { xz = last.xy; }
        default: { xz = last.zw; }
    }
    return terrain_corner(vertex, xz, rgba, packed, corners);
}

// Opposite X and Z coordinates repeat in AACC or ACCA order.
// Only faces that round-trip exactly as column offsets use this path.
@vertex
fn rectangle(
    @builtin(vertex_index) vertex: u32,
    @location(0) diagonal: vec4<u32>,
    @location(1) origin: vec2<f32>,
    @location(2) rgba: vec4<u32>,
    @location(3) packed: vec2<u32>,
    @location(4) corners: u32,
) -> Surface {
    var turn = vec2((corners >> 18u) & 1u, (corners >> 19u) & 1u);
    var grid = diagonal * 2u;
    var restored = corners;
    if (corners & 0x80000000u) != 0u {
        // Sloped faces need the full set of height offsets. Their XZ
        // coordinates use multiples of four texels with the turn in bit 0.
        turn = diagonal.xy & vec2(1u);
        grid &= vec4(~3u);
    } else {
        // Four low bits share the duplicate shade of corner A. Recover
        // that shade before decoding any model-specific material flags.
        grid |= (vec4(corners) >> vec4(20u, 21u, 22u, 23u)) & vec4(1u);
        restored = (corners & ~(63u << 18u)) | ((packed.x & 3072u) << 12u);
    }
    let use_c = ((vec2(vertex) + turn) & vec2(2u)) != vec2(0u);
    let local = vec2<f32>(select(grid.xy, grid.zw, use_c));
    return terrain_corner(vertex, origin + local / 16., rgba, packed, restored);
}

// Shell faces store their two signed cardinal tangents in six corner bits.
fn shell_axis(code: u32) -> vec3<f32> {
    let axis = code >> 1u;
    let dir = vec3<f32>(f32(axis == 0u), f32(axis == 1u), f32(axis == 2u));
    return select(dir, -dir, (code & 1u) != 0u);
}

fn shell_tile(tile: u32) -> bool {
    return tile >= 3433u && tile <= 3484u;
}

fn straight_stem(tile: u32) -> bool {
    return tile == 312u || tile == 315u;
}

// Static sprite quads are the moving parts of the book (terrain/book.rs).
// Its packed rest pose fits below the ceiling of its source block. Recover
// the spine there before hovering, facing the reader and turning the leaf.
fn spellbook(s: Surface, right: bool, part: u32) -> Surface {
    var out = s;
    let cell = floor(s.pos);
    let pivot = cell + vec3(0.5, 13. / 16., 0.5);
    let local = s.pos - pivot;
    let reader = camera.eye.xyz - pivot;
    let close = 1. - smoothstep(3.5, 6., length(reader));
    let clock = camera.realm.y * 24000. + 320. * hash(cell);
    let bob = sin(clock * (6.2831853 / 80.));
    let tip = 0.49 + 0.06 * bob;
    let cover = mix(1.19, 0.32, close);
    var tilt = select(-cover, cover, right);
    if part == 1u { tilt = 0.; }
    if part == 3u {
        let turn = smoothstep(0.36, 0.87, fract(clock / 60.));
        tilt = mix(cover, 3.14159265 - cover, turn);
    }
    // Fold the paper around its inner edge, then tip the book as a unit.
    let spine = 1.5 / 16.;
    let dx = local.x * cos(tilt) - (local.y - spine) * sin(tilt);
    let dy = local.x * sin(tilt) + (local.y - spine) * cos(tilt) + spine;
    let height = dy * cos(tip) - local.z * sin(tip);
    let depth = dy * sin(tip) + local.z * cos(tip);
    let glance = atan2(reader.x + 0.00001, reader.z) - 0.35 + 0.10 * bob;
    let forward = vec2(sin(glance), cos(glance));
    let offset = forward * depth + vec2(forward.y, -forward.x) * dx;
    out.pos = pivot + vec3(offset.x, 0.234 + 0.034 * bob + height, offset.y);
    out.clip = project_world(out.pos);
    if part >= 2u {
        // The two printed leaves occupy the final tile in the panel sheet.
        out.color = vec3(local.xz * vec2(25.4, 36.3) - vec2(8.), 0.);
    } else {
        out.tile = 511u;
    }
    return out;
}

fn terrain_corner(vertex: u32, xz: vec2<f32>, rgba: vec4<u32>, packed: vec2<u32>, corners: u32) -> Surface {
    let material = packed.x;
    // A and C store their 17th fixed-point bits in corner bits 30 and 17.
    var height = packed.y | ((corners >> 14u) & 65536u);
    var shade = (material >> 10u) & 3u;
    if (corners & 0x80000000u) != 0u {
        if vertex != 0u {
            let offset = (corners >> (10u * (vertex - 1u))) & 1023u;
            height = (height + offset - 512u) & 131071u;
        }
    } else {
        // Each pair of consecutive corners shares a height. Bit 16
        // distinguishes AABB from ABBA, including either winding.
        let turn = (corners >> 16u) & 1u;
        if ((vertex + turn) & 2u) != 0u {
            height = (corners & 65535u) | ((corners >> 1u) & 65536u);
        }
        shade = (corners >> (22u + 2u * vertex)) & 3u;
    }
    let y = select(f32(height), f32(height) - 131072., height >= 98304u);
    let pos = vec3(xz.x, y / 256. - 1., xz.y);
    let tile = (material & 511u) | ((material & 512u) << 9u)
        | ((material & 0x3000u) << 18u) | ((material & 0x4000u) << 3u) | (rgba.a << 9u);
    var out = surface(vertex, pos, vec3<f32>(rgba.rgb) / 255., tile);
    let index = out.tile & TILE_MASK;
    if index == 2180u {
        // One-pixel stems swivel around the center of the root texel.
        let side = select(-0.03125, 0.03125, vertex == 1u || vertex == 2u);
        let center = pos + vec3(-side, 0., 0.03125);
        let eye = camera.eye.xz - center.xz;
        let right = vec2(eye.y, -eye.x) * inverseSqrt(max(dot(eye, eye), 1e-8));
        out.pos = center + vec3(right.x, 0., right.y) * side;
        out.clip = project_world(out.pos);
        return out;
    }
    if index == 480u { return spellbook(out, (material & 0x8000u) != 0u, shade); }
    if index == 25u || index == 31u {
        // Flowing tops store east, west, south and north in the
        // spare variant, AO and lid bits. See terrain/flow.rs.
        out.tile &= ~VARIANT_TINT;
        out.face_uv = vec2(f32((material >> 9u) & 1u) - f32((material >> 10u) & 1u),
                           f32((material >> 11u) & 1u) - f32((material >> 15u) & 1u));
        return out;
    }
    if straight_stem(index) {
        // Stems span up to 17 texels. Anchor the root on the lowered soil
        // and interpolate to the current tip without wrapping at maturity.
        out.face_uv.y = select(fract(-pos.y), 1., (height & 255u) == 240u);
    }
    if shell_tile(index) {
        let lid = (material & 0x8000u) != 0u;
        let side = index < 3484u && (index - 3433u) % 3u == 0u;
        let uv = vec2<f32>(f32(vertex == 1u || vertex == 2u), f32(vertex >= 2u));
        // Six rows below the joint, ten above. The complete side
        // matches the single tile used on miniatures and in the slot.
        let height_uv = select(uv.y * 6., 6. + uv.y * 10., lid) / 16.;
        out.face_uv = vec2(uv.x, select(uv.y, height_uv, side));
        out.ambient = select(1., 0.7, index == 3484u);
        if lid {
            let u = shell_axis((corners >> 22u) & 7u);
            let v = shell_axis((corners >> 25u) & 7u);
            // Step inside the panel before flooring. A touching box owns a
            // different copy of the same vertex, including at negative Y.
            let inside = pos + u * (0.25 - uv.x * 0.5) + v * (0.25 - uv.y * 0.5) - cross(u,v) * 0.25;
            let owner = floor(inside) + vec3(0.5);
            for (var i = 0u; i < 64u; i += 2u) {
                let center = camera.lids[i];
                if center.w == 0. { break; }
                if center.w < 0. && all(center.xyz == owner) {
                    let lift = camera.lids[i + 1u];
                    let rel = pos - owner;
                    let radial = rel - lift.xyz * dot(lift.xyz, rel);
                    let turn = lift.w * 4.71238898;
                    let delta = radial * (cos(turn) - 1.) + cross(lift.xyz, radial) * sin(turn);
                    out.clip = project_world(pos + delta + lift.xyz * (lift.w * 0.5));
                    break;
                }
            }
        }
        return out;
    }
    // Preserve local axes for texture projection. A carving's unposed
    // mesh fits strictly inside the XZ cell, even at the tips of the ears.
    let carving = out.tile & TILE_MASK;
    if carving >= 3209u && carving < 3244u {
        var p = fract(pos) * 16. - vec3(8., 0., 8.);
        let turn = f32(rgba.r & 15u) * 0.3926990817;
        let flags = rgba.g & 15u;
        let joint = flags >> 2u;
        let tick = select(0., camera.realm.y * 24000., (flags & 2u) != 0u);
        if joint == 1u {
            let angle = 0.16 * (1. - cos(tick * 0.62831853));
            let arm = p.yz - vec2(3., 1.);
            p = vec3(p.x, vec2(3., 1.) + arm * cos(angle) + vec2(-arm.y, arm.x) * sin(angle));
        } else if joint >= 2u {
            let side = select(-1., 1., joint == 3u);
            let phase = tick * select(0.62831853, 0.78539816, joint == 3u);
            let angle = side * (0.49 + 0.2 * (1. - cos(phase)));
            let pivot = vec2(side * 5., 7.);
            let arm = p.xy - pivot;
            let xy = arm * cos(angle) + vec2(-arm.y, arm.x) * sin(angle);
            let sweep = vec2(xy.x, p.z - 1.);
            let xz = sweep * cos(0.39) + vec2(sweep.y, -sweep.x) * side * sin(0.39);
            p = vec3(pivot.x + xz.x, pivot.y + xy.y, 1. + xz.y);
        }
        if (flags & 1u) != 0u {
            p.y += 4.;
            p.z -= select(4., 1., carving >= 3214u && carving < 3219u);
        }
        let xz_rotated = p.xz * cos(turn) + vec2(-p.z, p.x) * sin(turn);
        let posed = vec3(xz_rotated.x + 8., p.y, xz_rotated.y + 8.);
        out.clip = project_world(floor(pos) + posed / 16.);
    }
    // The two strips hang from one fixed rail. Share the displacement
    // along the fold, including when viewed from the back. Cloth faces
    // carry their horizontal normal in RG, unlike the timber beside them.
    let cloth = out.tile & TILE_MASK;
    if banner_cloth(cloth) {
        let direction = (out.color.xy * 2. - 1.) * vec2(-1., 1.);
        let depth = select(0., 0.875, cloth >= 2553u) + select(0.875, 0., vertex >= 2u);
        // Use the undeformed position. Both edges are inside the cell.
        let rail = select(1.96875, 0.78125, out.color.z > 0.5);
        let cell = vec3<i32>(vec3(floor(pos.x), round(pos.y + depth - rail), floor(pos.z)));
        let key = (vec2<u32>(cell.xz) << vec2(6u)) | (vec2(u32(cell.y), u32(cell.y) >> 6u) & vec2(63u));
        for (var i = 0u; i < u32(camera.material_frames.z); i++) {
            let b = camera.banners[i];
            let dye = (b.z >> 30u) | ((b.w >> 30u) << 2u);
            if all(key == b.xy) && dye == (cloth - 2537u) % 16u {
                out.layers = b.zw & vec2(0x3fffffffu);
                break;
            }
        }
        // A full sway every 100 ticks in a 24,000-tick day.
        let phase = camera.realm.y * 1507.9645 + dot(pos.xz, vec2(0.47, 0.31));
        // Both sides of each strip share this phase at the seam. The
        // lower hem trails the middle of the cloth in a passing gust.
        let wind = phase - depth * 1.23;
        let swing = 0.063 + 0.041 * sin(wind) + 0.017 * sin(2. * wind - depth);
        let push = direction * (depth * swing);
        out.clip = project_world(pos + vec3(push.x, depth * swing * swing * 0.5, push.y));
        out.face_uv = vec2(f32(vertex == 1u || vertex == 2u), f32(vertex >= 2u));
    }
    // Rotate about the lower rear edge of the lid. Keep the unposed position for
    // texture projection so the grain and clasp stay fixed to the lid.
    if (material & 0x8000u) != 0u && (index == 88u || index == 100u || (index >= 102u && index <= 104u)) {
        // A moving plate replaces the static one, even when the column
        // update reaches the GPU during the two ticks of travel.
        for (var i = 0u; i < 16u; i++) {
            let head = camera.pistons[i];
            if head.w == 0 { break; }
            if all((rgba.rgb & vec3(1u)) == vec3<u32>(head.xyz & vec3(1i))) &&
               all(abs(pos - (vec3<f32>(head.xyz) + vec3(0.5))) <= vec3(0.5)) {
                out.clip = vec4(0., 0., -1., 1.);
                break;
            }
        }
    } else if (material & 0x8000u) != 0u {
        for (var i = 0u; i < 64u; i += 2u) {
            let center = camera.lids[i];
            if center.w == 0. { break; }
            if center.w < 0. { continue; }
            let hinge = camera.lids[i + 1u];
            let rel = pos - center.xyz;
            let depth = dot(rel.xz, hinge.xy);
            let lateral = dot(rel.xz, vec2(-hinge.y, hinge.x));
            if abs(rel.y) < 0.5 && abs(depth) < 0.5 && abs(lateral) < center.w {
                let arm = vec2(depth + 0.4375, rel.y);
                let delta = arm * (hinge.w - 1.) + vec2(-arm.y, arm.x) * hinge.z;
                out.clip = project_world(pos + vec3(hinge.x * delta.x, delta.y, hinge.y * delta.x));
                break;
            }
        }
    }
    // The bowl and clapper move. Stone piers and the hanging bar stay put.
    if out.tile == 2761u {
        for (var i = 0u; i < 16u; i++) {
            let swing = camera.bells[i];
            if swing.w == 0. { break; }
            if all(floor(pos) == swing.xyz) {
                let axis = select(vec2(1., 0.), vec2(0., 1.), swing.w > 0.);
                let age = abs(swing.w) - 1. + clamp(camera.range_data.y, 0., 1.);
                let angle = 0.42 * sin(1.4 * age) * exp(-0.23 * age) * (1. - age * 0.1);
                let rel = pos - swing.xyz - vec3(0.5, 0.8125, 0.5);
                let arm = vec2(dot(rel.xz, axis), rel.y);
                let delta = arm * (cos(angle) - 1.) + vec2(-arm.y, arm.x) * sin(angle);
                out.clip = project_world(pos + vec3(axis.x * delta.x, delta.y, axis.y * delta.x));
                break;
            }
        }
    }
    out.ambient = 1. - 0.115 * f32(shade);
    return out;
}

// Inset and stepped miniatures use the same block-space texture
// window as the placed mesh. See Vertex::project_face in terrain.rs.
const DRAGON_SCALE = 0x80000000u;

fn moving_surface(vertex: u32, pos: vec3<f32>, color: vec3<f32>, tile: u32) -> Surface {
    var out = surface(vertex, pos, color, tile);
    let selector = out.tile & TILE_MASK;
    // The dynamic encounter stream has no skin attributes. The flat and
    // luminous selectors reserve negative shade for the dragon's UVs.
    if (selector == 510u || selector == 511u) && color.z < 0. && color.z >= -1.1 {
        let hurt = color.x >= 4096.;
        out.face_uv = color.xy - vec2(select(0., 4096., hurt), 0.);
        out.layers = vec2(DRAGON_SCALE, select(0u, 1u, hurt));
        out.color = vec3(-color.z);
    } else if banner_cloth(selector) && color.z >= 1048576. {
        let parts = vec3<u32>(color);
        out.face_uv = vec2<f32>(parts.xy >> vec2(20u));
        out.layers = vec2((parts.x & 0xfffffu) | ((parts.y & 1023u) << 20u),
            ((parts.y & 0xfffffu) >> 10u) | ((parts.z & 0xfffffu) << 10u));
        out.color = vec3(1.);
    } else if (tile & MINIATURE) != 0u && color.z < 0. {
        out.face_uv = color.xy;
        out.color = unpack4x8unorm(u32(-color.z - 1.)).rgb;
    }
    return out;
}

// A single camera-facing strip per filtered span avoids double blending at
// the center line. Reorient from the current eye for each split-screen view.
@vertex
fn beam(
    @builtin(vertex_index) vertex: u32,
    @location(0) pos: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) tile: u32,
) -> Surface {
    var s = surface(vertex, pos, color, tile);
    let d = camera.eye.xyz - pos;
    let right = normalize(vec3(d.z, 0., -d.x) + vec3(0.00001, 0., 0.));
    // Project a turning square shaft onto the halo. The sums and
    // differences of its axes give the outer edges and the near corner.
    // Keep one quad per span so filters meet exactly at a color change.
    let turn = camera.realm.y * 24000. * 0.05235988;
    let axis = abs(right.xz * cos(turn) + vec2(-right.z, right.x) * sin(turn));
    s.face_uv.y = 0.31 * (axis.x + axis.y);
    s.ambient = 0.31 * (axis.x - axis.y);
    s.pos += right * (s.face_uv.x - 0.5) * 0.76;
    s.clip = project_world(s.pos);
    return s;
}

@fragment
fn beam_material(s: Surface) -> @location(0) vec4<f32> {
    let x = 2. * s.face_uv.x - 1.;
    let r = abs(x);
    let edge = s.face_uv.y;
    let core = 1. - smoothstep(edge - 0.025, edge + 0.025, r);
    let ridge = 1. - smoothstep(0.01, 0.08, abs(x - s.ambient));
    let wave = sin(3.14159265 * (s.pos.y - camera.realm.y * 2400.));
    let halo = (1. - r) * (0.42 + 0.08 * wave);
    let light = mix(s.color, vec3(1.), core * (0.12 + 0.21 * ridge + 0.06 * wave));
    return vec4(light, mix(halo, 0.9 + 0.08 * ridge, core));
}

@vertex
fn actor(
    @builtin(vertex_index) vertex: u32,
    @location(0) pos: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) tile: u32,
) -> Surface {
    return actor_surface(vertex, pos, color, tile);
}

@vertex
fn glow_actor(
    @builtin(instance_index) copy: u32,
    @builtin(vertex_index) vertex: u32,
    @location(0) pos: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) tile: u32,
) -> Surface {
    return projected_rim(actor_surface(vertex, pos, color, tile), copy);
}

fn actor_surface(
    vertex: u32,
    pos: vec3<f32>,
    color: vec3<f32>,
    tile: u32,
) -> Surface {
    var at = pos;
    // Indices start at one. A solid-color vertex may have all bits set.
    let code = (tile >> 20u) & 1023u;
    var index = select(code, ((code & 3u) << 8u) | ((tile >> 9u) & 255u), (tile & BRIGHT) == BRIGHT);
    var part = 0u;
    if index > 545u && index <= 578u {
        index -= 545u;
        part = 1u;
        at = ride_turn(at, 512u + index - 1u);
    } else if index > 578u && index <= 611u {
        index -= 578u;
        part = 2u;
    }
    if index > 0u && index <= 545u {
        let offset = offsets[index - 1u];
        // Only the local visible avatar carries a positive flag. Keep other
        // players, the world and the sleeper visible when the camera closes in.
        if offset.w > 0. && camera.player_offset.w == 0. {
            var hidden: Surface;
            hidden.clip = vec4(0., 0., -1., 1.);
            return hidden;
        }
        if abs(offset.w) >= 2. {
            let slot = u32(abs(offset.w) - 2.);
            at = ride_turn(grade(at, slot, 512u + index - 1u, part), slot);
        } else if part == 2u {
            let pivot = pivots[512u + index - 1u];
            at = turn_around(at, vec4(pivot.xyz, pivot.y));
        } else {
            at += camera.player_offset.xyz * offset.w;
        }
        at += offset.xyz * (1. - camera.range_data.y);
    }
    var out = moving_surface(vertex, at, color, tile);
    let selector = out.tile & TILE_MASK;
    if selector == 3775u || selector == 3776u {
        // Place the eye just outside the six-texel shell, including at
        // oblique angles. The frame continues to occlude it normally.
        let n = normalize(camera.eye.xyz - at + vec3(0., 0., 0.00001));
        let right = normalize(vec3(n.z, 0., -n.x) + vec3(0.00001, 0., 0.));
        let up = cross(n, right);
        let radius = 0.1875 * dot(abs(n), vec3(1.));
        let uv = (out.face_uv - 0.5) * 0.44;
        out.pos += n * (radius + 0.004) + right * uv.x + up * uv.y;
        out.clip = project_world(out.pos);
    }
    if selector == 510u {
        out.light = 512u;
    }
    return out;
}

// Each particle is one instance. Orient its quad toward the camera, retaining
// world-space depth and sampling a small patch of the active texture pack.
@vertex
fn chip(
    @builtin(vertex_index) vertex: u32,
    @location(0) at: vec3<f32>,
    @location(1) step: vec3<f32>,
    @location(2) tint: vec3<f32>,
    @location(3) tile: u32,
    @location(4) size: f32,
    @location(5) quadrant: u32,
) -> Surface {
    let center = at + step * camera.range_data.y;
    var out = surface(vertex, center, tint, tile);
    let rows = transpose(camera.view_proj);
    let right = normalize(rows[0].xyz);
    let up = normalize(rows[1].xyz);
    let xy = (out.face_uv - 0.5) * size * smoothstep(0.14, 0.52, out.clip.w);
    out.pos = center + right * xy.x + up * xy.y;
    out.clip = project_world(out.pos);
    if (out.tile & TILE_MASK) == 480u {
        // A blast uses a complete item-sheet mask, with a stable pair
        // of flips to keep the openings from all facing the same way.
        let frame = quadrant & 65535u;
        let mirror = vec2((quadrant & 65536u) != 0u, (quadrant & 131072u) != 0u);
        let uv = select(out.face_uv, 1. - out.face_uv, mirror);
        out.face_uv = vec2<f32>(f32(frame % 16u), f32(frame / 16u)) * 16. + 0.01 + uv * 15.98;
    } else {
        out.face_uv = (vec2<f32>(f32(quadrant % 4u), f32(quadrant / 4u)) + out.face_uv) * 0.25;
    }
    return out;
}

fn hash(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.yzx + vec3(33.33));
    return fract((q.x + q.y) * q.z);
}

fn horizon(dir: vec3<f32>) -> vec3<f32> {
    return mix(vec3(0.75, 0.86, 0.88), vec3(0.24, 0.55, 0.79), smoothstep(-0.12, 0.78, dir.y));
}

fn banner_cloth(tile: u32) -> bool {
    return tile >= 2537u && tile < 2569u;
}

fn planar(p: vec3<f32>, normal: vec3<f32>) -> vec2<f32> {
    if abs(normal.y) > 0.5 { return p.xz; }
    return vec2(select(p.x, p.z, abs(normal.x) > 0.5), -p.y);
}

fn block_uv(s: Surface, normal: vec3<f32>, id: u32, tick: f32) -> vec2<f32> {
    var uv = planar(s.pos, normal);
    if (s.tile & MINIATURE) != 0u || shell_tile(s.tile & TILE_MASK) || banner_cloth(s.tile & TILE_MASK) {
        uv = clamp(vec2(s.face_uv.x, 1. - s.face_uv.y), vec2(0.001), vec2(0.999));
    } else if straight_stem(s.tile & TILE_MASK) {
        uv.y = clamp(s.face_uv.y, 0.001, 0.999);
    }

    // Move water and lava in whole texels.
    if id >= 8u && id <= 11u {
        let rate = select(0.32, 0.15, id >= 10u);
        let shift = floor(tick * rate) / 16.;
        if (s.tile & TILE_MASK) % 3u == 1u {
            if id % 2u == 0u && (s.tile & MINIATURE) == 0u {
                // Sample along the shared current. A flat sheet can
                // ripple in place without picking an arbitrary heading.
                let dir = round(s.face_uv);
                if any(dir != vec2(0.)) {
                    // Keep diagonal ripples on the same 16px world grid.
                    // Drop whole blocks before the sum at large coordinates.
                    let cell = floor(fract(s.pos.xz) * 16.);
                    uv = (vec2(dot(cell, vec2(dir.y, -dir.x)), dot(cell, dir)) + 0.5) / 16.;
                    uv.y -= shift;
                } else {
                    uv.y += round(1.5 * sin(floor(uv.x * 4.) + shift * 6.2831853)) / 16.;
                }
            } else {
                let phase = shift * 6.2831853;
                uv.y += round(1.25 * sin(floor(uv.x * 4.) + phase)) / 16.;
                if id == 11u { uv.x -= round(1.5 * cos(floor(uv.y * 4.) + phase)) / 16.; }
            }
        } else if id % 2u == 0u {
            uv.y -= shift;
        }
    }
    if id == 90u || id == 119u {
        uv.y += floor(tick * 0.22) / 16.;
    }
    return uv;
}

// Half-open material ranges. Both tests are cheap and side-effect free,
// so use & and | to avoid a chain of branches per fragment on WebGPU.
fn in_range(value: u32, first: u32, end: u32) -> bool {
    return (value >= first) & (value < end);
}

fn has_cutout(id: u32) -> bool {
    let ids = vec4u(id);
    return any(ids == vec4u(6u, 20u, 30u, 31u))
        | any(ids == vec4u(32u, 51u, 52u, 59u))
        | any(ids == vec4u(64u, 65u, 71u, 83u))
        | any(ids == vec4u(96u, 101u, 102u, 104u))
        | any(ids == vec4u(105u, 106u, 111u, 115u))
        | (id == 124u) | in_range(id, 37u, 41u);
}

// Material selectors 400..433 are skins and 480 is the sprite sheet.
// The four turns of each glaze share one physical tile at atlas y=400.
fn glazed(tile: u32) -> bool {
    return in_range(tile, 434u, 499u) & (tile != 480u);
}

fn canopy(tile: u32) -> bool {
    return in_range(tile, 624u, 720u);
}

fn timber(tile: u32) -> bool {
    return in_range(tile, 528u, 624u);
}

fn masonry(tile: u32) -> bool {
    return in_range(tile, 499u, 509u) | in_range(tile, 512u, 517u);
}

fn quarry(tile: u32) -> bool {
    return in_range(tile, 720u, 849u);
}

fn garden(tile: u32) -> bool {
    return in_range(tile, 864u, 871u);
}

fn lush(tile: u32) -> bool {
    return in_range(tile, 896u, 960u);
}

fn joinery(tile: u32) -> bool {
    return in_range(tile, 1024u, 1342u);
}

fn stonecutter(tile: u32) -> bool {
    return in_range(tile, 517u, 524u);
}

// Keep the hand, placed blocks, loose stacks and selection overlay on
// the same atlas path, including runtime rows above the skin selectors.
fn reef(tile: u32) -> bool {
    return in_range(tile, 1440u, 1480u);
}

fn copper(tile: u32) -> bool {
    return in_range(tile, 1480u, 1576u);
}

fn ancient_plant(tile: u32) -> bool {
    return in_range(tile, 3561u, 3585u);
}

fn relic(tile: u32) -> bool {
    return in_range(tile, 3145u, 3205u);
}

fn ocean(tile: u32) -> bool {
    return in_range(tile, 2633u, 2697u);
}

fn indicator(tile: u32) -> bool {
    return in_range(tile, 3945u, 3963u);
}

fn has_block_texture(tile: u32) -> bool {
    return (tile < 400u) | glazed(tile) | masonry(tile) | stonecutter(tile)
        | timber(tile) | canopy(tile) | quarry(tile) | garden(tile) | lush(tile) | joinery(tile)
        | in_range(tile, 1344u, 1348u) | in_range(tile, 1408u, 1411u)
        | reef(tile) | copper(tile) | in_range(tile, 1576u, 1631u)
        | in_range(tile, 1696u, 1707u) | in_range(tile, 1712u, 1789u)
        | in_range(tile, 1792u, 1817u) | in_range(tile, 1826u, 1924u)
        | in_range(tile, 1929u, 4089u);
}

fn finish_origin(slot: u32) -> vec2<i32> {
    // The next 256-wide bank begins at virtual y=2048 (textures::strips).
    let y = 1632u + (slot / 16u) * 16u;
    let x = (slot % 16u) * 16u + (y / 2048u) * 256u;
    return vec2<i32>(i32(x), i32(y % 2048u));
}

// Stone, grass, soil, cobble, boards, sand, gravel, ore and logs.
// No cutouts, animation, alternate UVs or material effects on these faces.
fn plain_face(tile: u32) -> bool {
    let id = (tile & TILE_MASK) / 3u;
    return (tile & (MINIATURE | VARIANT_TINT)) == 0u
        && ((id >= 1u && id <= 5u) || (id >= 12u && id <= 17u));
}

// Compute the footprint before wrapping, leaf jitter and animation. A
// neighboring pixel may cross a block edge or a frame boundary. Neither
// is evidence that the texture is being minified.
struct Footprint {
    lod: f32,
    offset: vec2<f32>,
}

fn footprint(dx: vec3<f32>, dy: vec3<f32>, normal: vec3<f32>, tile: u32) -> Footprint {
    let u = planar(dx, normal) * 16.;
    let v = planar(dy, normal) * 16.;
    let x2 = dot(u, u);
    let y2 = dot(v, v);
    let major = max(x2, y2);
    if (tile & MINIATURE) != 0u || major <= 1. {
        return Footprint(0., vec2(0.));
    }
    // Two samples along the longer axis keep shallow ground detailed.
    // Use one isotropic sample for remapped, rotated and animated faces.
    let lod = 0.5 * log2(major);
    if plain_face(tile) {
        let ratio = min(x2, y2) / major;
        let amount = (1. - smoothstep(0.20, 0.5, ratio)) * smoothstep(0., 1., lod);
        return Footprint(max(0., lod - amount), select(v, u, x2 > y2) * (amount / 64.));
    }
    return Footprint(lod, vec2(0.));
}

// Each tile ends at its own 1x1 mip. Nearest XY and a texel-center
// address avoid borrowing from adjacent tiles, even at a bank edge.
fn face_sample(origin: vec2<i32>, pos: vec2<i32>, lod: f32) -> vec4<f32> {
    if lod <= 0. { return textureLoad(atlas, origin + pos, 0); }
    let coord = (vec2<f32>(origin + pos) + 0.5) / vec2<f32>(textureDimensions(atlas, 0));
    return textureSampleLevel(atlas, terrain_sampler, coord, lod);
}

fn tile_pos(uv: vec2<f32>) -> vec2<i32> {
    // fract of a tiny negative can round to 1.0.
    return min(vec2<i32>(floor(fract(uv) * 16.)), vec2<i32>(15));
}

fn block_color(
    s: Surface,
    normal: vec3<f32>,
    base: vec3<f32>,
    mottling: f32,
    dist: f32,
    blend: bool,
    area: Footprint,
) -> vec4<f32> {
    var tile = s.tile & TILE_MASK;
    // Barrel mouths swap only for a viewer of this specific cell. Merged
    // faces can cover several neighboring barrels. Locate the owner per pixel.
    if tile == 2474u && (s.tile & MINIATURE) == 0u {
        // As in material(), the screen-space derivative normal points inward.
        let owner = floor(s.pos + normal * 0.01) + vec3(0.5);
        for (var i = 0u; i < 64u; i += 2u) {
            let center = camera.lids[i];
            if center.w == 0. { break; }
            if center.w < 0. && all(center.xyz == owner) {
                tile = 2476u;
                break;
            }
        }
    }
    var origin = vec2<i32>(i32(tile % 16u), i32(tile / 16u)) * 16;
    let face = select(
        select(0.78, 0.89, abs(normal.z) > 0.5),
        select(0.58, 1., normal.y < 0.),
        abs(normal.y) > 0.5,
    );
    if plain_face(s.tile) {
        if dist >= 95. { return vec4(base, 1.); }
        let coords = planar(s.pos, normal);
        var pixel = face_sample(origin, tile_pos(coords - area.offset), area.lod);
        if any(area.offset != vec2(0.)) {
            let other = face_sample(origin, tile_pos(coords + area.offset), area.lod);
            pixel = 0.5 * (pixel + other);
        }
        let color = pixel.rgb * face * (1. + mottling);
        return vec4(mix(base, color, pixel.a * (1. - smoothstep(36., 95., dist))), 1.);
    }
    let id = select(tile / 3u, select(6u, 18u, tile >= 639u), canopy(tile) && tile < 672u);
    let tick = camera.realm.y * 24000.;
    var uv = block_uv(s, normal, id, tick);
    // A spore blossom folds over a horizontal crease. Project both
    // halves down the length of the petal, even on the shallow half.
    if tile == 917u && (s.tile & MINIATURE) == 0u {
        uv = vec2(select(s.pos.x, s.pos.z, abs(normal.x) > abs(normal.z)), -s.pos.y);
    }
    if tile >= 1460u && tile < 1480u && (s.tile & MINIATURE) == 0u {
        // The broad fan rises toward its tip. The slope, including on the
        // underside, identifies which way its attachment points.
        let along_x = abs(normal.x) > abs(normal.z);
        let across = select(s.pos.xz, s.pos.zx, along_x);
        let slope = select(normal.z, normal.x, along_x) * normal.y;
        // Map the whole drawing onto the selection footprint. Each
        // floor blade spans six sixteenths from its center to the tip.
        let wall = tile >= 1470u;
        let local = fract(across) - vec2(0.5);
        let width = local.x * select(16. / 12., 1., wall) + 0.5;
        let reach = select(abs(local.y) * (16. / 6.), (0.5 - sign(slope) * local.y) * (16. / 11.), wall);
        uv = clamp(vec2(width, 1. - reach), vec2(0.001), vec2(0.999));
    }
    // Five alternate support directions share the four crystal cutouts.
    let crystal = tile == 2346u || (tile >= 2348u && tile <= 2374u);
    var crystal_tile = tile;
    if tile >= 2355u && tile <= 2374u {
        let turn = (tile - 2355u) / 4u + 1u;
        let stage = (tile - 2355u) % 4u;
        crystal_tile = select(2347u + stage, 2346u, stage == 0u);
        let project = select(select(s.pos.xz, s.pos.zx, turn < 4u), s.pos.xy, turn == 1u);
        uv = vec2(project.x, select(-project.y, project.y, (turn & 1u) == 1u));
    }
    // Ice crystals share the same upright drawing on all six supports.
    let ice_crystal = tile >= 3889u && tile < 3895u;
    if ice_crystal {
        let turn = tile - 3889u;
        crystal_tile = 3889u;
        let project = select(select(s.pos.xz, s.pos.zx, turn < 4u), s.pos.xy, turn < 2u);
        uv = vec2(project.x, select(-project.y, project.y, (turn & 1u) == 1u));
    }
    let hearth_flame = tile == 2417u || tile == 2429u;
    if hearth_flame && (s.tile & MINIATURE) == 0u {
        // Flames start three texels above the ground at the top of the fuel.
        uv.y = clamp(fract(uv.y) * (16. / 13.), 0.001, 0.999);
    }
    let shoots = (garden(tile) && tile <= 867u) || (tile >= 2509u && tile < 2513u)
        || (tile >= 2532u && tile < 2537u) || (tile >= 3561u && tile <= 3567u);
    let gel = (garden(tile) && tile >= 868u) || (tile >= 1704u && tile <= 1706u);
    if (id == 59u || shoots) && (s.tile & MINIATURE) == 0u {
        uv.y -= 1. / 16.;
    }
    if id == 18u && (s.tile & MINIATURE) == 0u {
        let cell = floor(s.pos + normal * 0.001);
        uv += fract(vec2(dot(cell, vec3(5., 3., 9.)), dot(cell, vec3(7., 11., 3.))) / 16.);
    }
    var next_origin = vec2<i32>(0);
    var fade = 0.;
    var pos = tile_pos(uv);
    // The shelf's six slots read left to right from the front. World UVs
    // increase toward the viewer's left on north and east (inward normal).
    if tile >= 3257u && tile < 3321u && (s.tile & MINIATURE) == 0u
        && (normal.z > 0.5 || normal.x < -0.5) {
        pos.x = 15 - pos.x;
    }
    if glazed(tile) {
        let index = tile - 434u - select(0u, 1u, tile > 480u);
        origin = vec2<i32>(i32(index % 16u) * 16, 400);
        switch index / 16u {
            case 1u: { pos = vec2<i32>(pos.y, 15 - pos.x); }
            case 2u: { pos = vec2<i32>(15) - pos; }
            case 3u: { pos = vec2<i32>(15 - pos.y, pos.x); }
            default: {}
        }
    } else if timber(tile) || canopy(tile) {
        // Six timber and six foliage, root and fungus rows follow the workshop at y=432.
        origin.y -= 80;
    } else if garden(tile) {
        // The crop and gel share a row after the nine quarry rows.
        origin = vec2<i32>(i32(tile - 864u) * 16, 784);
    } else if tile >= 1344u && tile <= 1347u {
        var index = tile - 1344u;
        if tile == 1347u {
            index += (u32(round(tick)) / 3u) % 8u;
        }
        origin = vec2<i32>(i32(index) * 16, 1120);
    } else if lush(tile) {
        // Keep the paid stand anchored above the four undergrowth rows.
        var index = tile - 896u;
        if index == 61u {
            index += (u32(round(tick)) / 5u) % 3u;
        }
        origin = vec2<i32>(i32(index % 16u) * 16, 1136 + i32(index / 16u) * 16);
    } else if tile >= 1408u && tile <= 1410u {
        origin = vec2<i32>(i32(tile - 1408u) * 16, 1200);
    } else if reef(tile) {
        let index = tile - 1440u;
        origin = vec2<i32>(i32(index % 16u) * 16, 1216 + i32(index / 16u) * 16);
    } else if tile >= 1528u && tile < 1576u {
        let index = tile - 1528u;
        origin = vec2<i32>(i32(index % 16u) * 16, 1328 + i32(index / 16u) * 16);
    } else if tile >= 1512u && tile < 1528u {
        origin = vec2<i32>(i32(tile - 1512u) * 16, 1312);
    } else if copper(tile) {
        let index = tile - 1480u;
        origin = vec2<i32>(i32(index % 16u) * 16, 1264 + i32(index / 16u) * 16);
    } else if tile >= 1712u && tile < 1789u {
        let index = tile - 1712u;
        origin = vec2<i32>(i32(index % 16u) * 16, 1376 + i32(index / 16u) * 16);
    } else if tile >= 1792u && tile < 1794u {
        origin = vec2<i32>(i32(tile - 1792u) * 16, 1456);
    } else if tile >= 1794u && tile < 1817u {
        let slot = tile - 1794u;
        origin = vec2<i32>(i32(slot % 16u) * 16, 1472 + i32(slot / 16u) * 16);
    } else if tile >= 1826u && tile < 1852u {
        let slot = tile - 1826u;
        origin = vec2<i32>(i32(slot % 16u) * 16, 1504 + i32(slot / 16u) * 16);
    } else if tile >= 1852u && tile < 1873u {
        let slot = tile - 1852u;
        origin = vec2<i32>(i32(slot % 16u) * 16, 1536 + i32(slot / 16u) * 16);
    } else if tile >= 1625u && tile < 1631u {
        // Last six projections in the second row of the chain sheet.
        origin = vec2<i32>(i32(tile - 1625u + 8u) * 16, 1584);
    } else if tile >= 1873u && tile < 1897u {
        let slot = tile - 1873u;
        origin = vec2<i32>(i32(slot % 16u) * 16, 1568 + i32(slot / 16u) * 16);
    } else if tile == 1929u || tile == 1953u {
        let lamp = tile == 1953u;
        let base_slot = select(0u, 24u, lamp);
        let count = select(22u, 8u, lamp);
        let frame = select(camera.material_frames.x, camera.material_frames.y, lamp);
        origin = finish_origin(base_slot + u32(frame));
        next_origin = finish_origin(base_slot + (u32(frame) + 1u) % count);
        fade = fract(frame);
    } else if tile >= 3337u && tile < 3401u {
        // Sculk. Pores breathe slowly, listening tips and warnings
        // pulse faster, a bloom completes its cycle in eight ticks.
        let slot = tile - 3337u;
        let slow = slot < 12u || (slot >= 20u && slot < 28u) || (slot >= 36u && slot < 44u);
        let moving = slot < 16u || (slot >= 20u && slot < 52u);
        let frame = select(0u, u32(round(tick)) / select(2u, 6u, slow) % 4u, moving);
        origin = finish_origin(tile - 1929u + frame);
    } else if banner_cloth(tile) && s.layers.x != 0u {
        let strip = (tile - 2537u) / 16u;
        let pixel = strip * 256u + u32(pos.y) * 16u + u32(pos.x);
        let mask = camera.masks[pixel / 4u][pixel % 4u];
        var dye = (tile - 2537u) % 16u;
        for (var i = 0u; i < 6u; i++) {
            let layer = s.layers[i / 3u] >> ((i % 3u) * 10u);
            let pattern = (layer >> 4u) & 63u;
            if pattern == 0u { break; }
            // Packed ominous tail (pennants::masks::packed). Apply the
            // light gray per-fess and roundel, then the unwashed black edge.
            if pattern == 33u || pattern == 34u {
                if (mask & ((1u << 17u) | (1u << 27u))) != 0u { dye = layer & 15u; }
                if pattern == 34u && (mask & (1u << 29u)) != 0u { dye = 15u; }
                // See pennants::masks::brow. Each halfword holds ten
                // ordinary stencils, then a five-bit outpost dye code.
                let at = 512u + pixel / 2u;
                let marks = camera.masks[at / 4u][at % 4u];
                let stitch = (marks >> (10u + 16u * (pixel % 2u))) & 31u;
                if stitch != 0u { dye = stitch - 1u; }
                break;
            }
            if pattern >= 35u {
                // Two adjacent cloth texels share a stencil word.
                let at = 512u + pixel / 2u;
                let stamps = camera.masks[at / 4u][at % 4u];
                let bit = 16u * (pixel % 2u) + pattern - 35u;
                if (stamps & (1u << bit)) != 0u { dye = layer & 15u; }
            } else if (mask & (1u << (pattern - 1u))) != 0u { dye = layer & 15u; }
        }
        origin = finish_origin(2537u - 1929u + strip * 16u + dye);
    } else if ocean(tile) {
        // Five ten-frame strips. Both halves share the same tide clock.
        let frame = select(0u, u32(round(tick)) / 4u % 10u, tile < 2683u);
        origin = finish_origin(tile - 1929u + frame);
    } else if tile == 2314u {
        // Magma cycles slowly with interpolated cracks. Soul fire snaps each two ticks.
        let frame = tick * 0.4;
        let slot = tile - 1929u;
        origin = finish_origin(slot + u32(frame) % 16u);
        next_origin = finish_origin(slot + (u32(frame) + 1u) % 16u);
        fade = fract(frame);
    } else if tile == 153u || tile == 2332u {
        // Stagger the four sides. The sign of a screen derivative can
        // flip with the camera, so identify the side from its position.
        let along_x = abs(normal.x) > 0.5;
        let side = fract(select(s.pos.z, s.pos.x, along_x));
        // The two steeper surfaces cross the center. Keep each on
        // one animation phase as it passes the midpoint.
        let offset = select(0u, 3u, along_x) + select(select(0u, 6u, side > 0.5), 2u, abs(normal.y) > 0.35);
        let phase = select(offset, 0u, (s.tile & MINIATURE) != 0u);
        let frame = (u32(tick * 0.5) + phase) % 12u;
        origin = select(finish_origin(2332u - 1929u + frame),
            vec2<i32>(256 + i32(frame) * 16, 1808), tile == 153u);
    } else if tile == 2393u || tile == 2405u || hearth_flame {
        let phase = select(0u, select(select(0u, 4u, fract(s.pos.z) > 0.5), 8u, abs(normal.x) > 0.5),
            hearth_flame && (s.tile & MINIATURE) == 0u);
        origin = finish_origin(tile - 1929u + (u32(tick * 0.5) + phase) % 12u);
    } else if tile == 2861u || tile == 2877u {
        // Twelve frames at three ticks each, only behind a lit grate.
        origin = finish_origin(tile - 1929u + (u32(round(tick)) / 3u) % 12u);
    } else if tile == 3833u || (tile >= 3859u && tile < 3879u) {
        // A slow sixteen-frame star field and five ripples per charge level.
        let gateway = tile == 3833u;
        if gateway { pos = tile_pos(uv * 2.); }
        let frame = select(tick * 0.25, camera.material_frames.w, gateway);
        let count = select(5u, 16u, gateway);
        origin = finish_origin(tile - 1929u + u32(frame) % count);
        next_origin = finish_origin(tile - 1929u + (u32(frame) + 1u) % count);
        fade = fract(frame);
    } else if tile >= 1929u && tile < 4089u {
        origin = finish_origin(crystal_tile - 1929u);
    } else if tile >= 1897u && tile < 1924u {
        let slot = tile - 1897u;
        origin = vec2<i32>(i32(slot % 16u) * 16, 1600 + i32(slot / 16u) * 16);
    } else if tile >= 1576u && tile < 1625u {
        // Timber and sign boards follow the final pottery row.
        // Virtual y = 3792, in the second 2048px bank (timber::BOARD_TOP).
        let slot = tile - 1576u;
        origin = vec2<i32>(256 + i32(slot % 16u) * 16, 1744 + i32(slot / 16u) * 16);
    } else if tile >= 1696u && tile <= 1706u {
        origin = vec2<i32>(i32(tile - 1696u) * 16, 1296);
    } else if masonry(tile) {
        let index = tile - 499u - select(0u, 3u, tile >= 512u);
        origin = vec2<i32>(i32(index) * 16, 416);
    } else if quarry(tile) {
        let index = tile - 720u;
        // Quarry surfaces follow the six timber and six canopy rows.
        origin = vec2<i32>(i32(index % 16u) * 16, 640 + i32(index / 16u) * 16);
    } else if joinery(tile) {
        // Fittings, bamboo and reflected hatch faces follow the crop and gel row.
        let index = tile - 1024u;
        let y = 800u;
        origin = vec2<i32>(i32(index % 16u) * 16, i32(y + index / 16u * 16u));
    } else if stonecutter(tile) {
        // Two mirrored four-phase saws, four rotated decks and a wood base.
        var index = tile - 511u;
        if tile <= 518u {
            index = (tile - 517u) * 4u + (u32(round(tick)) / 2u) % 4u;
        }
        origin = vec2<i32>(i32(index) * 16, 432);
    }
    var texel = face_sample(origin, pos, area.lod);
    if fade > 0. {
        texel = mix(texel, face_sample(next_origin, pos, area.lod), fade);
    }
    if tile >= 868u && tile <= 870u && (s.tile & MINIATURE) == 0u && dist < 40. {
        // Intersect the view ray with the dense inner part of this
        // slime block. Its edges move behind the bubbles on the skin.
        // Both layers blend on one surface, even on merged column faces.
        let cell = floor(s.pos + normal * 0.01);
        let local = s.pos - (cell + vec3(0.5));
        let view = s.pos - camera.eye.xyz;
        let inv = select(vec3(-1.), vec3(1.), view >= vec3(0.)) / max(abs(view), vec3(0.0001));
        let mid = -local * inv;
        let radius = 0.3125 * abs(inv);
        let a = mid - radius;
        let b = mid + radius;
        let entry = max(max(a.x, a.y), a.z);
        let exit = min(min(b.x, b.y), b.z);
        let depth = (exit - max(entry, 0.)) * dist;
        let core = smoothstep(0., 0.08, depth) * (1. - smoothstep(20., 40., dist));
        let density = 0.38 * core;
        texel = vec4(texel.rgb * (1. - 0.14 * core), mix(texel.a, 1., density));
    }
    if (s.tile & MINIATURE) == 0u && id == 90u {
        // A slower rolling veil behind the ripples. Project directly into
        // the plane so the highlight also crosses the seam between cells.
        let plane = planar(s.pos, normal);
        let veil_uv = vec2(plane.x + plane.y, plane.y - plane.x) * 0.25
            + floor(tick * vec2(0.1, -0.1)) / 16.;
        let behind = face_sample(origin, tile_pos(veil_uv), area.lod);
        let swirl = mix(texel.rgb, behind.rgb, 0.36);
        let light = smoothstep(0.23, 0.62, behind.r) * 0.22;
        return vec4(swirl * (1.08 + light), (0.72 + light) * texel.a);
    }
    if (s.tile & MINIATURE) == 0u && (id == 119u || tile == 3833u) {
        // A layer attached to the opening and two more at different
        // depths. Sample rays in 3D so the far stars stay continuous
        // around a gateway corner while the viewer walks past.
        let view = s.pos - camera.eye.xyz;
        let ray = view / max(length(view), 0.001);
        let far = hash(floor(ray * 34.));
        let near = hash(floor(ray * 18. + fract(s.pos * 0.125) * 64.));
        let glint = smoothstep(0.989, 1., far) * 0.40 + smoothstep(0.975, 1., near) * 0.19;
        let scale = select(16., 32., tile == 3833u);
        let density = 0.16 + 0.84 * hash(floor(s.pos * scale + normal * 0.01));
        let stars = texel.rgb * density + vec3(0.53, 0.83, 1.) * glint * (1. - smoothstep(8., 32., dist));
        return vec4(stars, 1.);
    }
    // Fill gaps with the material color in distant foliage. Subpixel
    // alpha testing there produces a distracting shimmer while walking.
    let variant_plant = (tile >= 384u && tile < 388u) || (tile >= 704u && tile < 713u)
        || (tile >= 1798u && tile < 1817u)
        || (tile >= 1826u && tile < 1852u)
        || (tile >= 2121u && tile < 2185u)
        // Sulfur and dripstone tips, joined sections and portable silhouettes.
        || (tile >= 2444u && tile <= 2464u)
        || (tile >= 2483u && tile <= 2493u)
        || (tile >= 3889u && tile <= 3916u)
        || (tile >= 2505u && tile < 2509u)
        || (tile >= 3017u && tile <= 3021u) || tile == 3031u || tile == 3032u || tile == 3341u || ancient_plant(tile) || tile == 3637u; // frogspawn membrane
    // Tinted columns and the first-person hand blend over the scene.
    // Loose items and remote hands draw before terrain, so only draw
    // the painted frame and glints there, like clear glass.
    let dyed_glass = (id == 20u || id == 102u) && (s.tile & VARIANT_TINT) != 0u;
    let smoked = tile >= 2305u && tile < 2308u;
    // Glass on a moving miniature has no translucent pass. Retain
    // the rim and glints, with true openings onto the inset lamp.
    let beacon_glass = tile == 3769u;
    if beacon_glass && !blend && texel.a < 0.5 {
        discard;
    }
    let ice = id == 79u || (tile >= 3881u && tile < 3889u);
    if smoked && !blend && texel.a < 0.5 {
        discard;
    }
    let stained = blend && dyed_glass;
    let opacity = select(select(1., (87. + 138. * texel.a) / 255., stained), texel.a, blend && (gel || smoked || beacon_glass || ice));
    let iron_cutout = tile >= 2601u && tile < 2613u;
    let copper_cutout = tile >= 1512u && tile < 1568u;
    let lush_cutout = lush(tile) && ((tile != 914u && tile != 915u) || dist < 32.);
    // Transparent sherd strokes sit over the intact or fractured clay body.
    let sherd = (tile >= 3329u && tile < 3337u) || (tile >= 4073u && tile < 4089u);
    if (sherd || tile == 3775u || tile == 3776u) && texel.a < 0.5 {
        discard;
    }
    if !stained && texel.a < 0.5 && (indicator(tile) || tile == 3754u || tile == 3755u || relic(tile) || ocean(tile) || reef(tile) || iron_cutout || copper_cutout || lush_cutout || has_cutout(id) || joinery(tile) || variant_plant || tile == 2332u || hearth_flame || crystal || shoots || banner_cloth(tile) || tile == 1347u || (tile >= 672u && tile < 675u) || (id == 18u && dist < 32.)) {
        discard;
    }

    // Preserve the shaded clusters and sunlit flecks in tinted leaves.
    // Keep the same ramp in textures::variants::tint for inventory icons.
    let luma = dot(texel.rgb, vec3(0.30, 0.59, 0.11));
    let foliage = 0.42 + 0.4 * luma + clamp(2.7 * luma - 0.62, 0., 0.68);
    let plank = 0.49 + 0.4 * luma + clamp(1.7 * luma - 0.56, 0., 0.43);
    let fleece = 0.35 + 0.54 * luma + clamp(1.38 * luma - 0.68, 0., 0.65);
    let tone = select(0.55 + 0.85 * luma, fleece, id == 35u);
    let tint = select(select(tone, plank, id == 5u), foliage, id == 18u);
    let chips = select(0., clamp(0.56 * (luma - 0.545), 0., 0.112), tile == 2u);
    let glint = select(chips, clamp(2. * (luma - 0.72), 0., 0.36), dyed_glass);
    let color = select(
        texel.rgb * face,
        mix(s.color * tint, vec3<f32>(face), glint),
        (s.tile & VARIANT_TINT) != 0u,
    );
    // The column tint stores motion data for this fabric. Keep the
    // dyed texel at distance instead of fading to the encoded direction.
    if banner_cloth(tile) {
        return vec4(color, 1.);
    }
    let weight = select(texel.a, 1., gel || smoked || beacon_glass || ice);
    var result = mix(base, color * (1. + mottling), weight * (1. - smoothstep(36., 95., dist)));
    if tile == 25u && (s.tile & MINIATURE) == 0u {
        // At a shallow edge, break the tips of the moving ripples
        // into bright flecks. Leave the dark body of the water alone.
        let rim = 1. - smoothstep(0.02, 0.42, fract(s.pos.y - 0.001));
        result += vec3(0.19, 0.22, 0.20) * rim * smoothstep(0.32, 0.55, luma) *
            (1. - smoothstep(8., 28., dist));
    }
    if hearth_flame || tile == 2393u || tile == 2405u || tile == 153u || tile == 2332u {
        result = max(result, texel.rgb * 0.95);
    }
    if ice_crystal && luma > 0.58 {
        // The pale ridges catch a slow travelling reflection.
        result *= 1. + 0.1 * sin(tick * 0.15 + uv.y * 6.283185);
    }
    if tile >= 2633u && tile < 2683u {
        // Thin blades transmit light on either side of the crossed
        // planes. Let the water and local light shade them once.
        result = mix(base, texel.rgb, 1. - smoothstep(36., 95., dist));
    }
    if tile == 2689u {
        // Only a submerged pickle has a luminous siphon.
        result = texel.rgb;
    }
    if tile == 2271u {
        // The lit wick remains warm in a dark room, even between light updates.
        let shimmer = hash(vec3(floor(s.pos.xz * 16.), floor(tick / 2.)));
        result = max(result, texel.rgb * (0.88 + 0.12 * shimmer));
    }
    if (tile == 151u || tile == 1511u || tile == 2080u) && (s.tile & MINIATURE) == 0u {
        let phase = hash(vec3(floor(s.pos.xz), floor(tick / 2.)));
        result *= 0.94 + 0.10 * phase;
    }
    // Only the live redstone crown pulses. Keep its stem and collar steady.
    if tile == 2627u && (s.tile & MINIATURE) == 0u {
        result *= 1. + 0.085 * sin(tick * 0.36);
    }
    if tile == 186u && texel.r - texel.b > 0.35 {
        let coal = hash(vec3(floor(fract(uv) * 16.), floor(tick / 4.)));
        result *= 0.95 + coal * 0.36;
    }
    return vec4(result, opacity);
}

fn skin_color(s: Surface, layer: i32) -> vec3<f32> {
    let uv = s.color.xy;
    let pixel = textureLoad(skins, vec2<i32>(floor(uv)), layer, 0);
    // Only clothing and hat layers can be cut out, even for a remote skin.
    let opaque = (uv.y < 16. && uv.x < 32.)
        || (uv.y >= 16. && uv.y < 32. && uv.x < 56.)
        || (uv.y >= 48. && uv.x >= 16. && uv.x < 48.);
    if !opaque && pixel.a < 0.5 {
        discard;
    }
    return pixel.rgb * s.color.z;
}

fn selection_color(base: vec3<f32>, inside: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    var result = base;
    let stage = u32(ceil(camera.realm.w * 10.));
    if stage > 0u {
        var uv = fract(inside.xy);
        if abs(normal.y) > 0.5 {
            uv = fract(inside.xz);
        } else if abs(normal.x) > 0.5 {
            uv = fract(inside.zy);
        }
        // Original fracture map. Each nibble is the first of ten damage
        // stages at which that texel appears. Zero stays intact.
        // Both dynamic lookups need the same addressable table. With a let,
        // Naga 24 emits an undefined SPIR-V store target on Vulkan.
        var rows = array<vec2<u32>, 16>(
            vec2(0x00008000u, 0x000a0000u),
            vec2(0x90000700u, 0x00090000u),
            vec2(0x08900070u, 0x00700000u),
            vec2(0x00770006u, 0x0680000au),
            vec2(0x00006505u, 0x50000090u),
            vec2(0x09000043u, 0x50000750u),
            vec2(0x00890002u, 0x10044500u),
            vec2(0x00076501u, 0x23400067u),
            vec2(0x00a00032u, 0x10000000u),
            vec2(0x09000400u, 0x23000090u),
            vec2(0x80056000u, 0x04507800u),
            vec2(0x00705000u, 0x00556000u),
            vec2(0x08006000u, 0x06700700u),
            vec2(0x90007000u, 0x70060070u),
            vec2(0x00090808u, 0x00007080u),
            vec2(0x00000090u, 0x0000a000u),
        );
        let pixel = vec2<u32>(floor(uv * 16.));
        let word = rows[pixel.y][pixel.x / 8u];
        let age = (word >> (4u * (7u - pixel.x % 8u))) & 15u;
        // Fresh fissures deepen as the block gives way. A thin lip of
        // lighter material alongside the split preserves the surface grain.
        if age > 0u && age <= stage {
            let depth = min(1., f32(stage - age) * 0.32);
            result *= mix(0.53, 0.22, depth);
        } else if pixel.y > 0u {
            let below = rows[pixel.y - 1u][pixel.x / 8u];
            let edge = (below >> (4u * (7u - pixel.x % 8u))) & 15u;
            if edge > 0u && edge <= stage {
                result *= 1.14;
            }
        }
    }
    return result;
}

// Start with an edge parallel to X and rotate it onto Y or Z. Static
// swizzles also work on DirectX FXC, which rejects indexed vector writes.
fn edge_corner(axis: u32, corner: vec3<f32>) -> vec3<f32> {
    if axis == 1u { return corner.zxy; }
    if axis == 2u { return corner.yzx; }
    return corner;
}

// Only signs have local XZ bounds. Rotate around the center
// of the cell with the same right vector as the writing surface.
fn outline_point(p: vec3<f32>) -> vec3<f32> {
    if camera.box_min.w < 1. || camera.box_max.w < 1. {
        let normal = vec2(camera.box_min.w, camera.box_max.w);
        let right = vec2(normal.y, -normal.x);
        let xz = camera.selection.xz + 0.5 + right * p.x + normal * p.z;
        return vec3(xz.x, p.y, xz.y);
    }
    return p;
}

// Depth-tested strips. Offset after projection so the line keeps
// its width at arm's length and across the room, including around cutouts.
@vertex
fn outline_vertex(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
    let edge = vertex / 6u;
    let axis = (edge % 12u) / 4u;
    let sides = vec2(f32(edge & 1u), f32((edge >> 1u) & 1u));
    var start = edge_corner(axis, vec3(0., sides));
    var finish = edge_corner(axis, vec3(1., sides));
    if camera.box_min.w > 1. {
        // Stair masks contain 18 half-length edges per axis. Each bit
        // represents one segment after coplanar seams have been removed.
        let direction = edge / 18u;
        let slot = edge % 18u;
        let masks = vec3<u32>(u32(camera.selection.w), u32(camera.box_min.w), u32(camera.box_max.w));
        if (masks[direction] & (1u << slot)) == 0u {
            return vec4(0., 0., -1., 1.);
        }
        let point = vec3(f32(slot / 9u), f32(slot % 3u), f32((slot / 3u) % 3u));
        start = edge_corner(direction, point * 0.5);
        finish = edge_corner(direction, (point + vec3(1., 0., 0.)) * 0.5);
    }
    var low = camera.box_min.xyz;
    var high = camera.box_max.xyz;
    if edge >= 12u && camera.box_min.w <= 1. {
        // Only bracket signs draw a second box. The beam spans the cell
        // and is four sixteenths deep, independent of the writing surface.
        low = vec3(-0.5, high.y, -0.125);
        high = vec3(0.5, camera.selection.y + 1., 0.125);
    }
    low -= 0.002;
    high += 0.002;
    var a = project_world(outline_point(mix(low, high, start)));
    var b = project_world(outline_point(mix(low, high, finish)));
    // Clip segments that straddle the eye before taking the perspective divide.
    if a.w < 0.05 && b.w < 0.05 {
        return vec4(0., 0., -1., 1.);
    }
    if a.w < 0.05 {
        a = mix(a, b, (0.05 - a.w) / (b.w - a.w));
    } else if b.w < 0.05 {
        b = mix(b, a, (0.05 - b.w) / (a.w - b.w));
    }
    let rows = transpose(camera.view_proj);
    let aspect = vec2(length(rows[1].xyz) / length(rows[0].xyz), 1.);
    let dir = (b.xy / b.w - a.xy / a.w) * aspect;
    let tangent = dir / max(0.00001, length(dir));
    let k = vertex % 6u;
    let end = k == 1u || k == 2u || k == 4u;
    let side = select(-1., 1., k == 2u || k >= 4u);
    let p = select(a, b, end);
    let offset = select(-tangent, tangent, end) + side * vec2(-tangent.y, tangent.x);
    return vec4(p.xy + offset * 0.0026 * p.w / aspect, p.zw);
}

@fragment
fn outline_fragment() -> @location(0) vec4<f32> {
    return vec4(0.025, 0.02, 0.035, 0.56);
}

fn night_vision() -> bool {
    return (u32(camera.range_data.w) & 2u) != 0u;
}

// Preserve highlights, material hues and the difference between
// light levels. Night Vision illuminates the view without changing time.
fn vision(level:f32)->f32 {
    return select(level, 0.76 + 0.24 * level, night_vision());
}

fn fluid_haze() -> vec3<f32> {
    let water = vec3(0.025, 0.22, 0.32) * (0.25 + vision(camera.eye.w) * 0.75);
    return select(water, vec3(0.86, 0.21, 0.035), camera.range_data.z > 1.5);
}

fn veil(dist: f32) -> f32 {
    if camera.obscurity.z <= 0. { return 1.; }
    let falloff = smoothstep(camera.obscurity.x, camera.obscurity.y, dist);
    return 1. - camera.obscurity.z * falloff;
}

fn illuminate(s: Surface, base: vec3<f32>, view: vec3<f32>, dist: f32) -> vec4<f32> {
    let color = world_light(s, base, view, dist);
    return vec4(color.rgb * veil(dist), color.a);
}

fn world_light(s: Surface, base: vec3<f32>, view: vec3<f32>, dist: f32) -> vec4<f32> {
    if camera.range_data.z > 0.5 {
        let lava = camera.range_data.z > 1.5;
        let tint = select(vec3(0.45, 0.83, 0.98), vec3(1., 0.54, 0.24), lava);
        let light = max(f32(s.light & 15u), f32(s.light >> 4u) * camera.eye.w) / 15.;
        // Water vision reaches 60% at five seconds and 100% at thirty.
        // Keep haze independent of terrain lighting and the lava curve.
        let adaptation = camera.obscurity.w;
        let floor_light = mix(0.17, 0.38, adaptation);
        let brightness = select(mix(floor_light, 1., light), 1., lava || s.light > 255u);
        let water_range = min(camera.range_data.x, 96. * max(0.25, adaptation));
        let transmission = select(1. - smoothstep(0., water_range, dist), exp2(-dist * 1.6), lava);
        return vec4(mix(fluid_haze(), base * tint * vision(brightness), transmission), 1.);
    }
    if camera.realm.x > 0.5 {
        let nether = camera.realm.x < 1.5;
        let fog = select(vec3(0.085, 0.06, 0.12), vec3(0.29, 0.085, 0.05), nether);
        let glow = select(select(f32(s.light & 15u) / 15., 0.7, s.light > 255u), 1., s.light == 512u);
        let ambient = select(0.56, 0.34, nether);
        let mist = smoothstep(20., select(100., 62., nether), dist) * 0.95;
        let fog_lit = select(vec3(0.71, 0.56, 0.83), vec3(0.91, 0.21, 0.10), nether);
        return vec4(mix(base * vision(mix(ambient, 1., glow)), select(fog, fog_lit, night_vision()), mist), 1.);
    }

    let glow = camera.light.w * clamp(1. - distance(s.pos, camera.light.xyz) / 12., 0., 1.);
    let daylight = camera.eye.w * pow(f32(s.light >> 4u) / 15., 1.65);
    let lamplight = pow(f32(s.light & 15u) / 15., 1.4);
    let warm = vec3(1., 0.855, 0.665);
    let brightness = 0.045 + 0.955 * max(vec3(daylight), warm * lamplight);
    let ambient = select(brightness, max(vec3(camera.eye.w), warm * glow), s.light > 255u);
    let bright = select(ambient, 0.76 + ambient * 0.24, night_vision());
    let lit = base * select(bright, vec3(1.), s.light == 512u);
    // View distance controls streamed columns. A tall overworld still has
    // terrain directly below a high player even at a short draw radius.
    var fog_distance = dist;
    if (u32(camera.range_data.w) & 4u) != 0u {
        fog_distance = length(vec3(view.x, view.y * 0.125, view.z));
    }
    let mist = smoothstep(0.49 * camera.range_data.x, 1.04 * camera.range_data.x, fog_distance);
    return vec4(mix(lit, camera.eye.w * horizon(normalize(view)), mist * 0.97), 1.);
}

// A separate fixed-FOV projection keeps the wrist steady as the world FOV
// changes. Reserve the front of the depth range for the handheld model so
// its own surfaces occlude each other even against a very close wall.
@vertex
fn hand(@builtin(vertex_index) vertex: u32, @location(0) pos: vec3<f32>,
        @location(1) color: vec3<f32>, @location(2) tile: u32) -> Surface {
    var out = moving_surface(vertex, pos, color, tile);
    let rows = transpose(camera.view_proj);
    let inv_aspect = length(rows[0].xyz) / length(rows[1].xyz);
    let depth = -pos.z;
    out.clip = vec4(pos.xy * vec2(inv_aspect, 1.) * 1.6, depth * 0.02 - 0.06, depth);
    return out;
}

@fragment
fn hand_material(s: Surface) -> @location(0) vec4<f32> {
    let normal = normalize(cross(dpdx(s.pos), dpdy(s.pos)));
    let tile = s.tile & TILE_MASK;
    var base = s.color;
    var alpha = 1.;
    if has_block_texture(tile) {
        let painted = block_color(s, normal, base, 0., 0., true, Footprint(0., vec2(0.)));
        base = painted.rgb;
        alpha = painted.a;
    } else if tile == 480u {
        let pixel = textureLoad(items, vec2<i32>(floor(s.color.xy)), 0);
        if pixel.a < 0.5 { discard; }
        base = pixel.rgb;
        if s.color.z > 1.5 { return vec4(base, 1.); }
    } else if tile == 400u {
        base = skin_color(s, 0);
    }
    // The item is in camera space. Use light at the player's eyes, with a
    // soft floor for legibility in deep caves.
    let sky = select(f32(s.light >> 4u) / 15., 1., s.light > 255u);
    let torch = select(f32(s.light & 15u) / 15., 0., s.light > 255u);
    let day = select(0.22 + 0.78 * camera.eye.w * pow(sky, 1.45), 0.64, camera.realm.x > 0.5);
    let ambient = max(vec3(day), vec3(1., 0.87, 0.7) * pow(torch, 1.25));
    let shade = 0.74 + 0.26 * max(0., dot(-normal, normalize(vec3(-0.25, 0.55, 0.8))));
    let bright = select(ambient, 0.76 + ambient * 0.24, night_vision());
    return vec4(base * shade * bright, alpha);
}

// The glow depth mask and the color pass agree on cutout coverage.
@fragment
fn glow_creature_material(s: Surface) -> @location(0) vec4<f32> {
    if (s.tile & 1u) != 0u && textureLoad(coats, vec2<i32>(floor(s.face_uv)), 0).a == 0. {
        discard;
    }
    return vec4(1., 0.985, 0.91, s.ambient);
}

fn creature_ink(s: Surface) -> vec4f {
    if (s.tile & 1u) == 0u { return vec4f(1.); }
    return textureLoad(coats, vec2<i32>(floor(s.face_uv)), 0);
}

@fragment
fn creature_cutout_material(s: Surface) -> @location(0) vec4f {
    let ink = creature_ink(s);
    if ink.a == 0. { discard; }
    return shade_creature(s, ink);
}

// A membrane retains pixel cutouts and animated lighting. Its opacity
// belongs to the geometry so a repaint never changes the draw order.
@fragment
fn creature_translucent_material(s: Surface) -> @location(0) vec4f {
    let ink = creature_ink(s);
    if ink.a == 0. { discard; }
    let surface = shade_creature(s, ink);
    return vec4f(surface.rgb, 0.46 * surface.a);
}

@fragment
fn creature_material(s: Surface) -> @location(0) vec4f {
    return shade_creature(s, creature_ink(s));
}

fn shade_creature(s: Surface, ink: vec4f) -> vec4f {
    let view = s.pos - camera.eye.xyz;
    let dist = length(view);
    let uv = floor(s.face_uv);
    var color = s.color;
    var luminous = false;
    if (s.tile & 1u) != 0u {
        let operation = u32(round(ink.a * 255.));
        luminous = (operation & 4u) != 0u;
        let shade = select(0.84, 1., (s.tile & 4u) != 0u);
        let shell = (s.tile & 16u) != 0u;
        if s.layers.x >= 256u {
            let dye = textureLoad(coats, vec2<i32>(i32(s.layers.x & 15u), 0), 0).rgb;
            color = min(vec3(1.), dye * color.r) * color.g;
        }
        if (operation & 2u) == 0u {
            color = ink.rgb * shade;
        } else if shell {
            let slot = s.layers.x;
            let cell = vec2<i32>(i32(slot & 15u),i32(slot >> 4u));
            let origin = finish_origin(3433u - 1929u) + cell * 16;
            color = ink.rgb * shade * textureLoad(atlas, origin + vec2<i32>(floor(s.color.rg * 16.)), 0).rgb;
        } else {
            color *= ink.rgb;
        }
        if !shell && s.layers.x == 1u { color *= vec3(0.17, 0.22, 0.24); }
    }
    if s.layers.y != 0u {
        // Same RGBA8 lanes as pack4x8unorm above. On M2 Pro Metal, these
        // shifts also cost less when no visible actor has an effect.
        let bytes = (vec4u(s.layers.y) >> vec4u(0u, 8u, 16u, 24u)) & vec4u(255u);
        let effect = vec4f(bytes) / 255.;
        color = mix(color, effect.rgb, effect.a);
    }
    // Preserve the artist's palette on painted faces. Only bare geometry
    // needs procedural grain, which fades below a pixel at distance.
    if (s.tile & 1u) == 0u {
        let cluster = hash(vec3(floor(uv / 2.), 3.)) - 0.5;
        let fleck = hash(vec3(uv, 1.)) - 0.5;
        color *= 1. + (0.09 * cluster + 0.08 * fleck) * (1. - smoothstep(8., 26., dist));
    }
    color *= s.ambient;
    // Apply the hurt overlay to the painted surface before world lighting.
    // Keep the creature's shading, including during a Creeper warning.
    let hurt = (s.tile & 512u) != 0u;
    let warning = (s.tile & 8u) != 0u && !hurt;
    if hurt {
        color = mix(color, vec3(1., 0., 0.), 77. / 255.);
    } else if warning {
        color = mix(color, vec3(1.), 0.82);
    }
    var lit = s;
    if luminous || (s.tile & 2u) != 0u || warning {
        lit.light = 512u;
    }
    return illuminate(lit, color, view, dist);
}

@fragment
fn material(s: Surface, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let dx = dpdx(s.pos);
    let dy = dpdy(s.pos);
    let normal = normalize(cross(dx, dy));
    let inside = s.pos + normal * 0.001;
    let view = s.pos - camera.eye.xyz;
    let dist = length(view);
    let fine = floor(inside * 8.);
    let noise = (hash(fine) - 0.5) * 0.052 * (1. - smoothstep(18., 48., dist));
    let mottling = (hash(floor(inside)) - 0.5) * 0.038;
    var base = s.color * (1. + noise + mottling);

    // Grass overhang follows the voxel top. Bark varies in vertical strips.
    let tile = s.tile & TILE_MASK;
    let block_id = tile / 3u;
    // Free surfaces have a single winding. Only show the underside to
    // submerged viewers. Glass in the same pass still shades just once.
    if !front && !(camera.range_data.z == 1. && (block_id == 8u || block_id == 9u)) {
        discard;
    }
    if abs(normal.y) < 0.1 && block_id == 2u {
        let rim = 0.8 + 0.12 * hash(vec3(fine.x, 0., fine.z));
        if fract(inside.y) > rim {
            base = vec3(0.37, 0.50, 0.22) * (1. + noise);
        }
    }
    if block_id == 17u && abs(normal.y) < 0.1 {
        base *= 0.82 + 0.30 * hash(vec3(fine.x, floor(fine.y / 5.), fine.z));
    }

    // Decide which paint receives ambient shading before applying
    // world light and fog once to the resulting color.
    var surface_light = s;
    var alpha = 1.;
    let textured = has_block_texture(tile);
    if (tile == 510u || tile == 511u) && s.layers.x == DRAGON_SCALE {
        let ink = textureLoad(coats, vec2<i32>(floor(s.face_uv)), 0);
        if ink.a == 0. { discard; }
        if (u32(round(ink.a * 255.)) & 4u) != 0u { surface_light.light = 512u; }
        base = ink.rgb * s.color;
        if s.layers.y != 0u { base = mix(base, vec3(1., 0., 0.), 77. / 255.); }
        surface_light.ambient = 1.;
    } else if textured {
        let painted = block_color(s, normal, base, mottling, dist, (s.tile & MINIATURE) == 0u, footprint(dx, dy, normal, s.tile));
        base = painted.rgb;
        alpha = painted.a;
    } else if tile == 480u && (s.tile & MINIATURE) != 0u {
        // Billboards carry an absolute mask address and a packed tint.
        // Cut out the center of bubbles and gaps between flying pixels.
        let particle = textureLoad(items, vec2<i32>(floor(s.face_uv)), 0);
        if particle.a < 0.5 { discard; }
        base = s.color * particle.rgb;
        surface_light.light = 512u;
        surface_light.ambient = 1.;
    } else if tile == 480u {
        // Page UVs count from the last corner. Other sprites use
        // absolute addresses, with z=2 reserved for luminous panels.
        let uv = vec2<i32>(floor(s.color.xy));
        let offset = select(vec2<i32>(0), vec2<i32>(textureDimensions(items)), s.color.z < 0.5);
        let pixel = textureLoad(items, uv + offset, 0);
        if pixel.a < 0.5 {
            discard;
        }
        base = pixel.rgb;
        if s.color.z > 1.5 {
            surface_light.light = 512u;
            surface_light.ambient = 1.;
        }
    } else if tile >= 400u && tile < 434u {
        base = skin_color(s, i32(tile - 400u));
    }

    if (s.tile & MINIATURE) == 0u && (textured || tile == 509u)
        && camera.realm.w > 0. && camera.selection.w > 0. && all(floor(inside) == camera.selection.xyz) {
        base = selection_color(base, inside, normal);
    }
    // Only the flame above a wick glows. Wax, cake and neighboring
    // surfaces still use the cluster's real light level, even at night.
    // Preserve fog and water tint for the siphon and lichen flecks too.
    if indicator(tile) || tile == 2271u || tile == 2689u || (tile == 2683u && base.r > 0.85 * base.g) {
        surface_light.light = 512u;
        surface_light.ambient = 1.;
        alpha = 1.;
    }
    // Coals and tongues emit their own light. The surrounding timber and
    // ground still sample the ordinary level 15 or soul level 10 field.
    if tile == 2417u || tile == 2429u || tile == 2393u || tile == 2405u || tile == 153u || tile == 2332u {
        surface_light.light = 512u;
    }
    if tile == 3770u || tile == 3775u || tile == 3776u {
        surface_light.light = 512u;
    }
    // Keep the fire and the glass luminous without washing out the
    // metalwork on a soul lantern. A chain raises the pane one texel.
    if tile == 151u || tile == 1511u || tile == 2080u || tile == 2627u
        || tile == 2082u || tile == 2083u {
        surface_light.light = 512u;
    }
    let suspended = tile >= 2097u && tile < 2103u;
    if suspended || tile == 2073u || tile == 2076u
        || (tile >= 2085u && tile <= 2094u && (tile - 2085u) % 3u == 0u) {
        let p = tile_pos(planar(s.pos, normal)) + vec2<i32>(0, select(0, 1, suspended));
        if p.x >= 6 && p.x <= 9 && p.y >= 10 && p.y <= 14 {
            surface_light.light = 512u;
        }
    }
    // The lens retains a little internal light even when the weathered
    // case casts almost none. The two-texel power stud is independent.
    // Raise only the block-light nibble for these pixels. The sky,
    // surrounding metal and world light field are unchanged.
    if tile >= 2025u && tile < 2057u && s.light <= 255u {
        let slot = tile - 2025u;
        let p = tile_pos(planar(s.pos, normal));
        let edge = min(p, vec2<i32>(15) - p);
        if (slot & 2u) != 0u && all(edge >= vec2<i32>(3)) && all(edge < vec2<i32>(7)) {
            let age = (slot / 4u) % 4u;
            surface_light.light = max(s.light, (s.light & 240u) | (15u - age));
        } else if slot >= 16u && all(edge == vec2<i32>(7)) {
            surface_light.light = max(s.light, (s.light & 240u) | 11u);
        }
    }
    // The iris stays bright in the world without lighting the petals,
    // its neighbors or the portrait carried by an explorer.
    if (tile == 3018u || tile == 3020u) && (s.tile & MINIATURE) == 0u && base.r - base.b > 0.3 {
        surface_light.light = 512u;
    }
    // The awake heart pulses inside its bark. The ember does not cast
    // light on nearby blocks and dormant grain stays in shadow.
    if tile >= 3028u && tile <= 3030u && (s.tile & MINIATURE) == 0u
        && base.r - base.b > 0.55 && base.g > 0.20 {
        surface_light.light = 512u;
        base *= 0.85 + 0.15 * sin(camera.realm.y * 24000. * 0.15708);
    }
    // Only the lit lamps glow in darkness. Preserve fog and ambient
    // occlusion on the lattice and on the moving miniature behind it.
    if relic(tile) && tile >= 3149u {
        let slot = tile - 3149u;
        let phase = select((slot % 12u) / 2u, ((slot + 8u) % 16u) / 4u, slot >= 24u);
        let burning = select(phase >= 2u && phase <= 4u, phase > 0u, slot >= 24u);
        if burning && max(base.r, base.g) > 0.66 && (abs(base.r - base.g) > 0.14 || abs(base.r - base.b) > 0.22) {
            surface_light.light = 512u;
            base *= 1.15 + 0.16 * sin(camera.realm.y * 24000. * 0.314159);
        }
    }
    let lit = illuminate(surface_light, base * surface_light.ambient, view, dist);
    // Keep the cyan signal legible in a dark cave. Only the bright
    // tips, rings and lips glow, never the shell or amethyst input.
    if tile == 3349u || tile == 3354u || tile == 3365u || tile == 3369u
        || tile == 3381u || tile == 3385u || tile == 3390u || (tile >= 3397u && tile < 3401u) {
        let strength = smoothstep(0.16, 0.47, base.g - base.r * 0.5) * (1. - smoothstep(12., 36., dist));
        return vec4(max(lit.rgb, base * (0.55 * strength * veil(dist))), lit.a * alpha);
    }
    if block_id == 8u || block_id == 9u {
        let grazing = 1. - clamp(abs(dot(normal, normalize(view))), 0., 1.);
        let opacity = 0.44 + 0.32 * grazing * grazing + 0.23 * smoothstep(12., 60., dist);
        // Thin out the last few texels at a free edge. Sample below the
        // surface so a full-height waterfall still reads as deep water.
        let depth = fract(s.pos.y - 0.001);
        let shallow = select(1., 0.16 + 0.84 * smoothstep(0., 0.22, depth),
            block_id == 8u && tile % 3u == 1u);
        return vec4(lit.rgb, opacity * shallow);
    }
    return vec4(lit.rgb, lit.a * alpha);
}

struct Sky {
    @builtin(position) pos: vec4<f32>,
    @location(0) coord: vec2<f32>,
};

@vertex
fn sky_vertex(@builtin(vertex_index) index: u32) -> Sky {
    let xy = vec2(f32((index << 1u) & 2u), f32(index & 2u)) * 2. - 1.;
    return Sky(vec4(xy, 1., 1.), xy);
}

@fragment
fn sky(s: Sky) -> @location(0) vec4<f32> {
    return vec4(sky_light(s.coord).rgb * (1. - camera.obscurity.z), 1.);
}

fn sky_light(coord: vec2<f32>) -> vec4<f32> {
    let dir = normalize((camera.sky_rays * vec4(coord, 1., 0.)).xyz);
    if camera.range_data.z > 0.5 {
        let surface = smoothstep(0., 0.92, dir.y);
        return vec4(fluid_haze() * (1. + 0.65 * surface), 1.);
    }
    if camera.realm.x > 1.5 {
        let dust = hash(floor(dir * 230.));
        return vec4(vec3(0.065, 0.04, 0.095) + dust * dust * 0.043, 1.);
    }
    if camera.realm.x > 0.5 {
        let color = mix(
            vec3(0.3, 0.09, 0.045),
            vec3(0.16, 0.035, 0.035),
            smoothstep(-0.1, 0.8, dir.y),
        );
        return vec4(color, 1.);
    }

    let theta = camera.realm.y * 6.2831853;
    let sun = normalize(vec3(cos(theta), sin(theta), 0.23));
    let moon = -sun;
    var rgb = horizon(dir);
    rgb += vec3(0.3, 0.21, 0.08) * pow(max(0., dot(dir, sun)), 30.);
    let dusk = (1. - smoothstep(0., 0.32, abs(sun.y))) * max(0., 1. - abs(dir.y) * 3.);
    rgb = mix(rgb, vec3(0.91, 0.43, 0.21), dusk * max(0., dot(dir, sun)) * 0.76);

    let basis = normalize(cross(sun, vec3(0., 0., 1.)));
    let up = cross(basis, sun);
    let disc = vec2(dot(dir, basis), dot(dir, up));
    let extent = max(abs(disc.x), abs(disc.y));
    let night = 1. - smoothstep(-0.25, 0.01, sun.y);
    let grid = floor(dir * 240.);
    let star = hash(grid);
    if dir.y > 0.05 && star > 0.9975 {
        let color = mix(vec3(0.73, 0.90, 1.), vec3(1., 0.93, 0.76), hash(grid.yzx));
        rgb += color * (0.75 + (star - 0.9975) * 410.) * night;
    }
    // Packed between records and signs in the shared sheet. Phase zero
    // is full, four is new. Keep the craters fixed as the terminator moves.
    if extent < 0.044 && dot(dir, sun) > 0.9 && dir.y > 0. {
        let uv = vec2<i32>(clamp(8. + disc * (8. / 0.044), vec2(0.), vec2(15.99)));
        rgb = textureLoad(items, vec2<i32>(112, 688) + uv, 0).rgb;
    }
    if extent < 0.039 && dot(dir, moon) > 0.9 && dir.y > 0. {
        let uv = vec2<i32>(clamp(8. + disc * (8. / 0.039), vec2(0.), vec2(15.99)));
        let texel = vec2<i32>(128 + 16 * i32(camera.realm.z), 688) + uv;
        rgb = textureLoad(items, texel, 0).rgb * min(4.6, 1. / max(0.01, camera.eye.w));
    }
    return vec4(rgb * camera.eye.w, 1.);
}

fn weather_uv(i: u32) -> vec2<f32> {
    return vec2(f32(i == 1u || i == 2u || i == 4u), f32(i == 2u || i >= 4u));
}

struct Cloud {
    @builtin(position) clip: vec4<f32>,
    @location(0) offset: vec3<f32>,
    @location(1) light: f32,
};

@vertex
fn cloud_vertex(@builtin(vertex_index) i: u32, @location(0) face: vec4<f32>) -> Cloud {
    let uv = weather_uv(i);
    let drift = (camera.realm.z + camera.realm.y) * 512.;
    var dp = vec3(16. * uv.x, 0., 12. * uv.y);
    var light = select(0.74, 1., face.w == 1.);
    if face.w == 2. {
        dp = vec3(0., 4. * uv.y, 12. * uv.x);
        light = 0.83;
    } else if face.w == 3. {
        dp = vec3(16. * uv.x, 4. * uv.y, 0.);
        light = 0.91;
    }
    let p = face.xyz + dp - vec3(drift, 0., 0.);
    return Cloud(camera.view_proj * vec4(p, 1.), p - camera.eye.xyz, light);
}

@fragment
fn cloud_material(c: Cloud) -> @location(0) vec4<f32> {
    // Hide grid renewal at the rim. Fade the near face when passing
    // through it, leaving the opposite wall visible from inside.
    let rim = 1. - smoothstep(124., 188., length(c.offset.xz));
    let alpha = 0.63 * rim * smoothstep(0.08, 1.6, length(c.offset));
    return vec4(vec3(0.94, 0.97, 1.) * camera.eye.w * c.light, alpha);
}

struct Particle {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) tint: vec2<f32>,
};

@vertex
fn particle_vertex(@builtin(vertex_index) i: u32, @location(0) center: vec4<f32>,
                   @location(1) size: vec4<f32>) -> Particle {
    let corner = weather_uv(i);
    let right = normalize(camera.sky_rays[0].xyz);
    // A negative radius marks a lightning segment. Keep the same axis
    // for both endpoints, even where a branch changes direction.
    if center.w < 0. {
        let radius = mix(-center.w, size.w, corner.y);
        let p = mix(center.xyz, size.xyz, corner.y) + right * radius * (2. * corner.x - 1.);
        return Particle(project_world(p), vec2(corner.x, -1.), vec2(1.));
    }
    let uv = (corner - 0.5) * size.xy;
    let up = select(normalize(camera.sky_rays[1].xyz), vec3(0., 1., 0.), center.w == 0.);
    let p = center.xyz + right * uv.x + up * uv.y;
    let frame = u32(size.w);
    let origin = vec2<f32>(f32(frame % 32u), f32(frame / 32u)) * 8.;
    let texel = origin + vec2(corner.x, 1. - corner.y) * 7.98 + 0.01;
    return Particle(camera.view_proj * vec4(p, 1.), texel, vec2(0.19 + 0.81*camera.eye.w, size.z));
}

@fragment
fn particle_material(p: Particle) -> @location(0) vec4<f32> {
    if p.uv.y < 0. {
        let x = abs(2. * p.uv.x - 1.);
        let core = 1. - smoothstep(0.13, 0.17, x);
        let rim = 1. - smoothstep(0.33, 0.38, x);
        let color = mix(vec3(0.51, 0.57, 1.), vec3(0.74, 0.84, 1.), rim);
        return vec4(mix(color, vec3(1.), core), 0.43 * (1. - x) + 0.34 * rim + 0.23 * core);
    }
    let pixel = textureLoad(items, vec2<i32>(floor(p.uv)), 0);
    return vec4(pixel.rgb * p.tint.x, pixel.a * p.tint.y);
}

struct Contact {
    @builtin(position) clip: vec4<f32>,
    @location(0) offset: vec2<f32>,
    @location(1) opacity: f32,
};

@vertex
fn contact_vertex(
    @builtin(vertex_index) i: u32,
    @location(0) disc: vec4<f32>,
    @location(1) prior: vec4<f32>,
    @location(2) bounds: vec4<f32>,
) -> Contact {
    let center = mix(prior.xy, disc.xy, camera.range_data.y) + camera.player_offset.xz * prior.w;
    let corner = vec2(f32(i & 1u), f32(i >> 1u)) * 2. - 1.;
    let xz = clamp(center + corner * disc.z, bounds.xy, bounds.zw);
    let p = vec3(xz.x, prior.z, xz.y);
    let fade = 1. - smoothstep(12., 36., distance(camera.eye.xyz, p));
    return Contact(project_world(p), (xz - center) / disc.z, disc.w * fade);
}

@fragment
fn contact_fragment(s: Contact) -> @location(0) vec4<f32> {
    let q = (floor(s.offset * 8.) + 0.5) / 8.;
    let a = 1. - smoothstep(0.06, 1., dot(q, q));
    return vec4(0.029, 0.023, 0.064, s.opacity * a);
}
