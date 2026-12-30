#include "common.slang"
#include "scene_io.slang"

[shader("vertex")]
Varying vertex_main(uint id : SV_VulkanVertexID, uint index : SV_VulkanInstanceID)
{
    index = pick(index);
    Vertex v = push.vertices[id];
    Instance i = push.instances[index];
    Varying o;
    o.local = mould(i, vertex_local(v));
    precise float3 world = stand(index, i, v);
    o.world = world;
    o.clip = mul(push.globals.view_projection, float4(world, 1.0));
    float3 way = vertex_normal(v);
    uint tag = moving(i, v);
    if (tag != 0)
        way = roll(index, tag, vertex_local(v).x, way, true);
    o.normal = rotate(i.rotation, posed(i) ? normalize(pull(index, v, way, true)) : way);
    o.color = unorm8(v.words[3]);
    o.color.rgb = pow(o.color.rgb, 2.2);
    o.surface = unorm8(v.words[4]);
    if (posed(i))
        o.surface = float4(o.surface.r, 0.0, 1.0, 1.0);
    o.thickness = float(v.words[1] >> 16) / 32767.0;
    o.torn = damage(i) != 0 && tallness(i) != 0 ? saturate((vertex_local(v).y - broken(i, vertex_local(v).xz)) * 2.5 + 1.0) : 0.0;
    o.color.a = lerp(o.color.a, 1.0, o.torn);
    o.thickness = lerp(o.thickness, 0.35, o.torn);
    o.index = index;
    if (piped(i))
        o.normal = bent(index, i, v).normal;
    return o;
}
