#include "framecut/src/render/bridge.rs.h"
#include "imgui.h"
#include "imgui_impl_win32.h"
#include "imgui_impl_dx11.h"
#include <windows.h>
#include <d3d11.h>
#include <stdexcept>
#include <cmath>
#include <cstring>
extern IMGUI_IMPL_API LRESULT ImGui_ImplWin32_WndProcHandler(HWND,UINT,WPARAM,LPARAM);
namespace fc {
Canvas::Canvas(uintptr_t hwnd,uintptr_t device,uintptr_t context,rust::Slice<const uint8_t> font,rust::Slice<const uint16_t> ranges,float pixels,float tolerance) {
    IMGUI_CHECKVERSION(); ImGui::CreateContext();
    try {
        auto& io=ImGui::GetIO(); io.IniFilename=io.LogFilename=nullptr;
        auto& style=ImGui::GetStyle(); style.CircleTessellationMaxError=tolerance;
        io.ConfigFlags|=ImGuiConfigFlags_NoMouseCursorChange;
        void* data=ImGui::MemAlloc(font.size()); if(!data)throw std::bad_alloc();
        std::memcpy(data,font.data(),font.size());
        auto face=io.Fonts->AddFontFromMemoryTTF(data,static_cast<int>(font.size()),pixels,nullptr,ranges.data());
        if(!face || !io.Fonts->Build() || !face->FindGlyphNoFallback(0x2014))throw std::runtime_error("Segoe UI Semibold: missing em dash");
        if(!ImGui_ImplWin32_Init(reinterpret_cast<HWND>(hwnd)))throw std::runtime_error("ImGui Win32");
        if(!ImGui_ImplDX11_Init(reinterpret_cast<ID3D11Device*>(device),reinterpret_cast<ID3D11DeviceContext*>(context)))throw std::runtime_error("ImGui DX11");
    } catch (...) {
        if(ImGui::GetIO().BackendRendererUserData)ImGui_ImplDX11_Shutdown();
        if(ImGui::GetIO().BackendPlatformUserData)ImGui_ImplWin32_Shutdown();
        ImGui::DestroyContext(); throw;
    }
}
Canvas::~Canvas(){ImGui_ImplDX11_Shutdown();ImGui_ImplWin32_Shutdown();ImGui::DestroyContext();}
std::unique_ptr<Canvas> new_canvas(uintptr_t h,uintptr_t d,uintptr_t c,rust::Slice<const uint8_t> font,rust::Slice<const uint16_t> ranges,float pixels,float tolerance){return std::make_unique<Canvas>(h,d,c,font,ranges,pixels,tolerance);}
intptr_t forward_message(uintptr_t h,uint32_t m,uintptr_t w,intptr_t l) noexcept{return ImGui_ImplWin32_WndProcHandler(reinterpret_cast<HWND>(h),m,w,l);}
Point Canvas::measure(rust::Str text) const noexcept{
    auto f=ImGui::GetIO().Fonts->Fonts[0];auto sz=f->CalcTextSizeA(f->FontSize,FLT_MAX,0,text.data(),text.data()+text.size());
    return {sz.x,sz.y};
}
void Canvas::paint(rust::Slice<const Item> scene,uintptr_t snapshot,uintptr_t blur,float width,float height) noexcept{
    ImGui_ImplDX11_NewFrame();ImGui_ImplWin32_NewFrame(); ImGui::NewFrame();
    auto d=ImGui::GetBackgroundDrawList();
    auto snap=[](Point p){return ImVec2(std::round(p.x),std::round(p.y));};
    for(const auto& it:scene){
        const auto a=snap(it.a),b=snap(it.b),c=snap(it.c);const auto col=it.color;
        switch(it.kind){
        case Shape::Snapshot: d->AddImage(snapshot,{0,0},{width,height});break;
        case Shape::BlurredImage:
            d->AddImageRounded(blur, a, b, {a.x / width, a.y / height},
                               {b.x / width, b.y / height}, IM_COL32_WHITE, it.radius);
            break;
        case Shape::Fill: d->AddRectFilled(a,b,col,it.radius);break;
        case Shape::Outline: d->AddRect(a,b,col,it.radius,0,it.thickness);break;
        case Shape::Line:d->AddLine(a,b,col,it.thickness);break;
        case Shape::Ellipse: d->AddEllipse({(a.x+b.x)/2,(a.y+b.y)/2},{std::max(.5f,(b.x-a.x)/2),std::max(.5f,(b.y-a.y)/2)},col,0,0,it.thickness);break;
        case Shape::Disc:d->AddCircleFilled(a,it.radius,col);break;
        case Shape::Triangle:d->AddTriangleFilled(a,b,c,col);break;
        case Shape::Text:d->AddText(a,col,it.label.data(),it.label.data()+it.label.size());break;
        case Shape::Clip:d->PushClipRect(a,b,true);break;
        case Shape::Unclip:d->PopClipRect();break;
        }
    }
    ImGui::Render();ImGui_ImplDX11_RenderDrawData(ImGui::GetDrawData());
}
}

