// Antares CAD studio shaders (Z-up, shaded panels + crisp contour & grid lines)

struct CameraUniform {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
};

struct ModelUniform {
    model: mat4x4<f32>,
    color: vec4<f32>,
    flags: vec4<f32>, // flags.x = 1.0 if selected
};

@group(0) @binding(0)
var<uniform> camera: CameraUniform;

@group(1) @binding(0)
var<uniform> model_u: ModelUniform;

struct MeshIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct MeshOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) world_pos: vec3<f32>,
};

@vertex
fn vs_mesh(in: MeshIn) -> MeshOut {
    var out: MeshOut;
    let world = model_u.model * vec4<f32>(in.position, 1.0);
    out.clip_pos = camera.view_proj * world;
    out.world_pos = world.xyz;
    // Rigid isometry -> upper 3x3 rotates normals directly
    out.world_normal = normalize((model_u.model * vec4<f32>(in.normal, 0.0)).xyz);
    return out;
}

@fragment
fn fs_mesh(in: MeshOut) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let key_dir = normalize(vec3<f32>(0.45, -0.55, 0.70));
    let fill_dir = normalize(vec3<f32>(-0.6, 0.4, 0.35));

    let key = max(dot(n, key_dir), 0.0) * 0.62;
    let fill = max(dot(n, fill_dir), 0.0) * 0.22;
    let hemi = (n.z * 0.5 + 0.5) * 0.16 + 0.18;

    var base_rgb = model_u.color.rgb * (key + fill + hemi);
    if (model_u.flags.x > 0.5) {
        // Warm Antares orange selection highlight (#f97316)
        base_rgb = mix(base_rgb, vec3<f32>(0.976, 0.451, 0.086), 0.28);
    }
    return vec4<f32>(base_rgb, model_u.color.a);
}

// ==================== LINE PIPELINE (GRID, AXES, CONTOUR EDGES) ====================

struct LineIn {
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
};

struct LineOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_line(in: LineIn) -> LineOut {
    var out: LineOut;
    var clip = camera.view_proj * vec4<f32>(in.position, 1.0);
    // Tiny depth bias toward camera so crisp panel edges never Z-fight with faces
    clip.z = clip.z - 0.00015 * clip.w;
    out.clip_pos = clip;
    out.color = in.color;
    return out;
}

@fragment
fn fs_line(in: LineOut) -> @location(0) vec4<f32> {
    return in.color;
}
