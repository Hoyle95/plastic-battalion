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
    precise float3 world = place(i, o.local);
    o.world = world;
    o.clip = mul(push.globals.view_projection, float4(world, 1.0));
    o.local_normal = vertex_normal(v);
    o.normal = rotate(i.rotation, o.local_normal);
    o.color = unorm8(v.words[3]);
    o.color.rgb = pow(o.color.rgb, 2.2);
    o.surface = unorm8(v.words[4]);
    o.thickness = float(v.words[1] >> 16) / 32767.0;
    o.index = index;
    return o;
}
