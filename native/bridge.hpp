#pragma once
#include "rust/cxx.h"
#include <cstdint>
#include <memory>
namespace fc {
struct Point;
struct Item;
class Canvas {
public:
    Canvas(std::uintptr_t hwnd, std::uintptr_t device, std::uintptr_t context, rust::Slice<const uint8_t> font, rust::Slice<const uint16_t> ranges, float pixels, float tolerance);
    ~Canvas();
    void paint(rust::Slice<const Item> scene, std::uintptr_t snapshot, std::uintptr_t blur, float width, float height) noexcept;
    Point measure(rust::Str text) const noexcept;
};
std::unique_ptr<Canvas> new_canvas(std::uintptr_t hwnd,std::uintptr_t device,std::uintptr_t context,rust::Slice<const uint8_t> font,rust::Slice<const uint16_t> ranges,float pixels,float tolerance);
std::intptr_t forward_message(std::uintptr_t hwnd,uint32_t msg,std::uintptr_t w,std::intptr_t l) noexcept;
}
