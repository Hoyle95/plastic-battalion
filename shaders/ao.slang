#include "common.slang"

struct Lens
{
    int2 edge;
    float2 from;
    float2 step;
    float near;

    float3 look(int2 pixel)
    {
        pixel = clamp(pixel, 0, edge);
        float z = near / max(textures[DEPTH].Load(int3(pixel, 0)).r, 1e-6);
        return float3(from + float2(pixel) * step, 1.0) * z;
    }
};

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint2 id : SV_DispatchThreadID)
{
    Globals* g = push.globals;
    if (any(id >= uint2(g.half_resolution)))
        return;
    Lens lens;
    float tall = length(g.up);
    float2 wide = float2(length(g.right), -tall);
    lens.edge = int2(g.resolution) - 1;
    lens.step = 2.0 * wide / g.resolution;
    lens.from = lens.step * 0.5 - wide;
    lens.near = g.near;
    int2 pixel = int2(id) * 2;
    float3 p = lens.look(pixel);
    if (p.z > 1000.0)
    {
        images[push.target][id] = float4(1.0, min(p.z, 65504.0), 0.0, 0.0);
        return;
    }
    float3 l = p - lens.look(pixel - int2(1, 0));
    float3 r = lens.look(pixel + int2(1, 0)) - p;
    float3 u = p - lens.look(pixel - int2(0, 1));
    float3 d = lens.look(pixel + int2(0, 1)) - p;
    float3 dx = pixel.x > 0 && (pixel.x + 1 >= g.resolution.x || abs(l.z) < abs(r.z)) ? l : r;
    float3 dy = pixel.y > 0 && (pixel.y + 1 >= g.resolution.y || abs(u.z) < abs(d.z)) ? u : d;
    float3 n = cross(dx, dy);
    n = dot(n, n) > 1e-18 ? normalize(n) : float3(0, 0, -1);
    if (dot(n, p) > 0.0)
        n = -n;
    float3 v = -normalize(p);

    float footprint = 2.0 * p.z * tall / g.resolution.y;
    float reach = clamp(3.8 + footprint * 12.0, 3.8, 8.0);
    float pixels = min(reach / footprint, 120.0);
    float turn = (((id.x + id.y & 3) << 2) + (id.x & 3)) / 16.0;
    float jitter = (id.y - id.x & 3) * 0.25;
    float open = 0.0;
    const int slices = g.quality > 1 ? 3 : 2;
    const int steps = g.quality > 1 ? 6 : 4;
    for (int slice = 0; slice < slices; slice++)
    {
        float phi = PI / slices * (slice + turn);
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
            for (int s = 0; s < steps; s++)
            {
                float t = (s + jitter + 0.1) / steps;
                int2 offset = int2(round(way * (t * t * pixels + 1.0)));
                float3 q = lens.look(pixel + (side == 0 ? offset : -offset)) - p;
                float span = max(length(q), 1e-5);
                float weight = saturate((dot(n, q) / span - 0.025) * 8.0);
                weight *= saturate(1.0 - span * span / (reach * reach));
                best = max(best, lerp(low, dot(q / span, v), weight));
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
    images[push.target][id] = float4(saturate(open / slices), min(p.z, 65504.0), 0.0, 0.0);
}
