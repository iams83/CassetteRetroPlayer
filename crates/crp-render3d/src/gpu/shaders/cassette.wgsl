struct CameraUniform {
    mvp: mat4x4<f32>,
    model: mat4x4<f32>,
    camera_pos: vec4<f32>,
};

struct MaterialUniform {
    color: vec4<f32>,
    /// x = ks, y = shininess, z = fresnel, w = metallic
    params: vec4<f32>,
    /// x = has_texture (0 or 1), y = is_window_glass (0 or 1)
    flags: vec4<f32>,
};

@group(0) @binding(0) var<uniform> cam: CameraUniform;
@group(1) @binding(0) var<uniform> mat: MaterialUniform;
@group(1) @binding(1) var tex: texture_2d<f32>;
@group(1) @binding(2) var samp: sampler;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_norm: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;
    let wp = cam.model * vec4<f32>(in.pos, 1.0);
    out.world_pos = wp.xyz;
    out.world_norm = normalize((cam.model * vec4<f32>(in.normal, 0.0)).xyz);
    out.clip_pos = cam.mvp * vec4<f32>(in.pos, 1.0);
    out.uv = in.uv;
    return out;
}

@fragment
fn fs_main(in: VsOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    var n = normalize(in.world_norm);
    if (!front_facing) {
        n = -n;
    }

    var base_rgb = mat.color.rgb;
    var alpha = mat.color.a;

    if (mat.flags.x > 0.5) {
        let sampled = textureSample(tex, samp, in.uv);
        if (mat.flags.y > 0.5) {
            // Window glass with opaque printed tick marks overlaid on translucent acrylic
            base_rgb = mix(base_rgb, sampled.rgb, sampled.a);
            alpha = clamp(alpha + sampled.a * (1.0 - alpha), 0.0, 1.0);
        } else {
            base_rgb = sampled.rgb;
            alpha = alpha * sampled.a;
            if (alpha < 0.05) {
                discard;
            }
        }
    }

    let v = normalize(cam.camera_pos.xyz - in.world_pos);
    let ndotv = clamp(dot(n, v), 0.0, 1.0);

    // Studio 3-point lighting matching SoftwareRenderer3D.java
    let l0 = normalize(vec3<f32>(-520.0, 640.0, 1480.0) - in.world_pos);
    let l1 = normalize(vec3<f32>(760.0, -220.0, 1200.0) - in.world_pos);
    let l2 = normalize(vec3<f32>(160.0, 760.0, -480.0) - in.world_pos);

    let l0_col = vec3<f32>(0.80, 0.79, 0.77);
    let l1_col = vec3<f32>(0.24, 0.26, 0.29);
    let l2_col = vec3<f32>(0.28, 0.29, 0.32);

    // Hemisphere ambient (sky / ground)
    let hemi = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
    let amb = mix(vec3<f32>(0.16, 0.16, 0.17), vec3<f32>(0.28, 0.285, 0.30), hemi);

    let diff =
        max(dot(n, l0), 0.0) * l0_col +
        max(dot(n, l1), 0.0) * l1_col +
        max(dot(n, l2), 0.0) * l2_col;

    let ks = mat.params.x;
    let shin = mat.params.y;
    let fresnel_k = mat.params.z;
    let metallic = mat.params.w;

    let h0 = normalize(l0 + v);
    let h1 = normalize(l1 + v);
    let spec0 = pow(max(dot(n, h0), 0.0), shin) * l0_col;
    let spec1 = pow(max(dot(n, h1), 0.0), shin) * l1_col;
    let spec_tint = mix(vec3<f32>(1.0, 1.0, 1.0), base_rgb, metallic);
    let spec = (spec0 + spec1) * ks * spec_tint;

    let fres = pow(1.0 - ndotv, 3.0) * fresnel_k;
    let rim = vec3<f32>(0.90, 0.94, 1.0) * fres;

    let lit = base_rgb * (amb + diff) + spec + rim;
    let final_alpha = clamp(alpha + fres * 0.55, 0.0, 1.0);
    return vec4<f32>(clamp(lit, vec3<f32>(0.0), vec3<f32>(1.0)), final_alpha);
}
