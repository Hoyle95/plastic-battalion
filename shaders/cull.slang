#include "common.slang"

static const uint FIGURES = 2;
static const uint LEVELS = 4;
static const uint BUCKET = 16384;

float2 snorm2(uint v)
{
    return float2(snorm16(v), snorm16(v >> 16));
}

float4 multiply(float4 a, float4 b)
{
    return float4(a.w * b.xyz + b.w * a.xyz + cross(a.xyz, b.xyz), a.w * b.w - dot(a.xyz, b.xyz));
}

float4 spin(float3 axis, float angle)
{
    return float4(axis * sin(angle * 0.5), cos(angle * 0.5));
}

[shader("compute")]
[numthreads(64, 1, 1)]
void main(uint id : SV_DispatchThreadID)
{
    Globals* g = push.globals;
    if (id >= g.unit_count)
        return;
    Unit u = ((Unit*)push.vertices)[id];
    Draw* draws = (Draw*)push.list;
    uint* lists = (uint*)(push.list + 256);

    float t = g.tick_blend;
    float2 at = lerp(u.from, u.to, t);
    float2 facing = normalize(lerp(snorm2(u.facing_from), snorm2(u.facing_to), t) + 1e-5);
    float stride = lerp(float(u.stride & 0xffff), float(u.stride >> 16), t) / 2048.0;
    float gait = lerp(float(u.info & 255), float(u.info >> 8 & 255), t) / 255.0;
    uint army = u.info >> 16 & 127;
    uint figure = min(u.info >> 24, FIGURES - 1);

    float swing = sin(stride * 2.0 * PI);
    float hop = abs(swing);
    float lean = swing * 0.17 * gait;
    float3 position = float3(at.x, hop * 0.3 * gait + abs(sin(lean)) * 0.9, at.y);
    float4 turn = spin(float3(0, 1, 0), atan2(facing.x, facing.y) + cos(stride * 2.0 * PI) * 0.1 * gait);
    float4 rock = multiply(spin(float3(0, 0, 1), lean), spin(float3(1, 0, 0), 0.05 * gait));
    Instance item;
    item.position = position;
    item.scale = 1.0;
    item.rotation = multiply(turn, rock);
    float shade = 0.92 + 0.16 * hash(float2(id, 3.0));
    item.tint = (army == 0 ? float3(0.075, 0.17, 0.04) : float3(0.56, 0.36, 0.165)) * shade;
    item.kind = (u.info >> 23 & 1) * 2;
    uint slot = g.prop_count + id;
    push.instances[slot] = item;

    float3 middle = position + float3(0, 2.4, 0);
    float3 to = middle - g.eye;
    float along = dot(to, g.forward);
    float3 right = normalize(g.right);
    float3 up = normalize(g.up);
    float radius = 3.2;
    bool seen = along > -radius
        && abs(dot(to, right)) < along * g.side_slope + radius * sqrt(1.0 + g.side_slope * g.side_slope)
        && abs(dot(to, up)) < along * g.up_slope + radius * sqrt(1.0 + g.up_slope * g.up_slope);
    float size = g.resolution.y / (max(length(to), 1.0) * g.up_slope);
    uint level = size > 170.0 ? 0 : size > 62.0 ? 1 : size > 26.0 ? 2 : 3;
    if (seen)
    {
        uint bucket = figure * LEVELS + level;
        uint spot;
        InterlockedAdd(draws[bucket].instance_count, 1, spot);
        lists[bucket * BUCKET + spot] = slot;
    }
    float4 s = mul(g.sun_projection, float4(middle, 1.0));
    float margin = 1.0 + radius / g.shadow_reach;
    if (abs(s.x) < margin && abs(s.y) < margin)
    {
        uint bucket = (figure + FIGURES) * LEVELS + min(level + 1, 3);
        uint spot;
        InterlockedAdd(draws[bucket].instance_count, 1, spot);
        lists[bucket * BUCKET + spot] = slot;
    }
}
