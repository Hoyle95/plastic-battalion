#include "common.slang"
#include "ui_io.slang"

float4 paint(uint v)
{
    return float4(v & 255, v >> 8 & 255, v >> 16 & 255, v >> 24) / 255.0;
}

float edge_of(float2 at, float2 size, float radius)
{
    float2 q = abs(at - size * 0.5) - size * 0.5 + radius;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
}

float cloud(float2 p)
{
    return value_noise(float3(p, 0.5));
}

float3 painted(float3 paint, float2 p, float edge)
{
    float patchy = cloud(p * 0.035) * 0.6 + cloud(p * 0.11) * 0.4;
    float grain = cloud(p * 1.3);
    float brushed = cloud(float2(p.x * 0.05, p.y * 1.1));
    float3 c = paint * (0.86 + 0.2 * patchy + 0.07 * grain + 0.07 * brushed);
    float wear = cloud(p * 0.32) * 0.65 + cloud(p * 0.95) * 0.35;
    float chip = smoothstep(0.0, 0.05, wear - 0.66 - saturate(edge / 7.0) * 0.3);
    float line = smoothstep(0.985, 1.0, cloud(float2(p.x * 0.03 + p.y * 0.021, p.y * 0.9 - p.x * 0.5)));
    c = lerp(c, float3(0.50, 0.50, 0.46) * (0.8 + 0.4 * grain), max(chip, line * 0.45));
    return c;
}

float lit(float2 way)
{
    return dot(way, normalize(float2(-0.6, -1.0)));
}

float4 metal(UiVarying v)
{
    float k = v.data.x;
    float2 p = v.at / k;
    float2 size = v.size / k;
    float2 seed = floor(v.clip.xy - v.at) * 0.37;
    float2 grit = p + seed;
    float4 back = lerp(paint(v.paint.x), paint(v.paint.y), saturate(p.y / size.y));
    float2 q = abs(p - size * 0.5) - size * 0.5;
    float inside = -max(q.x, q.y);
    float2 way = q.x > q.y ? float2(sign(p.x - size.x * 0.5), 0.0) : float2(0.0, sign(p.y - size.y * 0.5));
    if (v.paint.w == 6)
    {
        float s = frac((p.x + p.y) / 22.0);
        float band = saturate((abs(s - 0.5) - 0.25) * 22.0 * k * 0.7 + 0.5);
        return float4(painted(lerp(paint(v.paint.x).rgb, paint(v.paint.y).rgb, band), grit, inside + 2.0), back.a);
    }
    if (v.paint.w == 4 || v.paint.w == 5)
    {
        float3 c = painted(back.rgb, grit, inside);
        if (v.paint.w == 5)
        {
            float side = min(p.x, size.x - p.x);
            float low = min(p.y - 11.0, size.y - 6.0 - p.y);
            float rib = side - 9.0;
            if (abs(rib) < 3.0 && low > 0.0)
                c *= 1.0 + 0.42 * (p.x < size.x * 0.5 ? -rib : rib - 0.0) / 3.0 * (p.x < size.x * 0.5 ? 1.0 : -1.0);
            c *= abs(p.y - 7.0) < 0.6 ? 0.45 : abs(p.y - 8.2) < 0.6 ? 1.35 : 1.0;
            float2 latch = abs(p - float2(size.x * 0.5, 7.5)) - float2(9.0, 4.0);
            float l = max(latch.x, latch.y);
            if (l < 0.0)
            {
                float2 to = latch.x > latch.y ? float2(sign(p.x - size.x * 0.5), 0.0) : float2(0.0, sign(p.y - 7.5));
                c = painted(float3(0.42, 0.42, 0.37), grit * 1.7, 6.0) * (l > -1.2 ? 1.0 + 0.5 * lit(to) : 1.0);
                c *= abs(p.y - 7.5) < 0.6 && abs(p.x - size.x * 0.5) < 5.0 ? 0.5 : 1.0;
            }
            else if (l < 1.0)
                c *= 0.55;
        }
        return float4(c, back.a);
    }
    float rim = v.data.y / k;
    if (inside > rim)
    {
        float deep = inside - rim;
        float3 c = back.rgb * (0.93 + 0.1 * cloud(grit * 0.05) + 0.05 * cloud(grit * 1.2));
        c *= 1.0 - 0.4 * exp(-deep * 0.35) * saturate(0.6 + 0.5 * -lit(-way) + 0.3);
        return float4(c, back.a);
    }
    float3 steel = paint(v.paint.z).rgb;
    float3 c = painted(steel, grit, min(inside, rim - inside));
    float outer = 1.0 - smoothstep(1.0, 2.6, inside);
    float inner = smoothstep(rim - 2.2, rim - 0.8, inside);
    c *= 1.0 + 0.55 * outer * lit(way) - 0.55 * inner * lit(way);
    c *= inside < 1.0 ? 0.35 : 1.0;
    float2 center = float2(rim * 0.5 + 0.5);
    float2 span = size - center * 2.0;
    float2 step = span / max(1.0, round(span / 118.0));
    float2 spot = center + clamp(round((p - center) / step), 0.0, round(span / step)) * step;
    float2 to = p - spot;
    float away = length(to);
    float big = rim * 0.27;
    if (away < big + 1.0)
    {
        float dome = saturate(1.0 - away / big);
        float3 head = painted(steel * 1.12, grit * 1.4, 5.0) * (1.0 + 0.75 * lit(to / max(away, 0.01)) * saturate(away / big)) + pow(dome, 3.0) * 0.08;
        c = lerp(c * 0.42, head, saturate((big - away) * k + 0.5));
    }
    return float4(c, paint(v.paint.z).a);
}

