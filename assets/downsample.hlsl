Texture2D<float4> desktop : register(t0);
RWTexture2D<float4> grid : register(u0);
cbuffer Settings : register(b0) { float4 crop; float4 info; };
[numthreads(8, 4, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= 32 || id.y >= 12) return;
    float3 sum = 0;
    for (uint y=0;y<4;y++) for(uint x=0;x<4;x++) {
        float2 uv = (float2(id.xy)+(float2(x,y)+0.5)/4.0)/float2(32,12);
        uv = crop.xy + uv*crop.zw;
        if (info.z==2) uv=float2(uv.y,1-uv.x);
        else if(info.z==3) uv=1-uv;
        else if(info.z==4) uv=float2(1-uv.y,uv.x);
        int2 pos=min(int2(uv*info.xy),int2(info.xy)-1);
        sum += desktop.Load(int3(max(pos,0),0)).rgb;
    }
    grid[id.xy]=float4(sum/16.0,1);
}
