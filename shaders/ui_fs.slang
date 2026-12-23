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