float4 picture(UiVarying v)
{
    float2 size = v.size;
    float2 at = v.at;
    if (v.paint.y != 0)
    {
        size = float2(v.paint.y & 65535, v.paint.y >> 16);
        at = fmod(at, size);
    }
    float2 per = v.data.zw / size;
    float2 from = v.data.xy + at * per;
    float2 low = v.data.xy + 0.5;
    float2 high = max(v.data.xy + v.data.zw - 0.5, low);
    float2 sheet = float2(push.source, push.target);
    int2 taps = int2(clamp(ceil(per - 0.001), 1.0, 12.0));
    float4 sum = 0.0;
    for (int y = 0; y < taps.y; y++)
    {
        for (int x = 0; x < taps.x; x++)
        {
            float2 to = from + ((float2(x, y) + 0.5) / float2(taps) - 0.5) * per;
            float2 seam = floor(to + 0.5);
            to = seam + clamp((to - seam) / min(per, 1.0), -0.5, 0.5);
            sum += textures[PICTURES].SampleLevel(linear_clamp, clamp(to, low, high) / sheet, 0);
        }
    }
    sum /= taps.x * taps.y;
    float4 tint = paint(v.paint.x);
    return float4(sum.rgb / max(sum.a, 0.0001) * tint.rgb, sum.a * tint.a);
}

float4 stroke(UiVarying v)
{
    float half_wide = asfloat(v.paint.z);
    float2 way = v.data.zw - v.data.xy;
    float along = length(way);
    way /= max(along, 0.0001);
    float2 p = v.at - v.data.xy;
    float t = dot(p, way);
    float cover = saturate(half_wide - abs(dot(p, float2(-way.y, way.x))) + 0.5) * saturate(min(t, along - t) + 0.5);
    float2 dash = float2(v.paint.y & 65535, v.paint.y >> 16) / 16.0;
    if (dash.x > 0.0 && dash.y > 0.0)
    {
        float s = fmod(t + dash.x + dash.y, dash.x + dash.y);
        cover *= saturate(min(s, dash.x - s) + 0.5);
    }
    float4 ink = paint(v.paint.x);
    ink.a *= cover;
    return ink;
}

float past(float2 p, float2 a, float2 b, bool outer)
{
    float2 way = normalize(b - a);
    float d = dot(p - a, float2(-way.y, way.x));
    return outer ? saturate(d + 0.5) : d >= 0.0 ? 1.0 : 0.0;
}

float4 triangle_of(UiVarying v)
{
    float2 a = v.data.xy;
    float2 b = v.data.zw;
    float2 c = float2(v.paint.y & 65535, v.paint.y >> 16) / 65535.0 * v.size;
    float4 ink = paint(v.paint.x);
    ink.a *= min(past(v.at, a, b, (v.paint.z & 1) != 0), min(past(v.at, b, c, (v.paint.z & 2) != 0), past(v.at, c, a, (v.paint.z & 4) != 0)));
    return ink;
}

[shader("fragment")]
float4 fragment_main(UiVarying v) : SV_Target
{
    if (v.paint.w == 1)
    {
        float2 place = (v.data.xy + v.at / v.size * v.data.zw) / push.size;
        float away = (1.0 - textures[FONT].SampleLevel(linear_clamp, place, 0).r) * push.center.x;
        float4 ink = paint(v.paint.x);
        float dots = v.size.y / v.data.w * push.extent;
        ink.a *= saturate((asfloat(v.paint.z) - away) * dots + 0.5);
        return ink;
    }
    if (v.paint.w == 7)
        return picture(v);
    if (v.paint.w == 8)
        return stroke(v);
    if (v.paint.w == 9)
        return triangle_of(v);
    if (v.paint.w >= 3)
        return metal(v);
    float d = edge_of(v.at, v.size, v.data.x);
    float4 back = lerp(paint(v.paint.x), paint(v.paint.y), saturate(v.at.y / v.size.y));
    if (v.paint.w == 2)
    {
        back.a *= v.data.z > 0.5 ? 1.0 - smoothstep(-v.data.z, v.data.z, d) : saturate(0.5 - d);
        return back;
    }
    if (v.data.y > 0.0)
    {
        float4 rim = paint(v.paint.z);
        float inner = saturate(0.5 - d - v.data.y);
        float a = lerp(rim.a, back.a, inner);
        back = float4(lerp(rim.rgb * rim.a, back.rgb * back.a, inner) / max(a, 0.0001), a);
    }
    back.a *= saturate(0.5 - d);
    return back;
}
