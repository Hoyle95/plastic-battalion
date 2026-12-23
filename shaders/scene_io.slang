struct Varying
{
    precise float4 clip : SV_Position;
    centroid float3 world : WORLD;
    centroid float3 local : LOCAL;
    centroid float3 normal : NORMAL;
    centroid float3 local_normal : LOCAL_NORMAL;
    centroid float4 color : COLOR;
    centroid float4 surface : SURFACE;
    centroid float thickness : THICKNESS;
    centroid float torn : TORN;
    nointerpolation uint index : INDEX;
};
