//! Design tokens for the Strata GUI: warm cream (default) and espresso palettes.
//! No emoji, no blue. One source of truth for color/spacing/radius/type.

use eframe::egui::Color32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeName {
    Cream,
    Espresso,
    System,
}

impl ThemeName {
    pub fn from_str(s: &str) -> ThemeName {
        match s.to_lowercase().as_str() {
            "espresso" | "dark" => ThemeName::Espresso,
            "system" => ThemeName::System,
            _ => ThemeName::Cream, // "cream" | "light" | default
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            ThemeName::Cream => "Cream",
            ThemeName::Espresso => "Espresso",
            ThemeName::System => "System",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub panel_alt: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub danger: Color32,
    pub user_bubble: Color32,
    pub assistant_bubble: Color32,
    pub on_accent: Color32,
}

impl Palette {
    pub const CREAM: Palette = Palette {
        bg: Color32::from_rgb(0xf5, 0xef, 0xe3),
        panel: Color32::from_rgb(0xfb, 0xf7, 0xee),
        panel_alt: Color32::from_rgb(0xf0, 0xe9, 0xd9),
        border: Color32::from_rgb(0xe3, 0xd9, 0xc4),
        text: Color32::from_rgb(0x2b, 0x26, 0x20),
        text_muted: Color32::from_rgb(0x8a, 0x7f, 0x6d),
        accent: Color32::from_rgb(0xb0, 0x7d, 0x4a),
        accent_hover: Color32::from_rgb(0x9c, 0x6c, 0x3d),
        ok: Color32::from_rgb(0x5c, 0x8a, 0x4a),
        warn: Color32::from_rgb(0xb7, 0x79, 0x1f),
        danger: Color32::from_rgb(0xb0, 0x50, 0x3a),
        user_bubble: Color32::from_rgb(0xb0, 0x7d, 0x4a),
        assistant_bubble: Color32::from_rgb(0xf0, 0xe9, 0xd9),
        on_accent: Color32::from_rgb(0xff, 0xff, 0xff),
    };

    pub const ESPRESSO: Palette = Palette {
        bg: Color32::from_rgb(0x1b, 0x18, 0x13),
        panel: Color32::from_rgb(0x23, 0x20, 0x19),
        panel_alt: Color32::from_rgb(0x2b, 0x27, 0x20),
        border: Color32::from_rgb(0x3a, 0x34, 0x2a),
        text: Color32::from_rgb(0xef, 0xe7, 0xd8),
        text_muted: Color32::from_rgb(0xa9, 0x9d, 0x88),
        accent: Color32::from_rgb(0xc8, 0x92, 0x5a),
        accent_hover: Color32::from_rgb(0xd6, 0xa2, 0x6a),
        ok: Color32::from_rgb(0x7f, 0xae, 0x63),
        warn: Color32::from_rgb(0xd6, 0xa2, 0x4a),
        danger: Color32::from_rgb(0xd0, 0x66, 0x4c),
        user_bubble: Color32::from_rgb(0x8a, 0x62, 0x38),
        assistant_bubble: Color32::from_rgb(0x2b, 0x27, 0x20),
        on_accent: Color32::from_rgb(0x1b, 0x18, 0x13),
    };
}

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub name: ThemeName,
    pub palette: Palette,
    pub radius: u8,
    pub space: f32,
    pub font_scale: f32,
}

impl Theme {
    pub fn cream() -> Self {
        Theme { name: ThemeName::Cream, palette: Palette::CREAM, radius: 12, space: 8.0, font_scale: 1.0 }
    }

    pub fn espresso() -> Self {
        Theme { name: ThemeName::Espresso, palette: Palette::ESPRESSO, radius: 12, space: 8.0, font_scale: 1.0 }
    }

    pub fn for_name(name: &str) -> Self {
        match ThemeName::from_str(name) {
            ThemeName::Espresso => Theme::espresso(),
            _ => Theme::cream(),
        }
    }

    pub fn is_dark(&self) -> bool {
        self.name == ThemeName::Espresso
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_theme_names() {
        assert_eq!(ThemeName::from_str("Dark"), ThemeName::Espresso);
        assert_eq!(ThemeName::from_str("Light"), ThemeName::Cream);
        assert_eq!(ThemeName::from_str("Cream"), ThemeName::Cream);
        assert_eq!(ThemeName::from_str("System"), ThemeName::System);
    }

    #[test]
    fn test_default_is_cream() {
        assert_eq!(Theme::for_name("Cream").name, ThemeName::Cream);
        assert!(!Theme::cream().is_dark());
        assert!(Theme::espresso().is_dark());
    }

    #[test]
    fn test_palette_contrasts() {
        // Text must differ clearly from background in both themes.
        for t in [Theme::cream(), Theme::espresso()] {
            assert_ne!(t.palette.text, t.palette.bg);
            assert_ne!(t.palette.text, t.palette.panel);
        }
    }
}