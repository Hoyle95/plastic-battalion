#include "common.slang"
#include "room_io.slang"

static const uint BOARDS = 1;
static const uint RUG = 2;
static const uint PAPER = 3;
static const uint OUTSIDE = 4;
static const uint TIMBER = 5;
static const uint GLOW = 6;
static const uint PICTURE = 7;
static const uint PANEL = 8;

float3 garden(float3 world, float3 view)
{
    float3 way = -view;
    float3 p = world + way * (700.0 / max(abs(way.x), 0.05));
    float up = saturate(way.y * 1.4 + 0.25);
    float3 sky = lerp(float3(9.5, 9.6, 9.4), float3(5.0, 7.0, 10.0), up);
    float hedge = 40.0 + 70.0 * value_noise(float3(p.z * 0.006, 1.0, 2.0)) + 26.0 * value_noise(float3(p.z * 0.03, 4.0, 2.0));
    float leaves = value_noise(float3(p.yz * 0.035, 7.0));
    float3 green = lerp(float3(0.5, 1.1, 0.3), float3(1.9, 2.7, 0.8), leaves);
    return lerp(green, sky, smoothstep(hedge - 12.0, hedge + 12.0, p.y));
}

float3 boards(float3 p, float3 color)
{
    float row = floor(p.z / 15.0);
    float across = frac(p.z / 15.0);
    float along = p.x / 190.0 + hash(float2(row, 3.0));
    float board = hash(float2(row, floor(along) + 9.0));
    float grain = value_noise(float3(p.x * 0.05 + board * 40.0, p.z * 0.9, row));
    float gap = smoothstep(0.0, 0.05, min(across, 1.0 - across)) * smoothstep(0.0, 0.005, min(frac(along), 1.0 - frac(along)));
    return color * (0.72 + 0.42 * board) * (0.8 + 0.36 * grain) * lerp(0.35, 1.0, gap);
}

float3 rug(float3 p, float3 color)
{
    float2 q = abs(p.xz);
    float rim = min(255.0 - q.x, 195.0 - q.y);
    float3 cream = float3(0.3, 0.22, 0.15);
    float3 navy = float3(0.05, 0.06, 0.1);
    float2 cell = abs(frac(p.xz / 34.0) - 0.5);
    float3 o = lerp(color, navy, 1.0 - smoothstep(0.12, 0.15, cell.x + cell.y));
    o = lerp(o, cream, smoothstep(0.42, 0.45, cell.x + cell.y) * (1.0 - smoothstep(0.52, 0.55, cell.x + cell.y)) * 0.4);
    if (rim < 42.0)
    {
        float beads = abs(frac((q.x < q.y + 60.0 ? p.x : p.z) / 17.0) - 0.5) + abs(rim - 23.0) / 34.0;
        o = lerp(navy, cream, 1.0 - smoothstep(0.24, 0.28, beads));
        o = lerp(o, cream, step(abs(rim - 38.0), 2.0) + step(abs(rim - 8.0), 2.0));
        o = lerp(o, color, step(rim, 5.0));
    }
    return o * (0.86 + 0.24 * value_noise(p * 0.9));
}

float3 picture(float2 uv, float3 color)
{
    float edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    if (edge < 0.09)
        return float3(0.74, 0.7, 0.6);
    float far = 0.46 + 0.1 * sin(uv.x * 5.0 + color.r * 20.0);
    float close = 0.3 + 0.08 * sin(uv.x * 8.0 + color.b * 30.0 + 2.0);
    float3 o = lerp(color * 1.25, color * 0.8 + 0.1, uv.y);
    float2 to = uv - float2(0.66, 0.72);
    o = lerp(o, float3(0.9, 0.72, 0.36), 1.0 - smoothstep(0.09, 0.1, length(to)));
    o = lerp(o, color * float3(0.35, 0.5, 0.6), 1.0 - smoothstep(far - 0.01, far + 0.01, uv.y));
    return lerp(o, color.gbr * float3(0.2, 0.3, 0.16), 1.0 - smoothstep(close - 0.01, close + 0.01, uv.y));
}

[shader("fragment")]
float4 fragment_main(Inside v) : SV_Target
{
    if (buried(v.clip.xy, push.size.x))
        discard;
    float3 p = v.world;
    float3 n = normalize(v.normal);
    float3 view = normalize(push.globals.eye - p);
    if (v.kind == OUTSIDE)
        return float4(squeeze(garden(p, view)), 1.0);
    float3 albedo = v.color;
    float along = abs(n.x) > 0.5 ? p.z : p.x;
    float gloss = 0.0;
    if (v.kind == BOARDS)
    {
        albedo = boards(p, albedo);
        gloss = 0.5;
    }
    else if (v.kind == RUG)
        albedo = rug(p, albedo);
    else if (v.kind == PAPER)
        albedo *= lerp(0.78, 1.0, smoothstep(0.3, 0.7, 0.5 + 0.5 * sin(along * 0.26)));
    else if (v.kind == PANEL)
    {
        float2 q = float2(abs(frac(along / 75.0) - 0.5) * 75.0, abs(p.y + 27.0));
        float rim = max(q.x - 30.0, q.y - 33.0);
        albedo *= 1.0 - 0.3 * (1.0 - smoothstep(0.6, 1.6, abs(rim)));
    }
    else if (v.kind == TIMBER)
    {
        float3 way = abs(n.y) > 0.5 ? p.xzy : float3(along, p.y, 0.0);
        albedo *= 0.8 + 0.36 * value_noise(float3(way.x * 0.05, way.y * 0.7, 3.0));
        gloss = 0.3;
    }
    else if (v.kind == PICTURE)
        albedo = picture(v.uv, albedo);

    float nl = saturate(dot(n, push.globals.sun_direction));
    float sun = nl > 0.0 ? nl * window_light(p) * table_shade(p) : 0.0;
    float3 lit = albedo / PI * (v.light + push.globals.sun_color * sun);
    if (v.kind == GLOW)
        lit = v.color * float3(4.2, 2.9, 1.6);
    if (gloss > 0.0)
    {
        float3 r = reflect(-view, n);
        if (r.x < -0.01)
        {
            float3 h = p + r * ((WALL - p.x) / r.x);
            float seen = slot(h.y, PANE_LOW, PANE_HIGH, 22.0) * slot(h.z, PANE_NEAR, PANE_FAR, 22.0);
            float edge = 1.0 - saturate(dot(n, view));
            lit += seen * gloss * (0.03 + 0.5 * edge * edge * edge * edge * edge) * float3(7.0, 7.6, 8.4) * saturate(v.light.g * 1.2);
        }
    }
    float grey = dot(lit, float3(0.2126, 0.7152, 0.0722));
    lit = lerp(grey, lit, 0.72) * 0.78;
    return float4(squeeze(clamp(lit, 0.0, 60.0)), 1.0);
}
