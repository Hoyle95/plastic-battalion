struct Bone
{
    float4 turn;
    float3 shift;
    float size;
};

struct Globals
{
    Bone* bones;
    float4* poses;
    float* haze;
    uint2 haze_size;
    float4x4 view_projection;
    float4x4 sun_projection;
    float3 eye;
    float near;
    float3 right;
    float time;
    float3 up;
    float drift;
    float3 forward;
    float pad_forward;
    float3 sun_direction;
    float sun_texel;
    float3 sun_color;
    float sun_range;
    float2 resolution;
    float2 half_resolution;
    float4 irradiance[9];
    float4 tints[4];
    float tick_blend;
    uint unit_count;
    uint prop_count;
    float side_slope;
    float up_slope;
    float shadow_reach;
    float2 marker;
    float marker_age;
    float marker_kind;
    uint quality;
    float shadow_part;
    float chosen[256];
};

struct Vertex
{
    uint words[5];
};

struct Instance
{
    float3 position;
    float scale;
    float4 rotation;
    float3 tint;
    uint kind;
};

struct Unit
{
    float2 from;
    float2 to;
    uint facing_from;
    uint facing_to;
    uint stride;
    uint info;
    uint mood;
    uint lift;
};

struct Draw
{
    uint index_count;
    uint instance_count;
    uint first_index;
    int vertex_offset;
    uint first_instance;
};

struct Quad
{
    float2 low;
    float2 size;
    float4 data;
    uint2 back;
    uint edge;
    uint kind;
    uint2 clip;
};

struct Spark
{
    float3 a;
    float width;
    float3 b;
    float strength;
    float3 color;
    float spare;
};

struct Push
{
    Globals* globals;
    Vertex* vertices;
    Instance* instances;
    uint* list;
    float3 center;
    float extent;
    uint source;
    uint target;
    float2 size;
};

[[vk::push_constant]] Push push;

[[vk::binding(0, 0)]] Texture2D textures[32];
[[vk::binding(1, 0)]] TextureCube cubes[1];
[[vk::binding(2, 0)]] RWTexture2D<float4> images[32];
[[vk::binding(3, 0)]] SamplerState linear_clamp;
[[vk::binding(4, 0)]] SamplerState linear_repeat;
[[vk::binding(5, 0)]] SamplerComparisonState shadow_compare;
[[vk::binding(6, 0)]] SamplerState point_clamp;

static const uint WOOD_COLOR = 0;
static const uint WOOD_NORMAL = 1;
static const uint SHADOW = 2;
static const uint DEPTH = 3;
static const uint AO_RAW = 4;
static const uint AO = 5;
static const uint HDR = 6;
static const uint HALF = 7;
static const uint BLOOM = 9;
static const uint BLOOM_LEVELS = 5;
static const uint FONT = 14;
static const uint PICTURES = 15;
static const uint ROOM = 18;
static const uint SMOKE_RAW = 19;
static const uint SMOKE = 20;
static const float3 SOOT = float3(0.0025, 0.0025, 0.003);

static const float PI = 3.14159265;

uint pick(uint index)
{
    return push.source != 0 ? push.list[index] : index;
}

