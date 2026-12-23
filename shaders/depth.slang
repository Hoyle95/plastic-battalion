#include "common.slang"

[shader("vertex")]
float4 vertex_main(uint id : SV_VulkanVertexID, uint index : SV_VulkanInstanceID) : SV_Position
{
    index = pick(index);
    precise float4 p = mul(push.globals.view_projection, float4(stand(index, push.instances[index], push.vertices[id]), 1.0));
    return p;
}
