#![forbid(unsafe_code)]

use std::time::Duration;

const BASE_DPI: f32 = 96.0;
const MIN_SCALE: f32 = 1.0;
const MAX_SCALE: f32 = 3.0;

/// Множитель интерфейса для эффективного DPI монитора под курсором.
pub fn ui_scale(dpi: u32) -> f32 {
    (dpi as f32 / BASE_DPI).clamp(MIN_SCALE, MAX_SCALE)
}

/// Имя Segoe UI Semibold в системном каталоге Fonts.
pub const FONT_FILE: &str = "seguisb.ttf";

/// Высота шрифта при 96 DPI.
pub const FONT_SIZE_DIP: f32 = 15.0;

/// Включительные пары ImWchar для атласа ImGui 1.91.9b с завершающим нулём.
pub static FONT_GLYPH_RANGES: &[u16] = &[
    0x0020, 0x00ff, 0x0400, 0x052f, 0x2000, 0x206f, 0x2de0, 0x2dff, 0xa640, 0xa69f, 0,
];

/// Каналы цвета в порядке RGBA.
pub type Rgba = [u8; 4];

/// Основной цвет линий, иконок и текста интерфейса.
pub const INK: Rgba = [234, 238, 243, 255];
/// Цвет активного инструмента и включённого чекбокса.
pub const ACCENT: Rgba = [139, 224, 205, 255];
/// Тёмная подложка для режима без размытия.
pub const SOLID_PANEL: Rgba = [30, 33, 39, 250];
/// Тонировка размытого снимка под панелью.
pub const BLURRED_PANEL_TINT: Rgba = [30, 33, 39, 160];
/// Обводка панелей.
pub const PANEL_BORDER: Rgba = [83, 89, 96, 220];
/// Цвет первой пометки при запуске приложения.
pub const DEFAULT_PEN_COLOR: Rgba = [250, 81, 83, 255];
/// Доступные цвета пометок в порядке отображения в палитре.
pub const PALETTE: [Rgba; 6] = [
    DEFAULT_PEN_COLOR,
    [255, 194, 64, 255],
    [101, 216, 152, 255],
    [85, 166, 255, 255],
    [255, 255, 255, 255],
    [27, 30, 36, 255],
];

/// Толщина пометки в физических пикселях снимка.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum StrokeWidth {
    /// Тонкий штрих.
    Thin = 2,
    /// Толщина при запуске.
    #[default]
    Normal = 3,
    /// Толстый штрих.
    Thick = 6,
}

impl StrokeWidth {
    /// Порядок вариантов в палитре толщины.
    pub const ALL: [Self; 3] = [Self::Thin, Self::Normal, Self::Thick];

    /// Толщина для растеризации на снимке.
    pub const fn pixels(self) -> u8 {
        self as u8
    }
}

/// Сторона кнопки на панели при 96 DPI.
pub const TOOL_CELL_DIP: f32 = 31.0;
/// Внутренний отступ панели при 96 DPI.
pub const PANEL_PADDING_DIP: f32 = 4.0;
/// Расстояние между панелью и выделением при 96 DPI.
pub const PANEL_GAP_DIP: f32 = 6.0;
/// Радиус углов панели при 96 DPI.
pub const PANEL_RADIUS_DIP: f32 = 7.0;
/// Радиус углов чекбокса при 96 DPI.
pub const CHECKBOX_RADIUS_DIP: f32 = 4.0;
/// Продолжительность смены состояния чекбокса.
pub const CHECKBOX_TRANSITION: Duration = Duration::from_millis(120);
/// Максимальная ошибка аппроксимации дуги в физических пикселях.
pub const CIRCLE_TESSELLATION_MAX_ERROR_PX: f32 = 0.15;

/// Делитель каждой размерности текстуры для двух проходов Gaussian.
pub const BLUR_DOWNSAMPLE: u32 = 4;
/// Радиус ядра в текселях уменьшенной текстуры.
pub const BLUR_RADIUS_TEXELS: u32 = 4;
/// Стандартное отклонение Gaussian в текселях уменьшенной текстуры.
pub const BLUR_SIGMA_TEXELS: f32 = 2.0;

/// Настройки, общие для всех захватов одного запуска Framecut.
#[derive(Clone, Debug)]
pub struct SessionSettings {
    /// Состояние чекбокса «Размывать фон панелей».
    pub blur_panels: bool,
    /// Текущий цвет инструментов разметки.
    pub pen_color: Rgba,
    /// Текущая толщина пометок.
    pub stroke_width: StrokeWidth,
}

impl Default for SessionSettings {
    fn default() -> Self {
        Self {
            blur_panels: true,
            pen_color: DEFAULT_PEN_COLOR,
            stroke_width: StrokeWidth::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpi_scales_ui_with_original_limits() {
        for (dpi, scale) in [
            (0, 1.0),
            (96, 1.0),
            (120, 1.25),
            (144, 1.5),
            (192, 2.0),
            (384, 3.0),
        ] {
            assert_eq!(ui_scale(dpi), scale);
        }
        assert_eq!(StrokeWidth::default().pixels(), 3);
    }

    #[test]
    fn atlas_covers_original_ranges_and_general_punctuation() {
        let Some((terminator, ranges)) = FONT_GLYPH_RANGES.split_last() else {
            panic!("Пустой список диапазонов шрифта");
        };
        assert_eq!(*terminator, 0);
        let (pairs, remainder) = ranges.as_chunks::<2>();
        assert!(remainder.is_empty());
        for (first, last) in [
            (0x20, 0xff),
            (0x400, 0x52f),
            (0x2000, 0x206f),
            (0x2de0, 0x2dff),
            (0xa640, 0xa69f),
        ] {
            assert!(pairs.iter().any(|pair| pair[0] <= first && pair[1] >= last));
        }
    }

    #[test]
    fn blur_setting_is_local_to_the_session() {
        let mut session = SessionSettings::default();
        assert!(session.blur_panels);
        session.blur_panels = false;
        assert!(!session.blur_panels);
        assert!(SessionSettings::default().blur_panels);
    }
}