float3 rotate(float4 q, float3 v)
{
    float3 t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

float snorm16(uint v)
{
    return float(int(v << 16) >> 16) / 32767.0;
}

float3 vertex_local(Vertex v)
{
    float3 q = float3(snorm16(v.words[0]), snorm16(v.words[0] >> 16), snorm16(v.words[1]));
    return q * push.extent + push.center;
}

float3 vertex_normal(Vertex v)
{
    float2 e = float2(snorm16(v.words[2]), snorm16(v.words[2] >> 16));
    float3 n = float3(e.x, 1.0 - abs(e.x) - abs(e.y), e.y);
    float t = max(-n.y, 0.0);
    n.x += n.x >= 0.0 ? -t : t;
    n.z += n.z >= 0.0 ? -t : t;
    return normalize(n);
}

float4 unorm8(uint v)
{
    return float4(v & 255, v >> 8 & 255, v >> 16 & 255, v >> 24) / 255.0;
}

[[vk::constant_id(0)]] const uint FAMILY = 0;
static const uint TABLE = 1;
static const uint PROP = 2;
static const uint SOLDIER = 3;
static const uint GEAR = 4;

static const uint POSED = 32;
static const uint BONES = 10;

bool posed(Instance i)
{
    return FAMILY == SOLDIER;
}

float3 pull(uint index, Vertex v, float3 p, bool way)
{
    uint word = v.words[4];
    Bone* bones = push.globals.bones;
    uint own = (index - push.globals.prop_count) * BONES;
    Bone a = bones[own + (word >> 8 & 15)];
    Bone b = bones[own + (word >> 12 & 15)];
    float share = float(word >> 16 & 255) / 255.0;
    precise float3 q = rotate(a.turn, p);
    precise float3 r = rotate(b.turn, p);
    if (!way)
    {
        q = q * a.size + a.shift;
        r = r * b.size + b.shift;
    }
    precise float3 o = q * share + r * (1.0 - share);
    return o;
}


float grain(float2 pixel)
{
    return frac(52.9829189 * frac(dot(pixel, float2(0.06711056, 0.00583715))));
}

float hash(float2 p)
{
    float3 q = frac(float3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return frac((q.x + q.y) * q.z);
}

float4 corners(float4 x, float4 y, float z)
{
    float4 d = 2.0 * x * z + y * y + 31.32 * (x + y + z);
    return frac((x + y + 2.0 * d) * (z + d));
}

float value_noise(float3 p)
{
    float3 i = floor(p);
    float3 f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    float3 low = frac(i * 0.1031);
    float3 high = frac((i + 1.0) * 0.1031);
    float4 x = float4(low.x, high.x, low.x, high.x);
    float4 y = float4(low.yy, high.yy);
    float4 c = lerp(corners(x, y, low.z), corners(x, y, high.z), f.z);
    float2 d = lerp(c.xz, c.yw, f.x);
    return lerp(d.x, d.y, f.y);
}

uint damage(Instance i)
{
    return FAMILY == 0 ? i.kind >> 10 & 3 : 0;
}

uint tallness(Instance i)
{
    return FAMILY == 0 ? i.kind >> 16 : 0;
}

float broken(Instance i, float2 at)
{
    uint stage = damage(i);
    bool tower = (i.kind >> 12 & 15) == 15;
    float side = tower ? 3.5 : float(i.kind >> 12 & 15);
    float tall = float(i.kind >> 16) * 0.01;
    float seed = hash(i.position.xz);
    uint bites = stage == 1 ? 1 : stage == 2 ? 2 : 4;
    float top = tall + 2.0;
    for (uint n = 0; n < bites; n++)
    {
        float turn = 0.785398 + 1.570796 * (floor(seed * 4.0) + float(n * 2 + n / 2));
        float2 center = float2(cos(turn), sin(turn)) * side * 1.25;
        float own = frac(seed * 7.0 + n * 0.37);
        float reach = side * (0.42 + 0.1 * stage + 0.2 * own);
        float floor_at = tall * (0.82 - 0.18 * stage + 0.16 * own);
        top = min(top, floor_at + max(length(at - center) - reach, 0.0) * 3.2);
    }
    float rough = (value_noise(float3(at * 1.1, seed * 40.0)) - 0.5) * 1.3 + (value_noise(float3(at * 2.7, seed * 90.0)) - 0.5) * 0.3;
    if (tower && stage == 3)
        top = lerp(5.0, 7.7, smoothstep(1.7, 2.5, length(at)));
    return max(top + rough, tower ? 6.4 : 0.5);
}

float3 mould(Instance i, float3 local)
{
    if (tallness(i) != 0)
    {
        local.y = min(local.y, float(i.kind >> 16) * 0.01);
        if (damage(i) != 0)
            local.y = min(local.y, broken(i, local.xz));
    }
    return local;
}

float3 place(Instance i, float3 local)
{
    local = mould(i, local);
    return i.position + rotate(i.rotation, local * i.scale);
}

static const uint PIPE = 64;
static const uint LAST = 128;
static const uint FIRST = 256;

bool piped(Instance i)
{
    return FAMILY == 0 && (i.kind & PIPE) != 0;
}

struct Bent
{
    float3 at;
    float3 normal;
};

Bent bent(uint index, Instance a, Vertex v)
{
    Instance b = push.instances[index + 1];
    float3 p = vertex_local(v);
    float3 n = vertex_normal(v);
    precise float t = saturate(p.y);
    precise float t2 = t * t;
    precise float t3 = t2 * t;
    precise float span = length(b.position - a.position);
    precise float3 from = rotate(a.rotation, float3(0, 1, 0));
    precise float3 to = rotate(b.rotation, float3(0, 1, 0));
    precise float3 middle = a.position * (2.0 * t3 - 3.0 * t2 + 1.0) + b.position * (3.0 * t2 - 2.0 * t3) + (from * (t3 - 2.0 * t2 + t) + to * (t3 - t2)) * span;
    precise float3 along = normalize((a.position - b.position) * (6.0 * t2 - 6.0 * t) + (from * (3.0 * t2 - 4.0 * t + 1.0) + to * (3.0 * t2 - 2.0 * t)) * span);
    precise float3 x = lerp(rotate(a.rotation, float3(1, 0, 0)), rotate(b.rotation, float3(1, 0, 0)), t);
    x = normalize(x - along * dot(x, along));
    precise float3 z = cross(x, along);
    float before = (a.kind & FIRST) != 0 ? a.scale : push.instances[index - 1].scale;
    float after = (b.kind & LAST) != 0 ? b.scale : push.instances[index + 2].scale;
    precise float2 lean = float2(b.scale - before, after - a.scale) * 0.5;
    precise float wide = a.scale * (2.0 * t3 - 3.0 * t2 + 1.0) + b.scale * (3.0 * t2 - 2.0 * t3) + lean.x * (t3 - 2.0 * t2 + t) + lean.y * (t3 - t2);
    float swell = (a.scale - b.scale) * (6.0 * t2 - 6.0 * t) + lean.x * (3.0 * t2 - 4.0 * t + 1.0) + lean.y * (3.0 * t2 - 2.0 * t);
    float slope = swell * length(p.xz) / max(span, 0.01);
    Bent o;
    o.at = middle + (x * p.x + z * p.z) * wide;
    float3 side = x * n.x + z * n.z;
    o.normal = normalize(side + along * (n.y - slope * length(n.xz)));
    return o;
}

static const uint ROLLS = 512;
static const uint TURNS = 128;
static const uint LINKS = 144;
static const float ARC = 1.727876;
static const float SLOPE = 0.534135;
static const float FLOOR = 4.1;
static const float RISE = 0.558032;
static const float ROOF = 4.985;
static const float BELT = 2.0 * ARC + SLOPE + FLOOR + RISE + ROOF;
static const float PITCH = BELT / 56.0;

uint moving(Instance i, Vertex v)
{
    uint tag = v.words[4] >> 24;
    return FAMILY == GEAR && (i.kind & ROLLS) != 0 && tag >= TURNS && tag < 255 ? tag : 0;
}

float2 belt(float s)
{
    s -= floor(s / BELT) * BELT;
    if (s < ARC)
        return float2(2.42 + 0.55 * sin(s / 0.55), 0.98 + 0.55 * cos(s / 0.55));
    s -= ARC;
    if (s < SLOPE)
        return lerp(float2(2.42, 0.43), float2(2.0, 0.1), s / SLOPE);
    s -= SLOPE;
    if (s < FLOOR)
        return float2(2.0 - s, 0.075 + 0.025 * saturate((abs(s - 2.05) - 1.55) * 2.0));
    s -= FLOOR;
    if (s < RISE)
        return lerp(float2(-2.1, 0.1), float2(-2.55, 0.43), s / RISE);
    s -= RISE;
    if (s < ARC)
        return float2(-2.55 - 0.55 * sin(s / 0.55), 0.98 - 0.55 * cos(s / 0.55));
    float along = (s - ARC) / ROOF;
    float sag = sin(along * PI);
    return float2(-2.55 + 4.97 * along, 1.53 - 0.07 * sag * sag - 0.03 * abs(sin(along * PI * 3.0)));
}

float3 axle(uint make, uint which)
{
    float n = float(which);
    if (make == 0)
        return float3(0.62, which == 0 ? 1.85 : which == 1 ? -0.75 : -2.05, 0.62);
    if (make == 2)
        return float3(0.84, which == 0 ? -1.75 : 1.72, 0.84);
    if (make == 3)
        return float3(0.66, which == 0 ? 1.95 : which == 1 ? -1.05 : -2.2, 0.66);
    if (which < 2)
        return float3(0.98, which == 0 ? 2.42 : -2.55, 0.55);
    return which < 8 ? float3(0.52, -1.93 + (n - 2.0) * 0.77, 0.445) : float3(1.3, -1.3 + (n - 8.0) * 1.25, 0.2);
}

float3 roll(uint index, uint tag, float side, float3 p, bool way)
{
    uint own = (index - push.globals.prop_count) * BONES;
    Bone state = push.globals.bones[own];
    precise float gone = side > 0.0 ? state.turn.x : state.turn.y;
    if (tag < LINKS)
    {
        float3 hub = axle(uint(state.size), tag - TURNS);
        precise float2 q = way ? p.yz : p.yz - hub.xy;
        precise float turn = gone / hub.z;
        precise float s = sin(turn);
        precise float c = cos(turn);
        precise float2 o = float2(q.x * c - q.y * s, q.x * s + q.y * c);
        return float3(p.x, way ? o : o + hub.xy);
    }
    precise float home = float(tag - LINKS) * PITCH;
    precise float now = home + gone;
    precise float2 a = normalize(belt(home + PITCH) - belt(home - PITCH));
    precise float2 b = normalize(belt(now + PITCH) - belt(now - PITCH));
    precise float2 r = way ? p.zy : p.zy - belt(home);
    precise float along = dot(r, a);
    precise float out_by = r.y * a.x - r.x * a.y;
    precise float2 o = b * along + float2(-b.y, b.x) * out_by;
    if (!way)
        o += belt(now);
    return float3(p.x, o.y, o.x);
}

float3 stand(uint index, Instance i, Vertex v)
{
    if (piped(i))
        return bent(index, i, v).at;
    precise float3 local = vertex_local(v);
    if (posed(i))
        local = pull(index, v, local, false);
    uint tag = moving(i, v);
    if (tag != 0)
        local = roll(index, tag, local.x, local, false);
    precise float3 world = place(i, local);
    return world;
}

float slot(float a, float lo, float hi, float soft)
{
    return smoothstep(lo - soft, lo + soft, a) * (1.0 - smoothstep(hi - soft, hi + soft, a));
}

static const float WALL = -450.0;
static const float PANE_LOW = -21.5294;
static const float PANE_HIGH = 278.4706;
static const float PANE_NEAR = -184.8235;
static const float PANE_FAR = -4.8235;

float window_light(float3 p)
{
    float3 s = push.globals.sun_direction;
    float t = max((WALL - p.x) / s.x, 0.0);
    float2 h = p.yz + s.yz * t;
    float soft = max(t - 260.0 / abs(s.x), 20.0) * 0.0075;
    float open = slot(h.x, PANE_LOW, PANE_HIGH, soft) * slot(h.y, PANE_NEAR, PANE_FAR, soft);
    if (open <= 0.0)
        return 0.0;
    float2 pitch = float2(50.0, 45.0);
    float2 low = float2(PANE_LOW, PANE_NEAR);
    float2 bar = low + pitch * clamp(round((h - low) / pitch), 1.0, float2(5.0, 3.0));
    open *= 1.0 - slot(h.x, bar.x - 2.5, bar.x + 2.5, soft);
    return open * (1.0 - slot(h.y, bar.y - 2.5, bar.y + 2.5, soft));
}

float field(float2 p, uint layer, float fall)
{
    uint2 size = push.globals.haze_size;
    float2 half_way = float2(size) * 1.5;
    float2 out_by = max(abs(p) - half_way, 0.0);
    float2 at = clamp((p + half_way) / 3.0 - 0.5, 0.0, float2(size) - 1.001);
    uint2 low = uint2(at);
    float2 f = at - float2(low);
    float* map = push.globals.haze;
    uint row = low.x + low.y * size.x + layer * size.x * size.y;
    float a = lerp(map[row], map[row + 1], f.x);
    float b = lerp(map[row + size.x], map[row + size.x + 1], f.x);
    return lerp(a, b, f.y) * saturate(1.0 - max(out_by.x, out_by.y) * fall);
}

float smoke_depth(int2 pixel)
{
    Globals* g = push.globals;
    float depth = min(view_depth(textures[DEPTH].Load(int3(min(pixel, int2(g.resolution) - 1), 0)).r), 65504.0);
    float2 ndc = (float2(pixel) + 0.5) / g.resolution * 2.0 - 1.0;
    float3 ray = g.forward + g.right * ndc.x - g.up * ndc.y;
    float3 p = g.eye + ray * depth;
    if (p.y < -0.3 || p.y > 26.0 || field(p.xz, 1, 0.25) < 0.42)
        return depth;
    return ray.y < -0.001 ? min(g.eye.y / -ray.y, 65504.0) : 65504.0;
}

float table_shade(float3 p)
{
    float3 s = push.globals.sun_direction;
    if (p.y > -4.0)
        return 1.0;
    float t = (-4.0 - p.y) / s.y;
    float2 h = abs(p.xz + s.xz * t);
    float soft = 0.15 + t * 0.0075;
    float lit = 1.0 - (1.0 - smoothstep(168.0 - soft, 168.0 + soft, h.x)) * (1.0 - smoothstep(114.0 - soft, 114.0 + soft, h.y));
    if (p.y > -73.0 && abs(p.x) < 168.0)
        return lit;
    float long = length(s.xz);
    float2 way = s.xz / long;
    for (uint i = 0; i < 4; i++)
    {
        float2 leg = float2((i & 1) != 0 ? 152.0 : -152.0, (i & 2) != 0 ? 101.3 : -101.3) - p.xz;
        float ahead = dot(leg, way);
        float off = abs(leg.x * way.y - leg.y * way.x);
        float edge = 0.4 + max(ahead, 0.0) * 0.0085;
        float top = p.y + ahead * s.y / long;
        lit *= 1.0 - step(0.0, ahead) * step(top, -4.0) * (1.0 - smoothstep(5.4 - edge, 5.4 + edge, off));
    }
    return lit;
}

bool buried(float2 pixel, float around)
{
    int2 edge = int2(push.globals.resolution) - 1;
    int reach = int(ceil(around));
    int2 at = int2(pixel * 2.0);
    float least = textures[DEPTH].Load(int3(clamp(at, 0, edge), 0)).r;
    for (int i = 0; i < 4 && least > 0.0; i++)
        least = min(least, textures[DEPTH].Load(int3(clamp(at + int2((i & 1) * 2 - 1, (i & 2) - 1) * reach, 0, edge), 0)).r);
    return least > 0.0;
}

float3 squeeze(float3 c)
{
    return sqrt(c / (2.0 + max(c.r, max(c.g, c.b))));
}

float3 unsqueeze(float3 c)
{
    c *= c;
    return 2.0 * c / (1.0 - min(max(c.r, max(c.g, c.b)), 0.99));
}

float view_depth(float d)
{
    return push.globals.near / max(d, 1e-6);
}
