Texture2D<float4> image : register(t0);
RWTexture2D<float4> result : register(u0);
int2 limit(int2 p, uint2 size) { return clamp(p, int2(0,0), int2(size)-1); }
[numthreads(8,8,1)]
void opaque(uint3 id : SV_DispatchThreadID) {
    uint w,h; result.GetDimensions(w,h);
    if(id.x<w && id.y<h) result[id.xy]=float4(image.Load(int3(id.xy,0)).rgb,1);
}
float4 downsample(int2 p,uint2 size){
    float4 sum=0;
    for(int y=0;y<DOWNSAMPLE;y++) for(int x=0;x<DOWNSAMPLE;x++)
        sum+=image.Load(int3(limit(p*DOWNSAMPLE+int2(x,y),size),0));
    return sum/(DOWNSAMPLE*DOWNSAMPLE);
}
[numthreads(8,8,1)]
void gaussian(uint3 id:SV_DispatchThreadID){
    uint w,h,sw,sh;result.GetDimensions(w,h);image.GetDimensions(sw,sh);
    if(id.x>=w || id.y>=h)return;
    float4 sum=0;float total=0;
    for(int i=-RADIUS;i<=RADIUS;i++){
        float weight=exp(-float(i*i)/(2*SIGMA*SIGMA));total+=weight;
#if HORIZONTAL
        sum+=downsample(limit(int2(id.xy)+int2(i,0),uint2(w,h)),uint2(sw,sh))*weight;
#else
        sum+=image.Load(int3(limit(int2(id.xy)+int2(0,i),uint2(sw,sh)),0))*weight;
#endif
    }
    result[id.xy]=float4(sum.rgb/total,1);
}
