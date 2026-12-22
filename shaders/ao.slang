#include "common.slang"

float3 view_position(float2 uv)
{
    Globals* g = push.globals;
    float z = view_depth(textures[DEPTH].SampleLevel(point_clamp, uv, 0).r);
    float2 ndc = uv * 2.0 - 1.0;
    return float3(ndc.x * length(g.right), -ndc.y * length(g.up), 1.0) * z;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint2 id : SV_DispatchThreadID)
{
    Globals* g = push.globals;
    float2 texel = 1.0 / g.half_resolution;
    if (any(id >= uint2(g.half_resolution)))
        return;
    float2 uv = (id + 0.5) * texel;
    float3 p = view_position(uv);
    if (p.z > 1000.0)
    {
        images[push.target][id] = float4(1.0, p.z, 0.0, 0.0);
        return;
    }
    float3 l = p - view_position(uv - float2(texel.x, 0.0));
    float3 r = view_position(uv + float2(texel.x, 0.0)) - p;
    float3 u = p - view_position(uv - float2(0.0, texel.y));
    float3 d = view_position(uv + float2(0.0, texel.y)) - p;
    float3 n = normalize(cross(abs(l.z) < abs(r.z) ? l : r, abs(u.z) < abs(d.z) ? u : d));
    if (dot(n, p) > 0.0)
        n = -n;
    float3 v = -normalize(p);

    float reach = 1.6;
    float pixels = min(reach / (p.z * length(g.up)) * 0.5 * g.half_resolution.y, 90.0);
    float turn = (((id.x + id.y & 3) << 2) + (id.x & 3)) / 16.0;
    float jitter = (id.y - id.x & 3) * 0.25;
    float open = 0.0;
    for (int slice = 0; slice < 2; slice++)
    {
        float phi = PI * 0.5 * (slice + turn);
        float2 way = float2(cos(phi), sin(phi));
        float3 along = float3(way.x, -way.y, 0.0);
        float3 ortho = along - dot(along, v) * v;
        float3 axis = normalize(cross(along, v));
        float3 flat_n = n - axis * dot(n, axis);
        float len = length(flat_n);
        float gamma = sign(dot(ortho, flat_n)) * acos(clamp(dot(flat_n, v) / max(len, 1e-4), -1.0, 1.0));
        float2 horizon = float2(cos(gamma + PI * 0.5), cos(gamma - PI * 0.5));
        for (int side = 0; side < 2; side++)
        {
            float best = side == 0 ? horizon.x : horizon.y;
            float low = best;
            for (int s = 0; s < 5; s++)
            {
                float t = (s + jitter + 0.1) / 5.0;
                float2 offset = way * (t * t * pixels + 1.0) * (side == 0 ? 1.0 : -1.0) * texel;
                float3 q = view_position(uv + offset) - p;
                float span = length(q);
                float fade = saturate(span * span / (reach * reach));
                best = max(best, lerp(dot(q / span, v), low, fade));
            }
            if (side == 0)
                horizon.x = best;
            else
                horizon.y = best;
        }
        float h1 = gamma + clamp(acos(clamp(horizon.x, -1.0, 1.0)) - gamma, -PI * 0.5, PI * 0.5);
        float h0 = gamma + clamp(-acos(clamp(horizon.y, -1.0, 1.0)) - gamma, -PI * 0.5, PI * 0.5);
        float a = -cos(2.0 * h0 - gamma) + cos(gamma) + 2.0 * h0 * sin(gamma);
        float b = -cos(2.0 * h1 - gamma) + cos(gamma) + 2.0 * h1 * sin(gamma);
        open += len * 0.25 * (a + b);
    }
    images[push.target][id] = float4(saturate(open * 0.5), p.z, 0.0, 0.0);
}
