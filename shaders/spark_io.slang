struct SparkVarying
{
    float4 clip : SV_Position;
    noperspective float2 at : AT;
    nointerpolation float reach : REACH;
    nointerpolation float4 color : COLOR;
};
